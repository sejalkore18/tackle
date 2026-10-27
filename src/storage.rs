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
    pub fn save(&self, state: &Workspace) -> Result<(), String> {
        state.validate()?;
        let parent = self.path.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(parent).map_err(|e| format!("Could not create data folder: {e}"))?;
        let bytes = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
        let temp = self.path.with_extension("json.tmp");
        let result = (|| -> std::io::Result<()> {
            let mut file = File::create(&temp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            fs::rename(&temp, &self.path)?;
            Ok(())
        })();
        if let Err(e) = result {
            let _ = fs::remove_file(&temp);
            return Err(format!("Could not save changes: {e}"));
        }
        Ok(())
    }
}
