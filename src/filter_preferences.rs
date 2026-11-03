use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tackle::model::{IssueFilter, Status};

#[derive(Clone, Serialize, Deserialize)]
pub struct Preferences {
    version: u32,
    scopes: BTreeMap<String, [IssueFilter; 4]>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            version: 1,
            scopes: BTreeMap::new(),
        }
    }
}

pub fn scope(teamspace: u64, project: Option<u64>) -> String {
    match project {
        Some(project) => format!("{teamspace}/project/{project}"),
        None => format!("{teamspace}/all"),
    }
}

impl Preferences {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("Unsupported view filter version. The file has been preserved.".into());
        }
        for filter in self.scopes.values().flatten() {
            filter.validate()?;
        }
        Ok(())
    }

    pub fn columns(&self, scope: &str) -> [IssueFilter; 4] {
        self.scopes
            .get(scope)
            .cloned()
            .unwrap_or_else(|| Status::ALL.map(IssueFilter::for_column))
    }

    pub fn set(&mut self, scope: String, status: Status, filter: IssueFilter) {
        let columns = self
            .scopes
            .entry(scope)
            .or_insert_with(|| Status::ALL.map(IssueFilter::for_column));
        columns[status_index(status)] = filter;
    }
    pub fn remove_workspace(&mut self, id: u64) {
        let prefix = format!("{id}/");
        self.scopes.retain(|scope, _| !scope.starts_with(&prefix));
    }
}

pub fn status_index(status: Status) -> usize {
    match status {
        Status::Backlog => 0,
        Status::InProgress => 1,
        Status::InReview => 2,
        Status::Done => 3,
    }
}
