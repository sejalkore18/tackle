import { colors, type Issue, type Project } from "../lib/model";
import { Icon, IdTag } from "./icons";

export function Projects({
  projects,
  issues,
  busy,
  onOpen,
  onEdit,
  onCreate,
}: {
  projects: Project[];
  issues: Issue[];
  busy: boolean;
  onOpen: (id: string) => void;
  onEdit: (project: Project) => void;
  onCreate: () => void;
}) {
  const summaries = new Map(
    projects.map((project) => [project.id, { total: 0, done: 0, active: 0 }]),
  );
  for (const issue of issues) {
    const summary = summaries.get(issue.projectId);
    if (!summary) continue;
    summary.total++;
    if (issue.status === "Done") summary.done++;
    if (issue.status === "InProgress" || issue.status === "InReview")
      summary.active++;
  }

  const done = issues.filter((issue) => issue.status === "Done").length;
  const overall = issues.length ? Math.round((done / issues.length) * 100) : 0;

  return (
    <div className="projects-page page-scroll">
      <div className="workspace-page-heading">
        <h1>Projects</h1>
        <p>
          {projects.length} {projects.length === 1 ? "project" : "projects"}{" "}
          with {issues.length} {issues.length === 1 ? "issue" : "issues"} in
          this workspace, {overall}% complete.
        </p>
      </div>
      <div className="project-grid">
        {projects.map((project) => {
          const summary = summaries.get(project.id)!;
          const percent = summary.total
            ? Math.round((summary.done / summary.total) * 100)
            : 0;
          const color = colors[project.color];
          return (
            <article key={project.id} className="project-card">
              <button
                className="project-card-main"
                onClick={() => onOpen(project.id)}
              >
                <span className="project-card-title">
                  <Icon
                    name="projects"
                    className="project-card-mark"
                    style={{ color }}
                  />
                  <strong>{project.name}</strong>
                  <IdTag text={project.key} color={color} />
                  <Icon name="arrow" className="project-card-arrow" />
                </span>
                {project.description && (
                  <span className="project-description">
                    {project.description}
                  </span>
                )}
                <span className="project-progress-summary">
                  <span>
                    {summary.done} of {summary.total} complete
                  </span>
                  <span className="mono" style={{ color }}>
                    {percent}%
                  </span>
                </span>
                <span className="project-progress" aria-hidden="true">
                  <span style={{ background: color, width: `${percent}%` }} />
                </span>
              </button>
              <footer>
                <span className="project-activity">
                  <span className="project-activity-dot" />
                  {summary.active} active
                </span>
                <button
                  className="text-button"
                  disabled={busy}
                  onClick={() => onEdit(project)}
                >
                  Edit project
                </button>
              </footer>
            </article>
          );
        })}
      </div>
      {!projects.length && (
        <section className="project-empty">
          <Icon name="projects" size={24} />
          <h2>Create your first project</h2>
          <p>Give your issues a place to live and track their progress here.</p>
          <button className="primary" onClick={onCreate} disabled={busy}>
            <Icon name="plus" /> Create project
          </button>
        </section>
      )}
    </div>
  );
}
