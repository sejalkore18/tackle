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
