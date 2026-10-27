use serde::{Deserialize, Serialize};
use std::collections::HashSet;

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
    pub fn icon(self) -> &'static str {
        match self {
            Self::Urgent => "!",
            Self::High => "H",
            Self::Medium => "M",
            Self::Low => "L",
            Self::None => "—",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Teamspace {
    pub id: u64,
    pub name: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub id: u64,
    pub teamspace_id: u64,
    pub name: String,
    pub key: String,
    pub description: String,
    pub color: usize,
    pub next_issue: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Issue {
    pub id: u64,
    pub project_id: u64,
    pub number: u64,
    pub title: String,
    pub description: String,
    pub status: Status,
    pub priority: Priority,
    pub assignee: String,
    pub label: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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
        });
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
        let key = key.trim().to_ascii_uppercase();
        if !self.teamspaces.iter().any(|t| t.id == teamspace_id) {
            return Err("Teamspace no longer exists.".into());
        }
        if name.is_empty() {
            return Err("Give your project a name.".into());
        }
        if key.is_empty()
            || key.len() > 8
            || !key
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            return Err("Use 1–8 letters or numbers for the project key.".into());
        }
        if self
            .projects
            .iter()
            .any(|p| p.teamspace_id == teamspace_id && p.key == key)
        {
            return Err("This project key is already used in this teamspace.".into());
        }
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
    pub fn add_issue(&mut self, mut issue: Issue) -> Result<u64, String> {
        if issue.title.trim().is_empty() {
            return Err("Give your issue a title.".into());
        }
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
        self.issues.push(issue);
        Ok(id)
    }
    pub fn update_issue(&mut self, mut issue: Issue) -> Result<(), String> {
        if issue.title.trim().is_empty() {
            return Err("Give your issue a title.".into());
        }
        let existing = self
            .issues
            .iter_mut()
            .find(|i| i.id == issue.id)
            .ok_or("Issue no longer exists.")?;
        // Project and number are stable identifiers; editing cannot silently renumber an issue.
        issue.project_id = existing.project_id;
        issue.number = existing.number;
        issue.title = issue.title.trim().into();
        *existing = issue;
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
        let mut issue = self.issues.remove(index);
        issue.status = status;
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

    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("This data file was created by an unsupported version of Tackle.".into());
        }
        let mut ids = HashSet::new();
        for id in self
            .teamspaces
            .iter()
            .map(|t| t.id)
            .chain(self.projects.iter().map(|p| p.id))
            .chain(self.issues.iter().map(|i| i.id))
        {
            if id == 0 || id >= self.next_id || !ids.insert(id) {
                return Err("Invalid or duplicate record identifier.".into());
            }
        }
        for p in &self.projects {
            if !self.teamspaces.iter().any(|t| t.id == p.teamspace_id) {
                return Err("A project is missing its teamspace.".into());
            }
        }
        let mut numbers = HashSet::new();
        for i in &self.issues {
            let p = self
                .projects
                .iter()
                .find(|p| p.id == i.project_id)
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
            s.add_issue(Issue { id: 0, project_id: p, number: 0, title: title.into(), description: "This is a sample issue. Edit it, move it across the board, or create something of your own.\n\nYour changes are saved automatically on this Mac.".into(), status, priority, assignee: assignee.into(), label: label.into() }).unwrap();
        }
        s.add_issue(Issue {
            id: 0,
            project_id: q,
            number: 0,
            title: "Sketch the new homepage".into(),
            description: "Find a clear story for our next launch.".into(),
            status: Status::Backlog,
            priority: Priority::Medium,
            assignee: "You".into(),
            label: "Design".into(),
        })
        .unwrap();
        s
    }
}
