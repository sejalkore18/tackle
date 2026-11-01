use super::{Issue, Priority, Status};
use chrono::{Datelike, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateWindow {
    #[default]
    Any,
    Today,
    ThisWeek,
    Last7Days,
    Last30Days,
    Unknown,
    Custom,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DateFilter {
    pub window: DateWindow,
    pub from: String,
    pub through: String,
}

impl DateFilter {
    pub fn validate(&self) -> Result<(), String> {
        if self.window != DateWindow::Custom {
            return Ok(());
        }
        let parse = |value: &str| {
            if value.is_empty() {
                Ok(None)
            } else {
                NaiveDate::parse_from_str(value, "%Y-%m-%d")
                    .map(Some)
                    .map_err(|_| "Use dates in YYYY-MM-DD format.".to_string())
            }
        };
        let (from, through) = (parse(&self.from)?, parse(&self.through)?);
        if from.zip(through).is_some_and(|(a, b)| a > b) {
            return Err("The start date must be on or before the end date.".into());
        }
        Ok(())
    }

    pub fn matches<Tz: TimeZone>(
        &self,
        timestamp: Option<i64>,
        now: &chrono::DateTime<Tz>,
    ) -> bool {
        if self.window == DateWindow::Any {
            return true;
        }
        let date = timestamp
            .and_then(|time| chrono::DateTime::from_timestamp(time, 0))
            .map(|time| time.with_timezone(&now.timezone()).date_naive());
        if self.window == DateWindow::Unknown {
            return date.is_none();
        }
        let Some(date) = date else { return false };
        let today = now.date_naive();
        let start = match self.window {
            DateWindow::Today => today,
            DateWindow::ThisWeek => {
                today - chrono::Days::new(today.weekday().num_days_from_monday().into())
            }
            DateWindow::Last7Days => today - chrono::Days::new(6),
            DateWindow::Last30Days => today - chrono::Days::new(29),
            DateWindow::Custom => {
                if self.validate().is_err() {
                    return false;
                }
                let from = NaiveDate::parse_from_str(&self.from, "%Y-%m-%d").ok();
                let through = NaiveDate::parse_from_str(&self.through, "%Y-%m-%d").ok();
                return from.is_none_or(|from| date >= from)
                    && through.is_none_or(|through| date <= through);
            }
            DateWindow::Any | DateWindow::Unknown => return true,
        };
        date >= start && date <= today
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubtaskFilter {
    #[default]
    Any,
    None,
    Incomplete,
    Complete,
}

/// View predicates never modify records or their saved ordering.
/// Values within status/priority selections are ORed; different fields are ANDed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IssueFilter {
    pub statuses: Vec<Status>,
    pub priorities: Vec<Priority>,
    pub assignee: Option<String>,
    pub label: Option<String>,
    pub cycle: Option<String>,
    pub project: Option<u64>,
    pub starred: Option<bool>,
    pub pictures: Option<bool>,
    pub estimate_min: Option<u32>,
    pub estimate_max: Option<u32>,
    pub subtasks: SubtaskFilter,
    pub created: DateFilter,
    pub completed: DateFilter,
}

impl IssueFilter {
    pub fn for_column(status: Status) -> Self {
        let mut filter = Self::default();
        if status == Status::Done {
            filter.completed.window = DateWindow::Last7Days;
        }
        filter
    }

    pub fn active_count(&self) -> usize {
        [
            !self.statuses.is_empty(),
            !self.priorities.is_empty(),
            self.assignee.is_some(),
            self.label.is_some(),
            self.cycle.is_some(),
            self.project.is_some(),
            self.starred.is_some(),
            self.pictures.is_some(),
            self.estimate_min.is_some() || self.estimate_max.is_some(),
            self.subtasks != SubtaskFilter::Any,
            self.created.window != DateWindow::Any,
            self.completed.window != DateWindow::Any,
        ]
        .into_iter()
        .filter(|active| *active)
        .count()
    }

    pub fn validate(&self) -> Result<(), String> {
        self.created.validate()?;
        self.completed.validate()?;
        if self
            .estimate_min
            .zip(self.estimate_max)
            .is_some_and(|(min, max)| min > max)
        {
            return Err("The minimum estimate must not exceed the maximum.".into());
        }
        Ok(())
    }

    pub fn matches<Tz: TimeZone>(&self, issue: &Issue, now: &chrono::DateTime<Tz>) -> bool {
        (self.statuses.is_empty() || self.statuses.contains(&issue.status))
            && (self.priorities.is_empty() || self.priorities.contains(&issue.priority))
            && self
                .assignee
                .as_ref()
                .is_none_or(|value| *value == issue.assignee)
            && self
                .label
                .as_ref()
                .is_none_or(|value| *value == issue.label)
            && self
                .cycle
                .as_ref()
                .is_none_or(|value| *value == issue.cycle)
            && self.project.is_none_or(|value| value == issue.project_id)
            && self.starred.is_none_or(|value| value == issue.starred)
            && self
                .pictures
                .is_none_or(|value| value != issue.pictures.is_empty())
            && self
                .estimate_min
                .is_none_or(|value| issue.estimate >= value)
            && self
                .estimate_max
                .is_none_or(|value| issue.estimate <= value)
            && match self.subtasks {
                SubtaskFilter::Any => true,
                SubtaskFilter::None => issue.subtasks.is_empty(),
                SubtaskFilter::Incomplete => issue.subtasks.iter().any(|step| !step.done),
                SubtaskFilter::Complete => {
                    !issue.subtasks.is_empty() && issue.subtasks.iter().all(|step| step.done)
                }
            }
            && self.created.matches(issue.created_at, now)
            && self.completed.matches(issue.completed_at, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Subtask, Workspace};
    use chrono::FixedOffset;

    #[test]
    fn completion_windows_follow_local_calendar_boundaries_and_preserve_unknown_dates() {
        let timezone = FixedOffset::east_opt(5 * 3600 + 30 * 60).unwrap();
        let now = timezone.with_ymd_and_hms(2026, 11, 2, 0, 5, 0).unwrap(); // Monday
        let mut filter = IssueFilter::for_column(Status::Done);
        let mut issue = Workspace::demo().issues[0].clone();
        issue.status = Status::Done;
        let at = |day, hour, minute| {
            timezone
                .with_ymd_and_hms(2026, 10, day, hour, minute, 0)
                .unwrap()
                .timestamp()
        };
        issue.completed_at = Some(at(27, 0, 0));
        assert!(filter.matches(&issue, &now)); // Inclusive seventh calendar date.
        issue.completed_at = Some(at(26, 23, 59));
        assert!(!filter.matches(&issue, &now));
        issue.completed_at = Some(now.timestamp());
        filter.completed.window = DateWindow::Today;
        assert!(filter.matches(&issue, &now)); // Still Sunday in UTC.
        filter.completed.window = DateWindow::ThisWeek;
        assert!(filter.matches(&issue, &now));
        issue.completed_at = Some(now.timestamp() - 600);
        assert!(!filter.matches(&issue, &now)); // Sunday locally.
        issue.completed_at = Some((now + chrono::Days::new(1)).timestamp());
        assert!(!filter.matches(&issue, &now));
        issue.completed_at = None;
        assert!(!filter.matches(&issue, &now));
        filter.completed.window = DateWindow::Unknown;
        assert!(filter.matches(&issue, &now));
        filter.completed.window = DateWindow::Any;
        assert!(filter.matches(&issue, &now));
        assert_eq!(issue.completed_at, None);
    }

    #[test]
    fn custom_dates_are_inclusive_open_ended_and_validated() {
        let now = chrono::Utc.with_ymd_and_hms(2026, 11, 2, 12, 0, 0).unwrap();
        let mut filter = DateFilter {
            window: DateWindow::Custom,
            from: "2026-11-01".into(),
            through: "2026-11-02".into(),
        };
        assert!(filter.matches(Some(now.timestamp()), &now));
        assert!(filter.matches(Some(now.timestamp() - 86400), &now));
        assert!(!filter.matches(Some(now.timestamp() - 2 * 86400), &now));
        assert!(!filter.matches(None, &now));
        filter.from.clear();
        assert!(filter.matches(Some(now.timestamp() - 2 * 86400), &now));
        filter.from = "2026-11-03".into();
        assert!(filter.validate().is_err());
        assert!(!filter.matches(Some(now.timestamp()), &now));
        filter.from = "2026-02-30".into();
        assert!(filter.validate().is_err());
    }

    #[test]
    fn advanced_query_combines_fields_and_keeps_or_selections_within_a_field() {
        let mut issue = Workspace::demo().issues[0].clone();
        issue.assignee.clear();
        issue.label = "Custom label".into();
        issue.cycle = "Sprint 12".into();
        issue.estimate = 5;
        issue.starred = true;
        issue.subtasks = vec![Subtask {
            text: "Ship it".into(),
            done: false,
        }];
        let filter = IssueFilter {
            statuses: vec![Status::Backlog, Status::InReview],
            priorities: vec![Priority::Urgent, issue.priority],
            assignee: Some(String::new()),
            label: Some("Custom label".into()),
            cycle: Some("Sprint 12".into()),
            project: Some(issue.project_id),
            starred: Some(true),
            pictures: Some(false),
            estimate_min: Some(3),
            estimate_max: Some(5),
            subtasks: SubtaskFilter::Incomplete,
            ..Default::default()
        };
        assert!(filter.matches(&issue, &chrono::Utc::now()));
        issue.subtasks[0].done = true;
        assert!(!filter.matches(&issue, &chrono::Utc::now()));
        issue.subtasks[0].done = false;
        issue.estimate = 6;
        assert!(!filter.matches(&issue, &chrono::Utc::now()));
        issue.estimate = 5;
        issue.assignee = "You".into();
        assert!(!filter.matches(&issue, &chrono::Utc::now()));
        issue.assignee.clear();
        issue.status = Status::Done;
        assert!(!filter.matches(&issue, &chrono::Utc::now()));
    }
}
