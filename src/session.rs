//! A remembered local desktop session; never stores passwords or password hashes.
use serde::{Deserialize, Serialize};
use tackle::storage::Repository;

#[derive(Serialize, Deserialize)]
struct Session {
    version: u32,
    username: Option<String>,
}

pub(super) fn username(repo: &Repository) -> Result<Option<String>, String> {
    let Some(session) = repo.load_session::<Session>()? else {
        return Ok(None);
    };
    if session.version != 1 {
        return Err("Unsupported saved session version. The file has been preserved.".into());
    }
    if session
        .username
        .as_ref()
        .is_some_and(|name| name.trim().is_empty() || name.trim() != name)
    {
        return Err("Invalid saved session. Please sign in again.".into());
    }
    Ok(session.username)
}

pub(super) fn remember(repo: &Repository, name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.trim() != name {
        return Err("Cannot remember an invalid username.".into());
    }
    let _ = username(repo)?;
    repo.save_session(&Session {
        version: 1,
        username: Some(name.into()),
    })
    .map_err(|error| format!("Could not remember your sign-in: {error}"))
}

pub(super) fn clear(repo: &Repository) -> Result<(), String> {
    let _ = username(repo)?;
    repo.save_session(&Session {
        version: 1,
        username: None,
    })
    .map_err(|error| {
        format!("Could not clear your saved sign-in. You are still signed in. {error}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_roundtrips_and_unknown_or_malformed_sessions_are_preserved() {
        let dir = std::env::temp_dir().join(format!(
            "tackle-session-{}",
            mongodb::bson::oid::ObjectId::new().to_hex()
        ));
        let repo = Repository::new(dir.join("workspace.json"));
        assert!(username(&repo).unwrap().is_none());
        remember(&repo, "alice").unwrap();
        assert_eq!(username(&repo).unwrap().as_deref(), Some("alice"));
        clear(&repo).unwrap();
        assert!(username(&repo).unwrap().is_none());
        let path = dir.join("session.json");
        for bad in [r#"{"version":2,"username":"alice"}"#, "broken json"] {
            std::fs::write(&path, bad).unwrap();
            assert!(username(&repo).is_err());
            assert!(remember(&repo, "bob").is_err());
            assert!(clear(&repo).is_err());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), bad);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
