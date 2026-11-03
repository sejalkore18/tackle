use std::{sync::mpsc, time::Duration};

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use mongodb::{
    IndexModel,
    bson::{Document, doc},
    options::{ClientOptions, IndexOptions},
    sync::Client,
};
use zeroize::Zeroizing;

const INVALID: &str = "Incorrect username or password.";
const UNAVAILABLE: &str =
    "Could not connect to the account database. Check your connection and try again.";
const DUPLICATE: &str = "That username already exists. Choose another or sign in.";

pub(super) struct Request {
    pub username: String,
    pub password: Zeroizing<String>,
    pub create: bool,
}

#[derive(Default)]
pub(super) struct Service {
    pending: Option<mpsc::Receiver<Result<super::account_loading::Loaded, String>>>,
    pending_username: Option<String>,
    pub username: Option<String>,
    #[cfg(test)]
    pub test_result: Option<Result<(), String>>,
    #[cfg(test)]
    pub test_state: Option<tackle::model::Workspace>,
}

impl Service {
    #[cfg(test)]
    pub fn for_test(result: Result<(), String>) -> Self {
        Self {
            test_result: Some(result),
            username: Some("test-user".into()),
            ..Default::default()
        }
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn start(
        &mut self,
        request: Request,
        base: &tackle::storage::Repository,
        ctx: &eframe::egui::Context,
    ) {
        self.pending_username = Some(request.username.trim().to_owned());
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        #[cfg(test)]
        if let Some(result) = self.test_result.clone() {
            let state = if request.create {
                tackle::model::Workspace::empty()
            } else {
                self.test_state
                    .clone()
                    .unwrap_or_else(tackle::model::Workspace::demo)
            };
            let _ = tx.send(result.and_then(|()| {
                super::account_loading::Loaded::for_test(base, request.username.trim(), state)
            }));
            ctx.request_repaint();
            return;
        }
        let ctx = ctx.clone();
        let base = tackle::storage::Repository::new(base.path.clone());
        if std::thread::Builder::new()
            .name("tackle-auth".into())
            .spawn(move || {
                let username = request.username.trim().to_owned();
                let created = request.create;
                let result = authenticate(request)
                    .and_then(|()| super::account_loading::Loaded::load(&base, &username, created));
                let _ = tx.send(result);
                ctx.request_repaint();
            })
            .is_err()
        {
            let (tx, rx) = mpsc::channel();
            let _ = tx.send(Err("Could not start sign-in. Please try again.".into()));
            self.pending = Some(rx);
        }
    }
    pub fn poll(&mut self) -> Option<Result<super::account_loading::Loaded, String>> {
        match self.pending.as_ref()?.try_recv() {
            Ok(result) => {
                if result.is_ok() {
                    self.username = self.pending_username.take();
                } else {
                    self.pending_username = None;
                }
                self.pending = None;
                Some(result)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.pending = None;
                Some(Err("Sign-in was interrupted. Please try again.".into()))
            }
        }
    }
}

fn configured_uri() -> Result<Zeroizing<String>, String> {
    if let Ok(uri) = std::env::var("MONGODB_URI")
        && !uri.trim().is_empty()
    {
        return Ok(Zeroizing::new(uri));
    }
    // Read values without mutating process-wide environment variables on worker threads.
    let path = std::env::var_os("TACKLE_ENV_FILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            let local = std::path::PathBuf::from(".env");
            if local.is_file() {
                return local;
            }
            // Also support the development bundle in dist/Tackle.app when opened by Finder.
            std::env::current_exe()
                .ok()
                .and_then(|exe| {
                    exe.ancestors()
                        .skip(4)
                        .take(2)
                        .map(|parent| parent.join(".env"))
                        .find(|path| path.is_file())
                })
                .unwrap_or(local)
        });
    let entries = dotenvy::from_path_iter(path).map_err(|_| {
        "Set MONGODB_URI or provide a .env file (TACKLE_ENV_FILE can select its path).".to_string()
    })?;
    for entry in entries {
        let (key, value) =
            entry.map_err(|_| "The account .env file could not be read.".to_string())?;
        if key == "MONGODB_URI" && !value.trim().is_empty() {
            return Ok(Zeroizing::new(value));
        }
    }
    Err("MONGODB_URI is missing from the account configuration.".into())
}

pub(super) fn client() -> Result<Client, String> {
    let uri = configured_uri()?;
    let mut options = ClientOptions::parse(uri.as_str())
        .run()
        .map_err(|_| "MONGODB_URI is invalid or its host could not be resolved.".to_string())?;
    options.server_selection_timeout = Some(Duration::from_secs(10));
    options.connect_timeout = Some(Duration::from_secs(10));
    // Credentials and hosts from driver errors must never enter UI messages or logs.
    Client::with_options(options).map_err(|_| UNAVAILABLE.to_string())
}

fn hash_password(password: &str) -> Result<String, String> {
    let mut random = [0_u8; 16];
    rand_core::RngCore::try_fill_bytes(&mut rand_core::OsRng, &mut random)
        .map_err(|_| "Could not generate a secure password salt.".to_string())?;
    let salt = SaltString::encode_b64(&random)
        .map_err(|_| "Could not encode the password salt.".to_string())?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| "Password could not be secured. Please try again.".into())
}
fn verify_password(password: &str, hash: &str) -> Result<(), String> {
    let parsed = PasswordHash::new(hash)
        .map_err(|_| "This account's password record is invalid.".to_string())?;
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .map_err(|_| INVALID.into())
}

fn authenticate(request: Request) -> Result<(), String> {
    let username = request.username.trim();
    if username.is_empty() || request.password.trim().is_empty() {
        return Err("Enter a username and password.".into());
    }
    let users = client()?
        .database("tackle_users")
        .collection::<Document>("user_auth");
    if request.create {
        users.create_index(IndexModel::builder().keys(doc! {"username": 1})
            .options(IndexOptions::builder().unique(true).build()).build()).run()
            .map_err(|_| "Could not prepare unique usernames. Check database access and existing duplicate records.".to_string())?;
    }
    let existing = users
        .find_one(doc! {"username": username})
        .run()
        .map_err(|_| UNAVAILABLE.to_string())?;
    if request.create {
        if existing.is_some() {
            return Err(DUPLICATE.into());
        }
        let hash = hash_password(&request.password)?;
        users.insert_one(doc! {"username": username, "password_hash": hash}).run().map_err(|error| {
            if matches!(error.kind.as_ref(), mongodb::error::ErrorKind::Write(mongodb::error::WriteFailure::WriteError(error)) if error.code == 11000) {
                DUPLICATE.to_string()
            } else { "Could not create the user. Please try again.".into() }
        })?;
        Ok(())
    } else {
        let user = existing.ok_or_else(|| INVALID.to_string())?;
        let hash = user
            .get_str("password_hash")
            .map_err(|_| "This account's password record is invalid.".to_string())?;
        verify_password(&request.password, hash)
    }
}

#[cfg(test)]
pub(super) fn test_account(username: &str) -> Result<(), String> {
    authenticate(Request {
        username: username.into(),
        password: Zeroizing::new("test-password-only".into()),
        create: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn salted_hashes_verify_only_the_original_password() {
        let first = hash_password("correct horse battery staple").unwrap();
        let second = hash_password("correct horse battery staple").unwrap();
        assert_ne!(first, second);
        assert!(first.starts_with("$argon2id$"));
        assert!(verify_password("correct horse battery staple", &first).is_ok());
        assert!(verify_password("wrong", &first).is_err());
        assert!(verify_password(" correct horse battery staple", &first).is_err());
        assert!(verify_password("anything", "malformed").is_err());
    }
    #[test]
    #[ignore = "Creates and removes a uniquely named test account in configured MongoDB"]
    fn mongo_live_account_lifecycle() {
        let username = format!(
            "__tackle_test_{}",
            mongodb::bson::oid::ObjectId::new().to_hex()
        );
        let request = |password: &str, create| Request {
            username: username.clone(),
            password: Zeroizing::new(password.into()),
            create,
        };
        let created = authenticate(request("test-password-only", true));
        if created.is_err() {
            panic!("Test account creation failed: {created:?}");
        }
        let duplicate = authenticate(request("different", true));
        let signed_in = authenticate(request("test-password-only", false));
        let rejected = authenticate(request("wrong-password", false));
        let users = client()
            .unwrap()
            .database("tackle_users")
            .collection::<Document>("user_auth");
        let stored = users.find_one(doc! {"username": &username}).run();
        // Remove only this test's randomly named account before checking outcomes.
        let removed = users.delete_one(doc! {"username": &username}).run();
        assert!(removed.is_ok(), "Could not clean up temporary test account");
        assert_eq!(duplicate, Err(DUPLICATE.into()));
        assert!(signed_in.is_ok());
        assert_eq!(rejected, Err(INVALID.into()));
        let stored = stored.unwrap().unwrap();
        assert!(
            stored
                .get_str("password_hash")
                .unwrap()
                .starts_with("$argon2id$")
        );
        assert!(!stored.contains_key("password"));
    }

    #[test]
    #[ignore = "Requires explicit access to the configured MongoDB service"]
    fn mongo_live_connection() {
        let client = client().unwrap();
        assert!(
            client
                .database("tackle_users")
                .run_command(doc! {"ping": 1})
                .run()
                .is_ok(),
            "MongoDB ping failed (connection details redacted)"
        );
        assert!(
            client
                .database("tackle_users")
                .collection::<Document>("user_auth")
                .find_one(doc! {"username": "__tackle_connection_probe__"})
                .run()
                .is_ok(),
            "Cannot read user_auth (connection details redacted)"
        );
    }
}
