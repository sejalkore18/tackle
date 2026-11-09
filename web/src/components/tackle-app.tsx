"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import { api, post, RequestError, purgeUnavailableDrafts } from "../lib/client";
import {
  blankIssue,
  assigneeLabel,
  memberAssignee,
  colors,
  inToday,
  labelColor,
  priorities,
  type Issue,
  type IssueInput,
  type Mutation,
  type Project,
  type ProjectInput,
  type Status,
  type Workspace,
  type WorkspaceSummary,
} from "../lib/model";
import { AuthForm } from "./auth-form";
import { Icon } from "./icons";
import { IssueEditor, toInput } from "./issue-editor";
import { Avatar, IssueViews } from "./issue-views";
import { ProjectEditor, WorkspaceEditor } from "./project-editor";
import { Settings } from "./settings";
import { Pwa } from "./pwa";

type Page = "today" | "all" | "projects" | "settings" | string;
export function TackleApp() {
  const [username, setUsername] = useState<string | null>(null),
    [loading, setLoading] = useState(true);
  const [workspaces, setWorkspaces] = useState<WorkspaceSummary[]>([]),
    [workspace, setWorkspace] = useState<Workspace | null>(null);
  const [page, setPage] = useState<Page>("all"),
    [view, setView] = useState<"board" | "list">("board"),
    [theme, setTheme] = useState("dark");
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [readOnly, setReadOnly] = useState(false),
    [saved, setSaved] = useState("");
  const [query, setQuery] = useState(""),
    [label, setLabel] = useState(""),
    [priority, setPriority] = useState(""),
    [assignee, setAssignee] = useState("");
  const [sidebar, setSidebar] = useState(false),
    [editor, setEditor] = useState<IssueInput | null>(null);
  const [projectEditor, setProjectEditor] = useState<
      ProjectInput | null | undefined
    >(undefined),
    [workspaceEditor, setWorkspaceEditor] = useState(false);
  const [projectDrag, setProjectDrag] = useState<string | null>(null);
  const [mobile, setMobile] = useState(false),
    [filtersOpen, setFiltersOpen] = useState(false);
  const navigation = useRef<HTMLElement>(null);
  const search = useRef<HTMLInputElement>(null),
    locked = useRef(false);
  const isEditing = !!editor || projectEditor !== undefined || workspaceEditor;
  useEffect(() => {
    const query = matchMedia("(max-width: 900px)");
    const changed = () => setMobile(query.matches);
    changed();
    query.addEventListener("change", changed);
    return () => query.removeEventListener("change", changed);
  }, []);
  useEffect(() => {
    if (!sidebar || !mobile) return;
    const drawer = navigation.current;
    drawer
      ?.querySelector<HTMLElement>(
        "button:not(:disabled), select:not(:disabled)",
      )
      ?.focus();
    const trap = (event: KeyboardEvent) => {
      if (event.key !== "Tab") return;
      const controls = Array.from(
        drawer?.querySelectorAll<HTMLElement>(
          "button:not(:disabled), select:not(:disabled)",
        ) ?? [],
      );
      const first = controls[0],
        last = controls.at(-1);
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last?.focus();
      }
      if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first?.focus();
      }
    };
    window.addEventListener("keydown", trap);
    return () => {
      window.removeEventListener("keydown", trap);
      document
        .querySelector<HTMLElement>('button[aria-label="Open navigation"]')
        ?.focus();
    };
  }, [sidebar, mobile]);
  const clearAccount = useCallback(() => {
    setLoading(false);
    setUsername(null);
    setWorkspace(null);
    setWorkspaces([]);
    setEditor(null);
    setProjectEditor(undefined);
    setWorkspaceEditor(false);
    setSidebar(false);
    setPage("all");
    setQuery("");
    setLabel("");
    setPriority("");
    setAssignee("");
  }, []);
  useEffect(() => {
    try {
      const selectedTheme = localStorage.getItem("tackle:appearance");
      if (selectedTheme === "light") setTheme("light");
    } catch {
      /* Appearance defaults to Dark. */
    }
    void api<{ username: string }>("/auth")
      .then((user) => setUsername(user.username))
      .catch((e) => {
        setLoading(false);
        if (!(e instanceof RequestError && e.status === 401))
          setError(e.message);
      });
  }, []);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  const load = useCallback(
    async (id: string) => {
      try {
        const w = await api<Workspace>(`/workspaces/${id}`);
        setWorkspace(w);
        setReadOnly(false);
        setError("");
        return w;
      } catch (e) {
        if (e instanceof RequestError && e.status === 401) clearAccount();
        if (e instanceof RequestError && e.status === 403) {
          setWorkspace(null);
          setEditor(null);
          try {
            for (const key of Object.keys(localStorage))
              if (key.startsWith(`tackle:draft:${username}:${id}:`))
                localStorage.removeItem(key);
          } catch {
            /* No private API data is cached. */
          }
        }
        if (e instanceof RequestError && e.status === 422) setReadOnly(true);
        throw e;
      }
    },
    [clearAccount, username],
  );
  useEffect(() => {
    if (!username) return;
    let active = true;
    setLoading(true);
    void (async () => {
      try {
        const list = await api<WorkspaceSummary[]>("/workspaces");
        if (!active) return;
        try {
          purgeUnavailableDrafts(
            username,
            list.map((w) => w.id),
          );
        } catch {
          setError(
            "Could not remove drafts for workspaces you can no longer access. Clear this account’s browser data on this device.",
          );
        }
        setWorkspaces(list);
        let preferred: string | null = null;
        try {
          preferred = localStorage.getItem(`tackle:workspace:${username}`);
        } catch {
          /* Use the first workspace. */
        }
        const selected = list.find((w) => w.id === preferred) ?? list[0];
        if (selected) {
          const w = await api<Workspace>(`/workspaces/${selected.id}`);
          if (active) {
            setWorkspace(w);
            setReadOnly(false);
            setError("");
          }
        } else {
          setWorkspace(null);
          setPage("settings");
        }
      } catch (e) {
        if (active) {
          setError((e as Error).message);
          if (e instanceof RequestError && e.status === 401) clearAccount();
        }
      } finally {
        if (active) setLoading(false);
      }
    })();
    return () => {
      active = false;
    };
  }, [username, clearAccount]);
  const refresh = useCallback(async () => {
    if (locked.current || isEditing || !username) return;
    locked.current = true;
    setBusy(true);
    try {
      const list = await api<WorkspaceSummary[]>("/workspaces");
      setWorkspaces(list);
      try {
        purgeUnavailableDrafts(
          username,
          list.map((w) => w.id),
        );
      } catch {
        setError(
          "Could not remove drafts for unavailable workspaces from this device.",
        );
      }
      if (workspace && list.some((w) => w.id === workspace.id))
        await load(workspace.id);
      else {
        setWorkspace(null);
        if (list[0]) await load(list[0].id);
      }
    } catch (e) {
      setError((e as Error).message);
    } finally {
      locked.current = false;
      setBusy(false);
    }
  }, [isEditing, username, workspace, load]);
  useEffect(() => {
    const focus = () => {
      if (navigator.onLine) void refresh();
    };
    window.addEventListener("focus", focus);
    window.addEventListener("online", focus);
    return () => {
      window.removeEventListener("focus", focus);
      window.removeEventListener("online", focus);
    };
  }, [refresh]);
  const navigate = (next: string) => {
    setPage(next);
    setSidebar(false);
    setQuery("");
    setLabel("");
    setPriority("");
    setAssignee("");
  };
  const addIssue = useCallback(
    (status: Status = "Backlog") => {
      if (!workspace || busy || readOnly) return;
      const project =
        workspace.projects.find((p) => p.id === page) ?? workspace.projects[0];
      if (project) setEditor(blankIssue(project.id, status));
      else setProjectEditor(null);
    },
    [workspace, busy, readOnly, page],
  );
  useEffect(() => {
    const handle = (e: KeyboardEvent) => {
      if (!username || isEditing) return;
      const target = e.target as HTMLElement,
        typing =
          target.matches("input, textarea, select") || target.isContentEditable;
      if (
        (e.key.toLowerCase() === "n" && !typing && !e.altKey && !e.ctrlKey) ||
        ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "n")
      ) {
        e.preventDefault();
        addIssue();
      }
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        search.current?.focus();
      }
      if ((e.metaKey || e.ctrlKey) && e.key === ",") {
        e.preventDefault();
        setPage("settings");
      }
      if ((e.metaKey || e.ctrlKey) && (e.key === "1" || e.key === "2")) {
        e.preventDefault();
        setView(e.key === "1" ? "board" : "list");
      }
      if (e.key === "Escape") setSidebar(false);
    };
    window.addEventListener("keydown", handle);
    return () => window.removeEventListener("keydown", handle);
  }, [username, isEditing, addIssue]);
  const commit = async (
    operation: Mutation,
    revision = workspace?.revision ?? null,
    requestId = crypto.randomUUID(),
  ) => {
    if (readOnly)
      throw new Error(
        "This workspace is read-only until its saved data is repaired and reloaded. Your draft is preserved.",
      );
    if (!workspace || locked.current)
      throw new Error("Wait for the current operation to finish.");
    const id = workspace.id;
    locked.current = true;
    setBusy(true);
    setError("");
    try {
      const w = await api<Workspace>(
        `/workspaces/${id}`,
        post({ revision, operation, requestId }),
      );
      setWorkspace(w);
      setSaved("All changes saved");
      setWorkspaces((list) =>
        list.map((item) =>
          item.id === w.id ? { id: w.id, name: w.name } : item,
        ),
      );
    } catch (e) {
      if (e instanceof RequestError && e.status === 409) {
        try {
          await load(id);
        } catch {
          /* Keep the original save error and draft. */
        }
      }
      if (e instanceof RequestError && e.status === 401) clearAccount();
      if (e instanceof RequestError && e.status === 403) {
        setWorkspace(null);
        setEditor(null);
      }
      if (e instanceof RequestError && e.status === 422) setReadOnly(true);
      setError((e as Error).message);
      throw e;
    } finally {
      locked.current = false;
      setBusy(false);
    }
  };
  const selectWorkspace = async (id: string) => {
    if (busy || workspace?.id === id) return;
    setBusy(true);
    setWorkspace(null);
    navigate("all");
    try {
      await load(id);
      localStorage.setItem(`tackle:workspace:${username}`, id);
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const currentProject = workspace?.projects.find((p) => p.id === page);
  const allIssues = workspace?.issues ?? [],
    projects = workspace?.projects ?? [];
  const shown = allIssues.filter(
    (i) =>
      (page === "today"
        ? inToday(i)
        : currentProject
          ? i.projectId === currentProject.id
          : true) &&
      (!query ||
        `${i.title} ${i.description} ${projects.find((p) => p.id === i.projectId)?.key}-${i.number}`
          .toLowerCase()
          .includes(query.toLowerCase())) &&
      (!label || i.label === label) &&
      (!priority || i.priority === priority) &&
      (!assignee ||
        (assignee === "__none" ? !i.assignee : i.assignee === assignee)),
  );
  const move = (id: string, status: Status, before: string | null) => {
    void commit({ type: "moveIssue", id, status, before }).catch(() => {});
  };
  if (loading)
    return (
      <main className="loading">
        <img src="/Tackle-mark.svg" width="36" height="36" alt="" />
        <p>Opening your workspace…</p>
      </main>
    );
  if (!username)
    return (
      <>
        <Pwa editing={false} />
        <AuthForm
          onSignedIn={(name) => {
            setError("");
            setLoading(true);
            setUsername(name);
          }}
        />
        {error && (
          <div className="global-error" role="alert">
            {error}
          </div>
        )}
      </>
    );
  return (
    <div className="app-shell">
      {sidebar && (
        <button
          className="sidebar-scrim"
          tabIndex={-1}
          aria-label="Close navigation"
          onClick={() => setSidebar(false)}
        />
      )}
      <aside
        ref={navigation}
        inert={mobile && !sidebar}
        aria-hidden={mobile && !sidebar ? true : undefined}
        className={`sidebar ${sidebar ? "sidebar-open" : ""}`}
        aria-label="Workspace navigation"
      >
        <div className="brand">
          <img src="/Tackle-mark.svg" alt="" width="20" height="20" />
          <strong>Tackle</strong>
          <span className="mono platform-tag">WEB</span>
          <button
            className="icon-button mobile-only"
            aria-label="Close navigation"
            onClick={() => setSidebar(false)}
          >
            <Icon name="close" />
          </button>
        </div>
        <div className="sidebar-body">
          <div className="workspace-picker">
            <span className="workspace-avatar">
              {workspace?.name[0]?.toUpperCase() ?? "T"}
            </span>
            <label>
              <span className="sr-only">Workspace</span>
              <select
                aria-label="Workspace"
                value={workspace?.id ?? ""}
                disabled={busy}
                onChange={(e) => void selectWorkspace(e.target.value)}
              >
                {!workspace && <option value="">Select workspace</option>}
                {workspaces.map((w) => (
                  <option key={w.id} value={w.id}>
                    {w.name}
                  </option>
                ))}
              </select>
              <small>Workspace · {projects.length} projects</small>
            </label>
            <button
              className="icon-button"
              aria-label="Create workspace"
              title="Create workspace"
              onClick={() => setWorkspaceEditor(true)}
              disabled={busy}
            >
              <Icon name="plus" size={12} />
            </button>
          </div>
          <div className="sidebar-actions">
            <button
              onClick={() => addIssue()}
              disabled={busy || readOnly || !workspace}
            >
              <Icon name="compose" /> New issue<kbd>N</kbd>
            </button>
            <button
              className="icon-button"
              aria-label="Search issues"
              onClick={() => {
                navigate("all");
                setTimeout(() => search.current?.focus(), 0);
              }}
            >
              <Icon name="search" />
            </button>
          </div>
          <h2 className="nav-section">Workspace</h2>
          <nav>
            {[
              {
                id: "today",
                label: "Today",
                icon: "calendar" as const,
                count: allIssues.filter((i) => inToday(i)).length,
              },
              {
                id: "all",
                label: "All issues",
                icon: "list" as const,
                count: allIssues.length,
              },
              { id: "projects", label: "Projects", icon: "projects" as const },
            ].map((item) => (
              <button
                key={item.id}
                className={`nav-row ${page === item.id ? "active" : ""}`}
                onClick={() => navigate(item.id)}
              >
                <Icon name={item.icon} />
                <span>{item.label}</span>
                {item.count !== undefined && (
                  <small className="mono">{item.count}</small>
                )}
              </button>
            ))}
          </nav>
          <div className="nav-section section-with-action">
            <h2>Projects</h2>
            <button
              className="icon-button"
              aria-label="Create project"
              onClick={() => setProjectEditor(null)}
              disabled={!workspace || busy || readOnly}
            >
              <Icon name="plus" />
            </button>
          </div>
          <nav>
            {projects.map((p) => (
              <button
                key={p.id}
                draggable={!busy && !readOnly}
                onDragStart={(e) => {
                  setProjectDrag(p.id);
                  e.dataTransfer.setData("text/plain", p.id);
                }}
                onDragEnd={() => setProjectDrag(null)}
                onDragOver={(e) => {
                  if (projectDrag) e.preventDefault();
                }}
                onDrop={(e) => {
                  e.preventDefault();
                  if (projectDrag)
                    void commit({
                      type: "moveProject",
                      id: projectDrag,
                      before: p.id,
                    }).catch(() => {});
                  setProjectDrag(null);
                }}
                className={`nav-row ${page === p.id ? "active" : ""}`}
                onClick={() => navigate(p.id)}
              >
                <span
                  className="project-dot"
                  style={{ background: colors[p.color] }}
                />
                <span>{p.name}</span>
                <small className="mono">
                  {
                    allIssues.filter(
                      (i) => i.projectId === p.id && i.status !== "Done",
                    ).length
                  }
                </small>
              </button>
            ))}
          </nav>
        </div>
        <footer className="sidebar-footer">
          <Avatar name={username} />
          <span title={username}>{username}</span>
          <button
            className={`icon-button ${page === "settings" ? "selected" : ""}`}
            aria-label="Settings"
            onClick={() => navigate("settings")}
          >
            <Icon name="settings" />
          </button>
        </footer>
      </aside>
      <main className="main-pane" inert={mobile && sidebar}>
        <header className="app-header">
          <button
            className="icon-button mobile-only"
            aria-label="Open navigation"
            onClick={() => setSidebar(true)}
          >
            <Icon name="sidebar" />
          </button>
          <div className="breadcrumb">
            <Icon name="projects" />
            <span>{workspace?.name ?? "Tackle"}</span>
            <span className="slash">/</span>
            {currentProject && (
              <span
                className="project-dot"
                style={{ background: colors[currentProject.color] }}
              />
            )}
            <strong>
              {currentProject?.name ??
                {
                  today: "Today",
                  all: "All issues",
                  projects: "Projects",
                  settings: "Settings",
                }[page] ??
                "All issues"}
            </strong>
            {currentProject && (
              <span className="platform-tag mono">{currentProject.key}</span>
            )}
          </div>
          <div className="header-actions">
            <span className="save-state" role="status">
              <span className={`connection-dot ${busy ? "pending" : ""}`} />
              {busy ? "Saving…" : saved || "Workspace connected"}
            </span>
            {page === "projects" ? (
              <button
                className="primary"
                disabled={!workspace || busy || readOnly}
                onClick={() => setProjectEditor(null)}
              >
                <Icon name="plus" /> New project
              </button>
            ) : (
              page !== "settings" && (
                <button
                  className="primary"
                  disabled={!workspace || busy || readOnly}
                  onClick={() => addIssue()}
                  aria-label="New issue"
                >
                  <Icon name="plus" />
                  <span>New issue</span>
                </button>
              )
            )}
            <button
              className="icon-button"
              aria-label="Reload data"
              title="Reload data"
              disabled={busy || isEditing}
              onClick={() => void refresh()}
            >
              <Icon name="reload" className={busy ? "spin" : ""} />
            </button>
          </div>
        </header>
        <Pwa editing={isEditing} />
        {error && (
          <div role="alert" className="global-error">
            {error}
            {readOnly && " Read-only until the saved data is repaired."}
            <button
              className="icon-button"
              aria-label="Dismiss error"
              onClick={() => setError("")}
            >
              <Icon name="close" size={12} />
            </button>
          </div>
        )}
        {page === "settings" ? (
          <Settings
            key={workspace?.id ?? "none"}
            username={username}
            workspace={workspace}
            busy={busy}
            theme={theme}
            onTheme={(t) => {
              try {
                localStorage.setItem("tackle:appearance", t);
                setTheme(t);
              } catch {
                setError("Could not save the appearance preference.");
              }
            }}
            onLogout={async () => {
              await api("/auth", { method: "DELETE" });
              clearAccount();
              setError("");
            }}
            onAddMember={(name) =>
              commit({ type: "addMember", username: name })
            }
            onEditProject={(p) =>
              setProjectEditor({
                id: p.id,
                name: p.name,
                key: p.key,
                description: p.description,
                color: p.color,
              })
            }
            onCreateWorkspace={() => setWorkspaceEditor(true)}
            onRename={(name) => commit({ type: "renameWorkspace", name })}
          />
        ) : !workspace ? (
          <div className="empty-state">
            <Icon name="projects" size={32} />
            <h1>Your next chapter starts here</h1>
            <p>
              Create a workspace to bring your projects and issues together.
            </p>
            <button
              className="primary"
              onClick={() => setWorkspaceEditor(true)}
            >
              Create workspace
            </button>
          </div>
        ) : page === "projects" ? (
          <div className="projects-page page-scroll">
            <p className="eyebrow">Workspace roadmap</p>
            <h1>Projects</h1>
            <p className="page-subtitle">
              A little less friction. A lot more flow.
            </p>
            <div className="project-grid">
              {projects.map((p) => {
                const issues = allIssues.filter((i) => i.projectId === p.id),
                  done = issues.filter((i) => i.status === "Done").length,
                  active = issues.filter(
                    (i) => i.status === "InProgress" || i.status === "InReview",
                  ).length;
                return (
                  <article key={p.id} className="project-card">
                    <button
                      className="project-card-main"
                      onClick={() => navigate(p.id)}
                    >
                      <span className="project-card-title">
                        <span
                          className="project-dot"
                          style={{ background: colors[p.color] }}
                        />
                        <strong>{p.name}</strong>
                        <span className="mono platform-tag">{p.key}</span>
                      </span>
                      <p>{p.description || "A place for your next idea."}</p>
                      <span className="project-progress">
                        <span
                          style={{
                            background: colors[p.color],
                            width: `${issues.length ? (done / issues.length) * 100 : 0}%`,
                          }}
                        />
                      </span>
                      <span className="project-metrics">
                        <span>
                          {done}/{issues.length} completed
                        </span>
                        <span>
                          <i />
                          {active} active
                        </span>
                      </span>
                    </button>
                    <footer>
                      <button
                        className="text-button"
                        disabled={busy || readOnly}
                        onClick={() =>
                          setProjectEditor({
                            id: p.id,
                            name: p.name,
                            key: p.key,
                            description: p.description,
                            color: p.color,
                          })
                        }
                      >
                        Edit project
                      </button>
                    </footer>
                  </article>
                );
              })}
              <button
                className="new-project-card"
                disabled={busy || readOnly}
                onClick={() => setProjectEditor(null)}
              >
                <Icon name="plus" /> Create project
              </button>
            </div>
          </div>
        ) : (
          <>
            <div className={`toolbar ${filtersOpen ? "filters-open" : ""}`}>
              <div className="view-controls">
                <div className="segmented">
                  <button
                    aria-pressed={view === "board"}
                    className={view === "board" ? "selected" : ""}
                    onClick={() => setView("board")}
                  >
                    <Icon name="board" /> Board
                  </button>
                  <button
                    aria-pressed={view === "list"}
                    className={view === "list" ? "selected" : ""}
                    onClick={() => setView("list")}
                  >
                    <Icon name="list" /> List
                  </button>
                </div>
                <span className="count mono">{shown.length} issues</span>
                <button
                  className="icon-button mobile-only filter-toggle"
                  aria-label="Show filters"
                  aria-expanded={filtersOpen}
                  onClick={() => setFiltersOpen(!filtersOpen)}
                >
                  <Icon name="filter" />
                </button>
              </div>
              <div className="label-filters">
                <button
                  className={!label ? "selected" : ""}
                  onClick={() => setLabel("")}
                >
                  All
                </button>
                {["Design", "Feature", "Improvement", "Docs", "Bug"].map(
                  (l) => (
                    <button
                      key={l}
                      className={label === l ? "selected" : ""}
                      onClick={() => setLabel(label === l ? "" : l)}
                    >
                      <span
                        className="label-dot"
                        style={{ color: labelColor(l) }}
                      />
                      {l}
                    </button>
                  ),
                )}
              </div>
              <div className="toolbar-filters">
                <label className="sr-only" htmlFor="priority-filter">
                  Filter priority
                </label>
                <select
                  id="priority-filter"
                  value={priority}
                  onChange={(e) => setPriority(e.target.value)}
                >
                  <option value="">All priorities</option>
                  {priorities.map((p) => (
                    <option key={p}>{p}</option>
                  ))}
                </select>
                <label className="sr-only" htmlFor="assignee-filter">
                  Filter assignee
                </label>
                <select
                  id="assignee-filter"
                  value={assignee}
                  onChange={(e) => setAssignee(e.target.value)}
                >
                  <option value="">All assignees</option>
                  <option value="__none">Unassigned</option>
                  {[
                    ...new Set([
                      "AI",
                      ...workspace.members.map(memberAssignee),
                      ...allIssues.map((i) => i.assignee).filter(Boolean),
                    ]),
                  ].map((n) => (
                    <option key={n} value={n}>
                      {assigneeLabel(n)}
                    </option>
                  ))}
                </select>
                <label className="search-field">
                  <Icon name="search" />
                  <input
                    ref={search}
                    aria-label="Search issues"
                    placeholder="Search issues…"
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                  />
                  {query && (
                    <button
                      className="icon-button"
                      aria-label="Clear search"
                      onClick={() => setQuery("")}
                    >
                      <Icon name="close" size={12} />
                    </button>
                  )}
                </label>
              </div>
            </div>
            {(label || priority || query || assignee) && (
              <div className="filter-summary">
                <Icon name="filter" size={12} />
                <span>{shown.length} matching issues</span>
                <button
                  className="text-button"
                  onClick={() => {
                    setLabel("");
                    setPriority("");
                    setQuery("");
                    setAssignee("");
                  }}
                >
                  Clear filters
                </button>
              </div>
            )}
            <IssueViews
              issues={shown}
              projects={projects}
              view={view}
              busy={busy || readOnly}
              onOpen={(i) => setEditor(toInput(i))}
              onAdd={addIssue}
              onMove={move}
            />
          </>
        )}
      </main>
      {editor && workspace && (
        <IssueEditor
          key={`${workspace.id}:${editor.id ?? "new"}`}
          workspace={workspace}
          username={username}
          initial={editor}
          readOnly={readOnly}
          onClose={() => setEditor(null)}
          onSave={(issue, revision, requestId) =>
            commit({ type: "saveIssue", issue }, revision, requestId)
          }
          onDelete={(id, revision) =>
            commit({ type: "deleteIssue", id }, revision)
          }
        />
      )}
      {projectEditor !== undefined && workspace && (
        <ProjectEditor
          initial={projectEditor ?? undefined}
          onClose={() => setProjectEditor(undefined)}
          onSave={(project) => commit({ type: "saveProject", project })}
        />
      )}
      {workspaceEditor && (
        <WorkspaceEditor
          onClose={() => setWorkspaceEditor(false)}
          onSave={async (name, requestId) => {
            const w = await api<Workspace>(
              "/workspaces",
              post({ name, requestId }),
            );
            setWorkspaces((list) => [...list, { id: w.id, name: w.name }]);
            setWorkspace(w);
            try {
              localStorage.setItem(`tackle:workspace:${username}`, w.id);
            } catch {
              setError(
                "Workspace saved; this browser could not remember the selection.",
              );
            }
            navigate("projects");
          }}
        />
      )}
    </div>
  );
}
