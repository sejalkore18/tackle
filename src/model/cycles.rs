//! Dated cycles that belong to one teamspace. Issues keep referencing a cycle by
//! name, so a cycle record never requires rewriting saved issues.
use chrono::NaiveDate;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashSet;

/// Saved dates use this canonical form so loading and saving are byte-identical.
const DATE_FORMAT: &str = "%Y-%m-%d";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cycle {
    pub id: u64,
    pub name: String,
    #[serde(with = "calendar_date")]
    pub start: NaiveDate,
    #[serde(with = "calendar_date")]
    pub end: NaiveDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CycleState {
    Upcoming,
    Active,
    Completed,
}

impl CycleState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Upcoming => "Upcoming",
            Self::Active => "Active",
            Self::Completed => "Completed",
        }
    }
}

impl Cycle {
    /// The state on `today`, a local calendar date. Both boundary dates are active.
    pub fn state(&self, today: NaiveDate) -> CycleState {
        if today < self.start {
            CycleState::Upcoming
        } else if today > self.end {
            CycleState::Completed
        } else {
            CycleState::Active
        }
    }
}

/// An edited cycle. `id` is `None` for a cycle added in this draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CycleDraft {
    pub id: Option<u64>,
    pub name: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
}

impl super::Workspace {
    /// Replace a teamspace's cycles in one change. Issues that referenced a renamed
    /// cycle follow the new name; issues in a deleted cycle are cleared. Free-text
    /// cycle values that never matched a cycle record stay as saved.
    pub fn set_cycles(&mut self, teamspace_id: u64, drafts: Vec<CycleDraft>) -> Result<(), String> {
        let index = self
            .teamspaces
            .iter()
            .position(|team| team.id == teamspace_id)
            .ok_or("Teamspace no longer exists.")?;
        let previous = &self.teamspaces[index].cycles;
        let mut next_id = self.next_id;
        let mut cycles = Vec::with_capacity(drafts.len());
        for draft in drafts {
            let id = match draft.id {
                Some(id) if previous.iter().any(|cycle| cycle.id == id) => id,
                Some(_) => {
                    return Err(
                        "A cycle was removed elsewhere. Reopen cycles and try again.".into(),
                    );
                }
                None => {
                    let id = next_id;
                    next_id = next_id
                        .checked_add(1)
                        .ok_or("There are no record identifiers available for this cycle.")?;
                    id
                }
            };
            cycles.push(Cycle {
                id,
                name: draft.name.trim().into(),
                start: draft.start,
                end: draft.end,
            });
        }
        validate(&cycles)?;
        if cycles.iter().map(|c| c.id).collect::<HashSet<_>>().len() != cycles.len() {
            return Err("Invalid or duplicate record identifier.".into());
        }
        let renames: Vec<(String, String)> = previous
            .iter()
            .filter_map(|old| {
                let name = cycles
                    .iter()
                    .find(|cycle| cycle.id == old.id)
                    .or_else(|| cycles.iter().find(|cycle| cycle.name == old.name))
                    .map_or(String::new(), |cycle| cycle.name.clone());
                (name != old.name).then(|| (old.name.clone(), name))
            })
            .collect();
        let projects: HashSet<_> = self
            .projects
            .iter()
            .filter(|project| project.teamspace_id == teamspace_id)
            .map(|project| project.id)
            .collect();
        for issue in self
            .issues
            .iter_mut()
            .filter(|issue| projects.contains(&issue.project_id))
        {
            if let Some((_, name)) = renames.iter().find(|(old, _)| *old == issue.cycle) {
                issue.cycle.clone_from(name);
            }
        }
        if !cycles.is_empty() {
            self.version = self.version.max(6);
        }
        self.teamspaces[index].cycles = cycles;
        self.next_id = next_id;
        Ok(())
    }

    /// Count a teamspace's issues that reference a cycle by name.
    pub fn issues_in_cycle(&self, teamspace_id: u64, name: &str) -> usize {
        let projects: HashSet<_> = self
            .projects
            .iter()
            .filter(|project| project.teamspace_id == teamspace_id)
            .map(|project| project.id)
            .collect();
        self.issues
            .iter()
            .filter(|issue| projects.contains(&issue.project_id) && issue.cycle == name)
            .count()
    }
}

/// Check one teamspace's cycle list. Names compare case-insensitively.
pub fn validate(cycles: &[Cycle]) -> Result<(), String> {
    let mut names = HashSet::new();
    for cycle in cycles {
        if cycle.name.trim().is_empty() || cycle.name.trim() != cycle.name {
            return Err("Give each cycle a name.".into());
        }
        if cycle.end < cycle.start {
            return Err(format!("Cycle “{}” ends before it starts.", cycle.name));
        }
        if !names.insert(cycle.name.to_lowercase()) {
            return Err(format!("More than one cycle is named “{}”.", cycle.name));
        }
    }
    Ok(())
}

mod calendar_date {
    use super::*;

    pub fn serialize<S: Serializer>(date: &NaiveDate, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&date.format(DATE_FORMAT))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<NaiveDate, D::Error> {
        let text = String::deserialize(deserializer)?;
        NaiveDate::parse_from_str(&text, DATE_FORMAT)
            .ok()
            // Reject non-canonical spellings such as 2026-1-5 so a save never rewrites them.
            .filter(|date| date.format(DATE_FORMAT).to_string() == text)
            .ok_or_else(|| serde::de::Error::custom("Invalid cycle date."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, DATE_FORMAT).unwrap()
    }
    fn cycle(name: &str, start: &str, end: &str) -> Cycle {
        Cycle {
            id: 1,
            name: name.into(),
            start: date(start),
            end: date(end),
        }
    }

    #[test]
    fn state_follows_inclusive_local_dates() {
        let sprint = cycle("Cycle 1", "2026-11-02", "2026-11-15");
        assert_eq!(sprint.state(date("2026-11-01")), CycleState::Upcoming);
        assert_eq!(sprint.state(date("2026-11-02")), CycleState::Active);
        assert_eq!(sprint.state(date("2026-11-15")), CycleState::Active);
        assert_eq!(sprint.state(date("2026-11-16")), CycleState::Completed);
        let single_day = cycle("Day", "2026-11-02", "2026-11-02");
        assert_eq!(single_day.state(date("2026-11-02")), CycleState::Active);
    }

    #[test]
    fn dates_use_one_canonical_spelling() {
        let json = r#"{"id":1,"name":"A","start":"2026-01-05","end":"2026-01-19"}"#;
        let parsed: Cycle = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_string(&parsed).unwrap(), json);
        for bad in ["2026-1-05", "2026-02-30", "05/01/2026", ""] {
            let json = format!(r#"{{"id":1,"name":"A","start":"{bad}","end":"2026-03-01"}}"#);
            assert!(serde_json::from_str::<Cycle>(&json).is_err(), "{bad}");
        }
    }

    #[test]
    fn validation_rejects_empty_duplicate_and_reversed_cycles() {
        assert!(validate(&[cycle("A", "2026-01-01", "2026-01-01")]).is_ok());
        assert!(validate(&[cycle(" ", "2026-01-01", "2026-01-02")]).is_err());
        assert!(validate(&[cycle(" A", "2026-01-01", "2026-01-02")]).is_err());
        assert!(validate(&[cycle("A", "2026-01-02", "2026-01-01")]).is_err());
        assert!(
            validate(&[
                cycle("Sprint", "2026-01-01", "2026-01-02"),
                cycle("sprint", "2026-02-01", "2026-02-02"),
            ])
            .is_err()
        );
    }
}
