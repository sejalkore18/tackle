use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

mod cycles;
mod filters;
pub use cycles::{Cycle, CycleDraft, CycleState};
pub use filters::{DateFilter, DateWindow, IssueFilter, SubtaskFilter};

/// The newest saved workspace format this build reads and writes.
pub const LATEST_VERSION: u32 = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    #[default]
    #[serde(alias = "Todo")]
    Backlog,
    InProgress,
    InReview,
    Done,
}

impl Status {
    pub const TODAY: [Self; 3] = [Self::InProgress, Self::InReview, Self::Done];
    pub const ALL: [Self; 4] = [Self::Backlog, Self::InProgress, Self::InReview, Self::Done];
    pub fn label(self) -> &'static str {
        match self {
            Self::Backlog => "Backlog",
            Self::InProgress => "In progress",
            Self::InReview => "In review",
            Self::Done => "Done",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Priority {
    Urgent,
    High,
    #[default]
    Medium,
    Low,
    None,
}
impl Priority {
    pub const ALL: [Self; 5] = [
        Self::Urgent,
        Self::High,
        Self::Medium,
        Self::Low,
        Self::None,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Urgent => "Urgent",
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Low => "Low",
            Self::None => "No priority",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Teamspace {
    pub id: u64,
    pub name: String,
    /// Dated cycles, saved from workspace format 6.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cycles: Vec<Cycle>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: u64,
    pub teamspace_id: u64,
    pub name: String,
    pub key: String,
    pub description: String,
    pub color: usize,
    pub next_issue: u64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Subtask {
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Issue {
    pub id: u64,
    pub project_id: u64,
    pub number: u64,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<crate::pictures::Picture>,
    pub status: Status,
    pub priority: Priority,
    pub assignee: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub starred: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub estimate: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cycle: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtasks: Vec<Subtask>,
}

pub const AI_ASSIGNEE: &str = "AI";

// Workspace usernames are trimmed. Keep a member named AI distinct from the
// built-in assignee while retaining the existing string field on disk.
const AI_MEMBER: &str = "AI ";

pub fn member_assignee(username: &str) -> &str {
    if username == AI_ASSIGNEE {
        AI_MEMBER
    } else {
        username
    }
}

pub fn assignee_label(assignee: &str) -> &str {
    match assignee {
        "" => "Unassigned",
        AI_MEMBER => "AI (workspace member)",
        _ => assignee,
    }
}

fn is_false(value: &bool) -> bool {
    !value
}
fn is_zero(value: &u32) -> bool {
    *value == 0
}

impl Issue {
    pub fn is_in_today<Tz: chrono::TimeZone>(&self, now: &chrono::DateTime<Tz>) -> bool {
        match self.status {
            Status::InProgress | Status::InReview => true,
            Status::Done => self
                .completed_at
                .and_then(|time| chrono::DateTime::from_timestamp(time, 0))
                .is_some_and(|time| {
                    time.with_timezone(&now.timezone()).date_naive() == now.date_naive()
                }),
            Status::Backlog => false,
        }
    }
    fn completion_after(&self, status: Status) -> Result<Option<i64>, String> {
        if status != Status::Done {
            Ok(None)
        } else if self.status == Status::Done {
            Ok(self.completed_at)
        } else {
            timestamp_now().map(Some)
        }
    }
}
fn timestamp_now() -> Result<i64, String> {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| format!("Could not read the current time: {e}"))?
        .as_secs();
    i64::try_from(seconds).map_err(|_| "The current time is outside the supported range.".into())
}

/// Counts derived from saved issues, keyed by their stable project identifiers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IssueCounts {
    pub total: usize,
    pub done: usize,
    pub active: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Workspace {
    pub version: u32,
    pub next_id: u64,
    pub teamspaces: Vec<Teamspace>,
    pub projects: Vec<Project>,
    pub issues: Vec<Issue>,
}

impl Workspace {
    pub fn empty() -> Self {
        Self {
            version: 1,
            next_id: 1,
            teamspaces: vec![],
            projects: vec![],
            issues: vec![],
        }
    }
    fn id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    pub fn add_teamspace(&mut self, name: &str) -> Result<u64, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Give your teamspace a name.".into());
        }
        if self
            .teamspaces
            .iter()
            .any(|t| t.name.eq_ignore_ascii_case(name))
        {
            return Err("A teamspace with this name already exists.".into());
        }
        let id = self.id();
        self.teamspaces.push(Teamspace {
            id,
            name: name.into(),
            cycles: vec![],
        });
        Ok(id)
    }

    /// Add a dated cycle to a teamspace, upgrading the saved format to version 6.
    pub fn add_cycle(
        &mut self,
        teamspace_id: u64,
        name: &str,
        start: chrono::NaiveDate,
        end: chrono::NaiveDate,
    ) -> Result<u64, String> {
        let index = self
            .teamspaces
            .iter()
            .position(|team| team.id == teamspace_id)
            .ok_or("Teamspace no longer exists.")?;
        let mut cycles = self.teamspaces[index].cycles.clone();
        cycles.push(Cycle {
            id: self.next_id,
            name: name.trim().into(),
            start,
            end,
        });
        cycles::validate(&cycles)?;
        let id = self.id();
        self.teamspaces[index].cycles = cycles;
        self.version = self.version.max(6);
        Ok(id)
    }
    pub fn add_project(
        &mut self,
        teamspace_id: u64,
        name: &str,
        key: &str,
        description: &str,
        color: usize,
    ) -> Result<u64, String> {
        let name = name.trim();
        if !self.teamspaces.iter().any(|t| t.id == teamspace_id) {
            return Err("Teamspace no longer exists.".into());
        }
        if name.is_empty() {
            return Err("Give your project a name.".into());
        }
        let key = self.project_key(teamspace_id, key, None)?;
        let id = self.id();
        self.projects.push(Project {
            id,
            teamspace_id,
            name: name.into(),
            key,
            description: description.trim().into(),
            color: color % 6,
            next_issue: 1,
        });
        Ok(id)
    }

    fn project_key(
        &self,
        teamspace_id: u64,
        key: &str,
        editing: Option<u64>,
    ) -> Result<String, String> {
        let key = key.trim().to_ascii_uppercase();
        if key.is_empty()
            || key.len() > 8
            || !key
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            return Err("Use 1–8 letters or numbers for the project key.".into());
        }
        if self.projects.iter().any(|p| {
            p.teamspace_id == teamspace_id
                && Some(p.id) != editing
                && p.key.eq_ignore_ascii_case(&key)
        }) {
            return Err("This project key is already used in this teamspace.".into());
        }
        Ok(key)
    }

    /// Copy a project's saved records into another workspace with fresh record IDs.
    pub fn copy_project(&mut self, id: u64, destination: u64, key: &str) -> Result<u64, String> {
        let mut project = self
            .projects
            .iter()
            .find(|project| project.id == id)
            .ok_or("Project no longer exists.")?
            .clone();
        if project.teamspace_id == destination {
            return Err("Choose a different workspace.".into());
        }
        if !self.teamspaces.iter().any(|team| team.id == destination) {
            return Err("The destination workspace no longer exists.".into());
        }
        project.key = self.project_key(destination, key, None)?;
        let issue_count = self
            .issues
            .iter()
            .filter(|issue| issue.project_id == id)
            .count();
        let record_count = u64::try_from(issue_count)
            .ok()
            .and_then(|count| count.checked_add(1))
            .ok_or("There are no record identifiers available for this copy.")?;
        let next_id = self
            .next_id
            .checked_add(record_count)
            .ok_or("There are no record identifiers available for this copy.")?;
        let project_id = self.next_id;
        project.id = project_id;
        project.teamspace_id = destination;
        let copied_issues: Vec<_> = self
            .issues
            .iter()
            .filter(|issue| issue.project_id == id)
            .cloned()
            .zip(self.next_id + 1..next_id)
            .map(|(mut issue, new_id)| {
                issue.id = new_id;
                issue.project_id = project.id;
                issue
            })
            .collect();
        self.next_id = next_id;
        self.projects.push(project);
        self.issues.extend(copied_issues);
        Ok(project_id)
    }
    pub fn update_project_details(
        &mut self,
        id: u64,
        name: &str,
        key: &str,
        description: &str,
        color: usize,
    ) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Give your project a name.".into());
        }
        let index = self
            .projects
            .iter()
            .position(|project| project.id == id)
            .ok_or("Project no longer exists.")?;
        let original = &self.projects[index];
        // Existing workspaces can contain keys accepted by an older build.
        let updated_key = if key == original.key {
            None
        } else {
            Some(self.project_key(original.teamspace_id, key, Some(id))?)
        };
        let project = &mut self.projects[index];
        project.name = name.into();
        if let Some(key) = updated_key {
            project.key = key;
        }
        project.description = description.trim().into();
        if color != project.color {
            project.color = color % 6;
        }
        Ok(())
    }

    /// Move a project alongside a project in the same workspace.
    pub fn move_project(&mut self, id: u64, target: u64, after: bool) -> Result<bool, String> {
        let from = self
            .projects
            .iter()
            .position(|p| p.id == id)
            .ok_or("Project no longer exists.")?;
        let anchor = self
            .projects
            .iter()
            .position(|p| p.id == target)
            .ok_or("Drop target no longer exists.")?;
        let teamspace = self.projects[from].teamspace_id;
        if self.projects[anchor].teamspace_id != teamspace {
            return Err("Projects can only be reordered within their workspace.".into());
        }
        if from == anchor {
            return Ok(false);
        }
        let boundary = anchor + usize::from(after);
        let to = boundary - usize::from(from < boundary);
        if self.projects[from.min(to)..=from.max(to)]
            .iter()
            .all(|p| p.id == id || p.teamspace_id != teamspace)
        {
            return Ok(false);
        }
        let project = self.projects.remove(from);
        self.projects.insert(to, project);
        Ok(true)
    }
    pub fn add_issue(&mut self, mut issue: Issue) -> Result<u64, String> {
        if issue.title.trim().is_empty() {
            return Err("Give your issue a title.".into());
        }
        crate::pictures::validate(&issue.pictures)?;
        if issue
            .subtasks
            .iter()
            .any(|task| task.text.trim().is_empty())
        {
            return Err("Give each sub-issue a title.".into());
        }
        if issue.starred
            || issue.estimate > 0
            || !issue.cycle.is_empty()
            || !issue.subtasks.is_empty()
        {
            self.version = self.version.max(5);
        }
        let created_at = timestamp_now()?;
        let project = self
            .projects
            .iter_mut()
            .find(|p| p.id == issue.project_id)
            .ok_or("Project no longer exists.")?;
        issue.number = project.next_issue;
        project.next_issue += 1;
        issue.id = self.id();
        issue.title = issue.title.trim().into();
        let id = issue.id;
        issue.created_at = Some(created_at);
        issue.completed_at = if issue.status == Status::Done {
            Some(created_at)
        } else {
            None
        };
        self.version = self.version.max(4);
        self.issues.push(issue);
        Ok(id)
    }
    pub fn update_issue(&mut self, mut issue: Issue) -> Result<(), String> {
        if issue.title.trim().is_empty() {
            return Err("Give your issue a title.".into());
        }
        crate::pictures::validate(&issue.pictures)?;
        if issue
            .subtasks
            .iter()
            .any(|task| task.text.trim().is_empty())
        {
            return Err("Give each sub-issue a title.".into());
        }
        if issue.starred
            || issue.estimate > 0
            || !issue.cycle.is_empty()
            || !issue.subtasks.is_empty()
        {
            self.version = self.version.max(5);
        }
        let has_pictures = !issue.pictures.is_empty();
        let existing = self
            .issues
            .iter_mut()
            .find(|i| i.id == issue.id)
            .ok_or("Issue no longer exists.")?;
        // Project and number are stable identifiers; editing cannot silently renumber an issue.
        issue.project_id = existing.project_id;
        issue.number = existing.number;
        issue.created_at = existing.created_at;
        issue.completed_at = existing.completion_after(issue.status)?;
        let status_changed = existing.status != issue.status;
        issue.title = issue.title.trim().into();
        *existing = issue;
        if status_changed {
            self.version = self.version.max(4);
        }
        if has_pictures {
            self.version = self.version.max(2);
        }
        Ok(())
    }
    /// Move a card before another card, or to the end of a status column.
    /// Vector order is persisted, so no schema migration or issue renumbering is needed.
    pub fn move_issue(
        &mut self,
        id: u64,
        status: Status,
        before: Option<u64>,
    ) -> Result<bool, String> {
        let index = self
            .issues
            .iter()
            .position(|i| i.id == id)
            .ok_or("Issue no longer exists.")?;
        if before == Some(id) {
            return Ok(false);
        }
        if let Some(anchor) = before {
            let target = self
                .issues
                .iter()
                .find(|i| i.id == anchor)
                .ok_or("Drop target no longer exists.")?;
            if target.status != status {
                return Err("Drop target has moved to another column.".into());
            }
        }
        let next = self.issues[index + 1..]
            .iter()
            .find(|i| i.status == status)
            .map(|i| i.id);
        if self.issues[index].status == status && next == before {
            return Ok(false);
        }
        let completed_at = self.issues[index].completion_after(status)?;
        let changed = self.issues[index].status != status;
        let mut issue = self.issues.remove(index);
        issue.completed_at = completed_at;
        issue.status = status;
        if changed {
            self.version = self.version.max(4);
        }
        let destination = match before {
            Some(anchor) => self.issues.iter().position(|i| i.id == anchor).unwrap(),
            None => self
                .issues
                .iter()
                .rposition(|i| i.status == status)
                .map_or(self.issues.len(), |i| i + 1),
        };
        self.issues.insert(destination, issue);
        Ok(true)
    }

    /// Delete a project and its issues, leaving its workspace and other projects intact.
    pub fn delete_project(&mut self, id: u64) -> Result<(), String> {
        if !self.projects.iter().any(|project| project.id == id) {
            return Err("This project no longer exists.".into());
        }
        self.issues.retain(|issue| issue.project_id != id);
        self.projects.retain(|project| project.id != id);
        Ok(())
    }

    /// Remove one teamspace and the projects and issues that belong to it.
    pub fn delete_teamspace(&mut self, id: u64) -> Result<(), String> {
        if !self.teamspaces.iter().any(|team| team.id == id) {
            return Err("This workspace no longer exists.".into());
        }
        let projects: HashSet<_> = self
            .projects
            .iter()
            .filter(|p| p.teamspace_id == id)
            .map(|p| p.id)
            .collect();
        self.issues
            .retain(|issue| !projects.contains(&issue.project_id));
        self.projects.retain(|project| project.teamspace_id != id);
        self.teamspaces.retain(|team| team.id != id);
        Ok(())
    }

    pub fn issue_counts_by_project(&self) -> HashMap<u64, IssueCounts> {
        let mut counts = HashMap::<_, IssueCounts>::new();
        for issue in &self.issues {
            let count = counts.entry(issue.project_id).or_default();
            count.total += 1;
            count.done += usize::from(issue.status == Status::Done);
            count.active += usize::from(matches!(
                issue.status,
                Status::InProgress | Status::InReview
            ));
        }
        counts
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(1..=LATEST_VERSION).contains(&self.version) {
            return Err("This data file was created by an unsupported version of Tackle.".into());
        }
        let mut ids = HashSet::new();
        for id in self
            .teamspaces
            .iter()
            .map(|t| t.id)
            .chain(
                self.teamspaces
                    .iter()
                    .flat_map(|t| t.cycles.iter().map(|c| c.id)),
            )
            .chain(self.projects.iter().map(|p| p.id))
            .chain(self.issues.iter().map(|i| i.id))
        {
            if id == 0 || id >= self.next_id || !ids.insert(id) {
                return Err("Invalid or duplicate record identifier.".into());
            }
        }
        for team in &self.teamspaces {
            if !team.cycles.is_empty() && self.version < 6 {
                return Err("Cycles require workspace format 6.".into());
            }
            cycles::validate(&team.cycles)?;
        }
        let teamspaces: HashSet<_> = self.teamspaces.iter().map(|team| team.id).collect();
        let projects: HashMap<_, _> = self
            .projects
            .iter()
            .map(|project| (project.id, project))
            .collect();
        for p in &self.projects {
            if !teamspaces.contains(&p.teamspace_id) {
                return Err("A project is missing its teamspace.".into());
            }
        }
        let mut numbers = HashSet::new();
        for i in &self.issues {
            if let Some(time) = i.created_at
                && (self.version < 3
                    || time < 0
                    || chrono::DateTime::from_timestamp(time, 0).is_none())
            {
                return Err("Invalid issue creation date or workspace format.".into());
            }
            if let Some(time) = i.completed_at
                && (self.version < 4
                    || i.status != Status::Done
                    || time < 0
                    || chrono::DateTime::from_timestamp(time, 0).is_none())
            {
                return Err("Invalid issue completion date or workspace format.".into());
            }
            if self.version < 5
                && (i.starred || i.estimate > 0 || !i.cycle.is_empty() || !i.subtasks.is_empty())
            {
                return Err("Issue details require workspace format 5.".into());
            }
            if i.subtasks.iter().any(|task| task.text.trim().is_empty()) {
                return Err("Give each sub-issue a title.".into());
            }
            crate::pictures::validate(&i.pictures)?;
            if self.version == 1 && !i.pictures.is_empty() {
                return Err("Pictures require workspace format 2.".into());
            }
            let p = projects
                .get(&i.project_id)
                .ok_or("An issue is missing its project.")?;
            if i.title.trim().is_empty()
                || i.number == 0
                || i.number >= p.next_issue
                || !numbers.insert((i.project_id, i.number))
            {
                return Err("Invalid issue title or number.".into());
            }
        }
        Ok(())
    }
    pub fn demo() -> Self {
        let mut s = Self::empty();
        let t = s.add_teamspace("Studio").unwrap();
        let p = s
            .add_project(
                t,
                "Platform",
                "PLT",
                "A little less friction. A lot more flow.",
                0,
            )
            .unwrap();
        let q = s
            .add_project(t, "Website", "WEB", "Our next chapter on the web.", 1)
            .unwrap();
        s.add_project(t, "Mobile app", "MOB", "Great work, wherever you are.", 2)
            .unwrap();
        let cards = [
            (
                "Explore keyboard-first navigation",
                Status::Backlog,
                Priority::Low,
                "",
                "Design",
            ),
            (
                "Add workspace activity feed",
                Status::Backlog,
                Priority::Medium,
                "",
                "Feature",
            ),
            (
                "Design the project overview",
                Status::Backlog,
                Priority::High,
                "Alex",
                "Design",
            ),
            (
                "Build notification preferences",
                Status::Backlog,
                Priority::Medium,
                "Sam",
                "Feature",
            ),
            (
                "Write onboarding documentation",
                Status::Backlog,
                Priority::Low,
                "",
                "Docs",
            ),
            (
                "Make search feel instantaneous",
                Status::InProgress,
                Priority::High,
                "You",
                "Improvement",
            ),
            (
                "Create the component library",
                Status::InProgress,
                Priority::Medium,
                "Alex",
                "Design",
            ),
            (
                "Refine the sign-in experience",
                Status::InReview,
                Priority::High,
                "Sam",
                "Improvement",
            ),
            (
                "Set up the project foundation",
                Status::Done,
                Priority::Medium,
                "You",
                "Feature",
            ),
            (
                "Define our design principles",
                Status::Done,
                Priority::Low,
                "Alex",
                "Design",
            ),
        ];
        for (title, status, priority, assignee, label) in cards {
            s.add_issue(Issue {
                id: 0,
                project_id: p,
                number: 0,
                title: title.into(),
                created_at: None,
                completed_at: None,
                pictures: vec![],
                description: String::new(),
                status,
                priority,
                assignee: assignee.into(),
                label: label.into(),
                starred: false,
                estimate: 0,
                cycle: String::new(),
                subtasks: vec![],
            })
            .unwrap();
        }
        s.add_issue(Issue {
            id: 0,
            project_id: q,
            number: 0,
            title: "Sketch the new homepage".into(),
            created_at: None,
            completed_at: None,
            description: String::new(),
            pictures: vec![],
            status: Status::Backlog,
            priority: Priority::Medium,
            assignee: "You".into(),
            label: "Design".into(),
            starred: false,
            estimate: 0,
            cycle: String::new(),
            subtasks: vec![],
        })
        .unwrap();
        let descriptions = [
            "Make every action accessible from the keyboard, with intuitive shortcuts and effortless focus management.",
            "Stream real-time local events, status transitions, and commit references into a clean chronological timeline.",
            "Bring project goals, milestones, and progress together in one focused overview.",
            "Allow granular control over native notifications and quiet hours.",
            "Help every new teammate find their flow with thoughtful, practical documentation.",
            "Surface the right issue immediately with responsive local search and useful filters.",
            "Build a cohesive collection of accessible, reusable interface components.",
            "Create a welcoming, frictionless sign-in experience.",
            "Initialize native macOS window shell, local persistence, and the application structure.",
            "Establish core aesthetic tenets: crisp typography, purposeful motion, and focus.",
            "An interactive introduction to Tackle on the web.",
        ];
        for (index, issue) in s.issues.iter_mut().enumerate() {
            issue.description = descriptions[index].into();
            issue.starred = [0, 2, 5].contains(&index);
            issue.estimate = [3, 5, 3, 2, 2, 5, 8, 3, 5, 2, 3][index];
            issue.cycle = "Cycle 14 · Active".into();
            if [0, 2, 5, 6, 7].contains(&index) {
                let count = if [0, 5].contains(&index) { 3 } else { 2 };
                let done = if index == 2 { 1 } else { 2 };
                issue.subtasks = (0..count)
                    .map(|n| Subtask {
                        text: [
                            "Define acceptance criteria",
                            "Build and refine the experience",
                            "Verify keyboard interactions",
                        ][n]
                            .into(),
                        done: n < done,
                    })
                    .collect();
            }
        }
        s.version = 5;
        s
    }
}
