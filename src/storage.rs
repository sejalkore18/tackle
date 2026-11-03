use crate::model::Workspace;
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

pub struct Repository {
    pub path: PathBuf,
}
impl Repository {
    pub fn default_path() -> Result<PathBuf, String> {
        if let Some(path) = std::env::var_os("TACKLE_DATA_DIR") {
            return Ok(PathBuf::from(path).join("workspace.json"));
        }
        directories::ProjectDirs::from("app", "Tackle", "Tackle")
            .map(|dirs| dirs.data_dir().join("workspace.json"))
            .ok_or("Could not find your application data folder.".into())
    }
    /// Separate account caches without putting untrusted usernames into filesystem paths.
    pub fn account(&self, key: &str) -> Self {
        Self::new(
            self.path
                .parent()
                .unwrap_or(Path::new("."))
                .join("accounts")
                .join(key)
                .join("workspace.json"),
        )
    }
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
    pub fn load(&self) -> Result<Option<Workspace>, String> {
        match fs::read(&self.path) {
            Ok(bytes) => {
                let state: Workspace = serde_json::from_slice(&bytes)
                    .map_err(|e| format!("Could not read saved data: {e}"))?;
                state.validate()?;
                Ok(Some(state))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("Could not open {}: {e}", self.path.display())),
        }
    }
    /// Keep a durable copy of the current workspace before a destructive change.
    pub fn save_with_backup(&self, state: &Workspace) -> Result<PathBuf, String> {
        state.validate()?;
        let original = fs::read(&self.path)
            .map_err(|e| format!("Could not back up the saved workspace: {e}"))?;
        let saved: Workspace = serde_json::from_slice(&original)
            .map_err(|e| format!("Could not back up the saved workspace: {e}"))?;
        saved.validate()?;
        let folder = self.path.parent().unwrap_or(Path::new(".")).join("backups");
        fs::create_dir_all(&folder).map_err(|e| format!("Could not create backup folder: {e}"))?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let backup = folder.join(format!(
            "workspace-before-delete-{stamp}-{}.json",
            std::process::id()
        ));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&backup)
            .map_err(|e| format!("Could not create workspace backup: {e}"))?;
        if let Err(error) = file.write_all(&original).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&backup);
            return Err(format!("Could not write workspace backup: {error}"));
        }
        self.save(state)?;
        Ok(backup)
    }
    pub fn save(&self, state: &Workspace) -> Result<(), String> {
        state.validate()?;
        let bytes = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
        atomic_save(&self.path, &bytes)
    }

    pub fn load_session<T: serde::de::DeserializeOwned>(&self) -> Result<Option<T>, String> {
        let path = self.path.with_file_name("session.json");
        match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|e| format!("Could not read the saved session: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("Could not open the saved session: {e}")),
        }
    }
    pub fn save_session<T: serde::Serialize>(&self, session: &T) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(session).map_err(|e| e.to_string())?;
        atomic_save(&self.path.with_file_name("session.json"), &bytes)
    }

    /// Account links are separate from legacy workspace records and saved atomically.
    pub fn load_workspace_links<T: serde::de::DeserializeOwned>(
        &self,
    ) -> Result<Option<T>, String> {
        let path = self.path.with_file_name("workspace-links.json");
        match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|e| format!("Could not read workspace account links: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("Could not open workspace account links: {e}")),
        }
    }
    pub fn save_workspace_links<T: serde::Serialize>(&self, links: &T) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(links).map_err(|e| e.to_string())?;
        atomic_save(&self.path.with_file_name("workspace-links.json"), &bytes)
    }

    /// View preferences are separate from the versioned workspace records.
    pub fn load_view_preferences<T: serde::de::DeserializeOwned>(
        &self,
    ) -> Result<Option<T>, String> {
        let path = self.path.with_file_name("view-filters.json");
        match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|e| format!("Could not read view filters: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("Could not open view filters: {e}")),
        }
    }

    pub fn save_view_preferences<T: serde::Serialize>(
        &self,
        preferences: &T,
    ) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(preferences).map_err(|e| e.to_string())?;
        atomic_save(&self.path.with_file_name("view-filters.json"), &bytes)
    }
}

fn atomic_save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("Could not create data folder: {e}"))?;
    let temp = path.with_extension("json.tmp");
    let result = (|| -> std::io::Result<()> {
        let mut file = File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(format!("Could not save changes: {e}"));
    }
    Ok(())
}
