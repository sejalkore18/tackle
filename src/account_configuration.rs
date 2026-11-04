//! Runtime account credentials. Never write the URI to application data or logs.
use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

pub(super) fn uri() -> Result<Zeroizing<String>, String> {
    resolve_uri(
        std::env::var("MONGODB_URI").ok(),
        std::env::var_os("TACKLE_ENV_FILE").map(PathBuf::from),
        keychain_uri,
        default_env_path,
    )
}

fn resolve_uri(
    environment: Option<String>,
    explicit_file: Option<PathBuf>,
    keychain: impl FnOnce() -> Result<Option<Zeroizing<String>>, String>,
    default_file: impl FnOnce() -> PathBuf,
) -> Result<Zeroizing<String>, String> {
    if let Some(uri) = environment.map(Zeroizing::new)
        && !uri.trim().is_empty()
    {
        return Ok(uri);
    }
    if let Some(path) = explicit_file {
        return file_uri(&path);
    }
    if let Some(uri) = keychain()? {
        return Ok(uri);
    }
    file_uri(&default_file())
}

fn default_env_path() -> PathBuf {
    let local = PathBuf::from(".env");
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
}

fn file_uri(path: &Path) -> Result<Zeroizing<String>, String> {
    // Read values without mutating process-wide environment variables on worker threads.
    let entries = dotenvy::from_path_iter(path).map_err(|_| {
        "Set MONGODB_URI, configure its Tackle Keychain item on macOS, or provide a .env file (TACKLE_ENV_FILE can select its path).".to_string()
    })?;
    for entry in entries {
        let (key, value) =
            entry.map_err(|_| "The account .env file could not be read.".to_string())?;
        let value = Zeroizing::new(value);
        if key == "MONGODB_URI" && !value.trim().is_empty() {
            return Ok(value);
        }
    }
    Err("MONGODB_URI is missing from the account configuration.".into())
}

#[cfg(target_os = "macos")]
fn keychain_uri() -> Result<Option<Zeroizing<String>>, String> {
    use security_framework::passwords::get_generic_password;

    // This synchronous lookup runs on the caller's account worker, never while painting.
    // Use the login Keychain's generic password created in Keychain Access. Do not
    // launch /usr/bin/security: access must be granted to Tackle itself.
    match get_generic_password("app.Tackle.Tackle.mongodb", "MONGODB_URI") {
        Ok(bytes) => decode_keychain_uri(Zeroizing::new(bytes)).map(Some),
        // errSecItemNotFound: only a missing item permits the legacy file fallback.
        Err(error) if error.code() == -25300 => Ok(None),
        // Driver/OS errors must not expose credentials. Denial/cancellation is not absence.
        Err(_) => Err("Could not read the MongoDB connection string from Keychain. Unlock your login keychain and allow Tackle to access app.Tackle.Tackle.mongodb, then try again.".into()),
    }
}

#[cfg(not(target_os = "macos"))]
fn keychain_uri() -> Result<Option<Zeroizing<String>>, String> {
    Ok(None)
}

#[cfg(any(target_os = "macos", test))]
fn decode_keychain_uri(bytes: Zeroizing<Vec<u8>>) -> Result<Zeroizing<String>, String> {
    let uri = std::str::from_utf8(&bytes).map_err(|_| {
        "The MongoDB Keychain item must contain a UTF-8 connection string.".to_string()
    })?;
    if uri.trim().is_empty() {
        return Err("The MongoDB Keychain item is empty. Set its password to the complete connection string.".into());
    }
    Ok(Zeroizing::new(uri.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // All lookups are injected: ordinary tests never access the user's Keychain,
    // real environment configuration, application data, or database.
    #[test]
    fn environment_override_skips_keychain_and_files() {
        let uri = resolve_uri(
            Some("mongodb://environment".into()),
            Some(PathBuf::from("unused.env")),
            || panic!("environment override must not read Keychain"),
            || panic!("environment override must not search for .env"),
        )
        .unwrap();
        assert_eq!(uri.as_str(), "mongodb://environment");
    }

    #[test]
    fn explicit_file_override_skips_keychain() {
        with_env_file("MONGODB_URI=mongodb://explicit\n", |path| {
            let uri = resolve_uri(
                None,
                Some(path.to_owned()),
                || panic!("explicit file override must not read Keychain"),
                || panic!("explicit file override must not search for .env"),
            )
            .unwrap();
            assert_eq!(uri.as_str(), "mongodb://explicit");
        });
    }

    #[test]
    fn keychain_works_without_environment_or_files() {
        let uri = resolve_uri(
            Some("  ".into()),
            None,
            || Ok(Some(Zeroizing::new("mongodb://keychain".into()))),
            || panic!("configured Keychain must not search for .env"),
        )
        .unwrap();
        assert_eq!(uri.as_str(), "mongodb://keychain");
    }

    #[test]
    fn missing_keychain_preserves_legacy_file_loading() {
        with_env_file("OTHER=value\nMONGODB_URI='mongodb://legacy'\n", |path| {
            let uri = resolve_uri(None, None, || Ok(None), || path.to_owned()).unwrap();
            assert_eq!(uri.as_str(), "mongodb://legacy");
        });
    }

    #[test]
    fn denied_keychain_does_not_silently_use_another_database() {
        let result = resolve_uri(
            None,
            None,
            || Err("Keychain access denied".into()),
            || panic!("Keychain errors must not fall back to .env"),
        );
        assert_eq!(result.unwrap_err(), "Keychain access denied");
    }

    #[test]
    fn invalid_file_remains_an_error_instead_of_using_keychain() {
        with_env_file("OTHER=value\n", |path| {
            assert!(
                resolve_uri(
                    None,
                    Some(path.to_owned()),
                    || panic!("invalid explicit files must not fall back to Keychain"),
                    || panic!("explicit file must not search for .env"),
                )
                .is_err()
            );
        });
    }

    #[test]
    fn keychain_content_preserves_uri_and_rejects_invalid_data() {
        let uri = "mongodb://example:password@localhost/test?authSource=admin";
        assert_eq!(
            decode_keychain_uri(Zeroizing::new(uri.as_bytes().to_vec()))
                .unwrap()
                .as_str(),
            uri
        );
        assert!(decode_keychain_uri(Zeroizing::new(b" \n".to_vec())).is_err());
        assert!(decode_keychain_uri(Zeroizing::new(vec![0xff])).is_err());
    }

    fn with_env_file(contents: &str, run: impl FnOnce(&Path)) {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "tackle-account-configuration-{}-{}.env",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        std::fs::write(&path, contents).unwrap();
        run(&path);
        std::fs::remove_file(path).unwrap();
    }
}
