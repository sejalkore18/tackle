use crate::model::Workspace;
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

pub struct Repository {
    pub path: PathBuf,
}

/// Sanitized replacements are staged before a remote deletion; no copy of deleted data is made.
pub struct PreparedPurge {
    files: Vec<PurgeFile>,
}
struct PurgeFile {
    path: PathBuf,
    original: Vec<u8>,
    temp: Option<PathBuf>,
}
impl Drop for PreparedPurge {
    fn drop(&mut self) {
        for file in &self.files {
            if let Some(temp) = &file.temp {
                let _ = fs::remove_file(temp);
            }
        }
    }
}
impl PreparedPurge {
    pub fn commit(mut self) -> Result<(), String> {
        // Check every source before replacing any of them. A retry prepares fresh replacements.
        for file in &self.files {
            if fs::read(&file.path)
                .map_err(|e| format!("Could not finish workspace removal: {e}"))?
                != file.original
            {
                return Err(
                    "Saved data changed in another app instance. Retry workspace deletion.".into(),
                );
            }
        }
        for file in &mut self.files {
            if let Some(temp) = &file.temp {
                fs::rename(temp, &file.path)
                    .map_err(|e| format!("Could not finish local workspace removal: {e}"))?;
                file.temp = None;
            } else {
                fs::remove_file(&file.path)
                    .map_err(|e| format!("Could not remove an old workspace backup: {e}"))?;
            }
        }
        Ok(())
    }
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

    /// Remove this workspace from the cache and managed historical backups, preserving other workspaces.
    pub fn prepare_purge_teamspace(&self, id: u64) -> Result<PreparedPurge, String> {
        self.prepare_purge(id, false)
    }
    /// A confirmed move to local storage keeps the current file, but purges cloud-linked history.
    pub fn prepare_purge_teamspace_backups(&self, id: u64) -> Result<PreparedPurge, String> {
        self.prepare_purge(id, true)
    }
    fn prepare_purge(&self, id: u64, keep_current: bool) -> Result<PreparedPurge, String> {
        let mut paths = vec![];
        if !keep_current && self.path.exists() {
            paths.push((self.path.clone(), false));
        }
        let interrupted = self.path.with_extension("json.tmp");
        if interrupted.exists() {
            paths.push((interrupted, true));
        }
        let parent = self.path.parent().unwrap_or(Path::new("."));
        if parent.exists() {
            for entry in fs::read_dir(parent)
                .map_err(|e| format!("Could not inspect staged workspace data: {e}"))?
            {
                let path = entry.map_err(|e| e.to_string())?.path();
                if path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(".tackle-purge-"))
                {
                    paths.push((path, true));
                }
            }
        }
        let backups = self.path.parent().unwrap_or(Path::new(".")).join("backups");
        if backups.exists() {
            for entry in
                fs::read_dir(&backups).map_err(|e| format!("Could not inspect old backups: {e}"))?
            {
                let path = entry
                    .map_err(|e| format!("Could not inspect old backups: {e}"))?
                    .path();
                if path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        (name.starts_with("workspace-before-delete-")
                            && (name.ends_with(".json") || name.ends_with(".json.tmp")))
                            || name.starts_with(".tackle-purge-")
                    })
                {
                    paths.push((path, true));
                }
            }
        }
        // Validate all managed files before staging any change; unsupported data remains untouched.
        let mut changes = vec![];
        for (path, backup) in paths {
            let original =
                fs::read(&path).map_err(|e| format!("Could not inspect workspace data: {e}"))?;
            let mut state: Workspace = serde_json::from_slice(&original)
                .map_err(|e| format!("Could not inspect workspace data: {e}"))?;
            state.validate()?;
            if state.teamspaces.iter().any(|team| team.id == id) {
                state.delete_teamspace(id)?;
                state.validate()?;
                let bytes = if backup && state.teamspaces.is_empty() {
                    None
                } else {
                    Some(serde_json::to_vec_pretty(&state).map_err(|e| e.to_string())?)
                };
                changes.push((path, original, bytes));
            }
        }
        let mut purge = PreparedPurge { files: vec![] };
        for (path, original, bytes) in changes {
            let temp = if let Some(bytes) = bytes {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|e| e.to_string())?
                    .as_nanos();
                let temp = path.with_file_name(format!(
                    ".tackle-purge-{}-{stamp}-{}.tmp",
                    std::process::id(),
                    purge.files.len()
                ));
                let result = (|| -> std::io::Result<()> {
                    let mut file = fs::OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(&temp)?;
                    file.write_all(&bytes)?;
                    file.sync_all()
                })();
                if let Err(error) = result {
                    let _ = fs::remove_file(&temp);
                    return Err(format!(
                        "Could not prepare local workspace removal: {error}"
                    ));
                }
                Some(temp)
            } else {
                None
            };
            purge.files.push(PurgeFile {
                path,
                original,
                temp,
            });
        }
        Ok(purge)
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
    /// Content-free deletion receipts let interrupted cleanup resume even while offline.
    pub fn load_deleted_workspace_ids(&self) -> Result<Vec<String>, String> {
        let path = self.path.with_file_name("deleted-workspaces.json");
        match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|e| format!("Could not read workspace deletion receipts: {e}")),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(error) => Err(format!(
                "Could not read workspace deletion receipts: {error}"
            )),
        }
    }
    pub fn save_deleted_workspace_ids(&self, ids: &[String]) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(ids).map_err(|e| e.to_string())?;
        atomic_save(&self.path.with_file_name("deleted-workspaces.json"), &bytes)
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

    /// App appearance is local to this installation, separate from account/workspace data.
    pub fn load_appearance<T: serde::de::DeserializeOwned>(&self) -> Result<Option<T>, String> {
        let path = self.path.with_file_name("appearance.json");
        match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|e| format!("Could not read appearance: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("Could not open appearance: {e}")),
        }
    }

    pub fn save_appearance<T: serde::Serialize>(&self, preference: &T) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(preference).map_err(|e| e.to_string())?;
        atomic_save(&self.path.with_file_name("appearance.json"), &bytes)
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
