"use client";
import {
  useCallback,
  useEffect,
  useEffectEvent,
  useRef,
  useState,
} from "react";
import { preload } from "react-dom";
import { api, post, RequestError, purgeUnavailableDrafts } from "../lib/client";
import {
  blankIssue,
  assigneeLabel,
  memberAssignee,
  colors,
  inToday,
  labelColor,
  mutation,
  priorities,
  type Issue,
  type IssueInput,
  type Mutation,
  type MutationResult,
  type Project,
  type ProjectInput,
  type Status,
  type Workspace,
  type WorkspaceSnapshot,
  type WorkspaceSummary,
} from "../lib/model";
import {
  cachedWorkspace,
  rememberWorkspace,
  forgetWorkspace,
} from "../lib/workspace-cache";
import {
  clearOutbox,
  pendingWorkspace,
  purgeUnavailableOutboxes,
  readOutbox,
  saveOutbox,
  type Outbox,
} from "../lib/workspace-outbox";
import { AuthForm } from "./auth-form";
import { Icon, IdTag } from "./icons";
import { IssueEditor, toInput, type PictureChanges } from "./issue-editor";
import { uploadPicture } from "../lib/picture-upload";
import { Avatar, IssueViews } from "./issue-views";
import { FilterDialog } from "./issue-filters";
import {
  activeCount,
  emptyColumnFilters,
  emptyFilter,
  matchesFilter,
  type ColumnFilters,
} from "../lib/filters";
import { ProjectEditor, WorkspaceEditor } from "./project-editor";
import { downloadBackup } from "../lib/backup";
import {
  announceWorkspaceDeletion,
  onWorkspaceDeleted,
  purgeDeletedWorkspace,
} from "../lib/workspace-deletion";
import { Settings } from "./settings";
import { Projects } from "./projects";
import { Pwa, useKeyboardInset } from "./pwa";
import { Notice, ToastViewport } from "./notice";

type Page = "today" | "all" | "projects" | "settings" | string;
const sidebarPreference = "tackle:sidebar-collapsed";

export function TackleApp() {
  preload("/fonts/IBMPlexSans-Regular.ttf", {
    as: "font",
    type: "font/ttf",
    crossOrigin: "anonymous",
  });
  const [username, setUsername] = useState<string | null>(null),
    [loading, setLoading] = useState(true);
  const [sessionCheck, setSessionCheck] = useState(0);
  const [openingId, setOpeningId] = useState<string | null>(null);
  const [workspaces, setWorkspaces] = useState<WorkspaceSummary[]>([]),
    [workspace, setWorkspace] = useState<
      (Workspace & { loadVersion?: string | null }) | null
    >(null);
  const [page, setPage] = useState<Page>("all"),
    [view, setView] = useState<"board" | "list">("board"),
    [theme, setTheme] = useState("dark");
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [readOnly, setReadOnly] = useState(false),
    [saved, setSaved] = useState("");
  const [pending, setPending] = useState(0);
  const [syncStep, advanceSync] = useState(0);
  const [syncError, setSyncError] = useState("");
  const outbox = useRef<Outbox | null>(null);
  const sending = useRef(false);
  const acceptedRevisions = useRef(new Set<string | null>());
  const [query, setQuery] = useState(""),
    [label, setLabel] = useState(""),
    [priority, setPriority] = useState(""),
    [assignee, setAssignee] = useState(""),
    [advanced, setAdvanced] = useState(emptyFilter),
    [advancedAnchor, setAdvancedAnchor] = useState<HTMLButtonElement | null>(
      null,
    ),
    // Column filters are view-only and scoped to a workspace page.
    [columnFilters, setColumnFilters] = useState<Record<string, ColumnFilters>>(
      {},
    );
  const [drawerOpen, setDrawerOpen] = useState(false),
    [sidebarCollapsed, setSidebarCollapsed] = useState(false),
    [editor, setEditor] = useState<IssueInput | null>(null);
  const [projectEditor, setProjectEditor] = useState<
      ProjectInput | null | undefined
    >(undefined),
    [workspaceEditor, setWorkspaceEditor] = useState(false);
  const [projectDrag, setProjectDrag] = useState<string | null>(null);
  const [mobile, setMobile] = useState(false),
    [filtersOpen, setFiltersOpen] = useState(false);
  const navigation = useRef<HTMLElement>(null);
  const navigationToggle = useRef<HTMLButtonElement>(null);
  const search = useRef<HTMLInputElement>(null),
    locked = useRef(false);
  const projectRevision = useRef<string | null>(null);
  const reads = useRef(0);
  const refreshInFlight = useRef(false);
  const visited = useRef(new Map<string, WorkspaceSnapshot>());
  const accept = useCallback(
    (account: string, w: WorkspaceSnapshot, ownChange = false) => {
      if (!ownChange && visited.current.get(w.id)?.revision !== w.revision)
        acceptedRevisions.current.clear();
      visited.current.set(w.id, w);
      rememberWorkspace(account, w);
      setWorkspace(w);
      setReadOnly(false);
    },
    [],
  );
  const isEditing = !!editor || projectEditor !== undefined || workspaceEditor;
  // A project deleted here or on another device leaves its page: show a
  // remaining project, or the projects empty state.
  useEffect(() => {
    if (!workspace || ["today", "all", "projects", "settings"].includes(page))
      return;
    if (!workspace.projects.some((p) => p.id === page))
      setPage(workspace.projects[0]?.id ?? "projects");
  }, [workspace, page]);
  useKeyboardInset();
  useEffect(() => {
    const query = matchMedia("(max-width: 900px)");
    const changed = () => {
      setMobile(query.matches);
      setDrawerOpen(false);
    };
    changed();
    query.addEventListener("change", changed);
    return () => query.removeEventListener("change", changed);
  }, []);
  useEffect(() => {
    if (!drawerOpen || !mobile) return;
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
      navigationToggle.current?.focus();
    };
  }, [drawerOpen, mobile]);
  const clearAccount = useCallback(() => {
    ++reads.current;
    visited.current.clear();
    outbox.current = null;
    acceptedRevisions.current.clear();
    setPending(0);
    setSyncError("");
    forgetWorkspace();
    locked.current = false;
    setBusy(false);
    setSaved("");
    setLoading(false);
    setOpeningId(null);
    setUsername(null);
    setWorkspace(null);
    setWorkspaces([]);
    setReadOnly(false);
    setEditor(null);
    setProjectEditor(undefined);
    setWorkspaceEditor(false);
    setDrawerOpen(false);
    setPage("all");
    setQuery("");
    setLabel("");
    setPriority("");
    setAssignee("");
    setAdvanced(emptyFilter());
    setAdvancedAnchor(null);
  }, []);
  useEffect(() => {
    try {
      const selectedTheme = localStorage.getItem("tackle:appearance");
      if (selectedTheme === "light") setTheme("light");
      setSidebarCollapsed(localStorage.getItem(sidebarPreference) === "true");
    } catch {
      /* Use the default layout and appearance when storage is unavailable. */
    }
  }, []);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  const load = useCallback(
    async (
      id: string,
      {
        current,
        verifyPictures,
        generation = reads.current,
      }: {
        current?: string | null;
        verifyPictures?: boolean;
        generation?: number;
      } = {},
    ) => {
      try {
        const w = await api<WorkspaceSnapshot | undefined>(
          `/workspaces/${id}${verifyPictures ? "?verifyPictures=1" : ""}`,
          current
            ? { headers: { "x-tackle-workspace-version": current } }
            : undefined,
        );
        if (!w || generation !== reads.current || !username) return;
        accept(username, w);
        setError("");
        return w;
      } catch (e) {
        if (generation !== reads.current) return;
        if (e instanceof RequestError && [403, 422].includes(e.status)) {
          visited.current.delete(id);
          forgetWorkspace();
        }
        if (e instanceof RequestError && e.status === 401) clearAccount();
        if (e instanceof RequestError && e.status === 403) {
          setWorkspace(null);
          setEditor(null);
          setProjectEditor(undefined);
          try {
            for (const key of Object.keys(localStorage))
              if (key.startsWith(`tackle:draft:${username}:${id}:`))
                localStorage.removeItem(key);
          } catch {
            /* Draft storage may be unavailable. */
          }
        }
        if (e instanceof RequestError && e.status === 422) setReadOnly(true);
        throw e;
      }
    },
    [clearAccount, username, accept],
  );
  useEffect(() => {
    let active = true;
    const generation = ++reads.current;
    setLoading(true);
    void (async () => {
      try {
        const { username, workspaces: list } = await api<{
          username: string;
          workspaces: WorkspaceSummary[];
        }>("/workspaces?session=1");
        if (!active) return;
        setUsername(username);
        try {
          purgeUnavailableOutboxes(
            username,
            list.map((w) => w.id),
          );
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
          const queued = readOutbox(username, selected.id);
          if (queued) {
            outbox.current = queued;
            visited.current.set(selected.id, queued.base);
            setWorkspace(pendingWorkspace(queued));
            setPending(queued.changes.length);
            return;
          }
          const cached = cachedWorkspace(username, selected.id);
          if (cached) {
            visited.current.set(selected.id, cached);
            setWorkspace(cached);
            setLoading(false);
          } else forgetWorkspace();
          const w = await api<WorkspaceSnapshot | undefined>(
            `/workspaces/${selected.id}`,
            cached?.loadVersion
              ? {
                  headers: { "x-tackle-workspace-version": cached.loadVersion },
                }
              : undefined,
          );
          if (active && generation === reads.current && w) accept(username, w);
        } else {
          forgetWorkspace();
          setWorkspace(null);
          setPage("settings");
        }
      } catch (e) {
        if (active && generation === reads.current) {
          if (e instanceof RequestError && e.status === 403) {
            setWorkspace(null);
            setEditor(null);
            setProjectEditor(undefined);
            visited.current.clear();
            forgetWorkspace();
          }
          if (e instanceof RequestError && e.status === 401) clearAccount();
          else {
            setError((e as Error).message);
            if (e instanceof RequestError && e.status === 422)
              setReadOnly(true);
          }
        }
      } finally {
        if (active) setLoading(false);
      }
    })();
    return () => {
      active = false;
    };
  }, [sessionCheck, clearAccount, accept]);
  const refresh = useCallback(
    async (automatic = false) => {
      if (
        openingId ||
        refreshInFlight.current ||
        locked.current ||
        outbox.current ||
        isEditing ||
        loading ||
        !username
      )
        return;
      const verifyPictures = !automatic || readOnly;
      refreshInFlight.current = true;
      const generation = ++reads.current;
      try {
        const list = await api<WorkspaceSummary[]>("/workspaces");
        if (generation !== reads.current) return;
        setWorkspaces(list);
        const available = new Set(list.map((w) => w.id));
        for (const id of visited.current.keys())
          if (!available.has(id)) visited.current.delete(id);
        try {
          purgeUnavailableOutboxes(
            username,
            list.map((w) => w.id),
          );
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
          await load(workspace.id, {
            current: automatic ? workspace.loadVersion : null,
            verifyPictures,
          });
        else {
          forgetWorkspace();
          setWorkspace(null);
          setEditor(null);
          setProjectEditor(undefined);
          if (list[0]) await load(list[0].id, { verifyPictures });
        }
      } catch (e) {
        if (generation !== reads.current) return;
        if (e instanceof RequestError && e.status === 401) clearAccount();
        else setError((e as Error).message);
      } finally {
        refreshInFlight.current = false;
      }
    },
    [
      isEditing,
      loading,
      username,
      workspace,
      load,
      readOnly,
      clearAccount,
      openingId,
    ],
  );
  useEffect(() => {
    const focus = () => {
      if (navigator.onLine && document.visibilityState === "visible")
        void refresh(true);
    };
    const timer = window.setInterval(focus, 60_000);
    window.addEventListener("focus", focus);
    window.addEventListener("online", focus);
    document.addEventListener("visibilitychange", focus);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", focus);
      window.removeEventListener("online", focus);
      document.removeEventListener("visibilitychange", focus);
    };
  }, [refresh]);
  const navigate = (next: string) => {
    setPage(next);
    setDrawerOpen(false);
    setQuery("");
    setLabel("");
    setPriority("");
    setAssignee("");
  };
  const editProject = (project: Project) => {
    if (locked.current) return;
    projectRevision.current = workspace?.revision ?? null;
    setProjectEditor({
      id: project.id,
      name: project.name,
      key: project.key,
      description: project.description,
      color: project.color,
    });
  };
  // Drop every local copy of a permanently deleted workspace, then open a
  // remaining one or the empty state. Runs in the deleting tab and every other.
  const forgetDeletedWorkspace = (id: string) => {
    if (!username) return;
    purgeDeletedWorkspace(username, id);
    visited.current.delete(id);
    if (outbox.current?.base.id === id) {
      outbox.current = null;
      setPending(0);
      setSyncError("");
    }
    const remaining = workspaces.filter((w) => w.id !== id);
    setWorkspaces(remaining);
    if (workspace?.id !== id) return;
    ++reads.current;
    setWorkspace(null);
    setEditor(null);
    setProjectEditor(undefined);
    setReadOnly(false);
    if (remaining[0]) {
      void load(remaining[0].id).catch(() => {});
      try {
        localStorage.setItem(`tackle:workspace:${username}`, remaining[0].id);
      } catch {
        /* The first workspace opens by default. */
      }
    } else setPage("settings");
  };
  const deletedElsewhere = useEffectEvent((account: string, id: string) => {
    if (account === username) forgetDeletedWorkspace(id);
  });
  useEffect(() => onWorkspaceDeleted(deletedElsewhere), []);
  // Owner-only and permanent: the server revokes access and drops the database.
  // Queued changes for it are discarded; no backup is created.
  const deleteWorkspace = async (confirmation: string) => {
    if (!workspace || !username || locked.current)
      throw new Error("Wait for the current operation to finish.");
    const id = workspace.id;
    locked.current = true;
    setBusy(true);
    try {
      await api(`/workspaces/${id}`, {
        method: "DELETE",
        body: JSON.stringify({ confirmation }),
      });
    } catch (e) {
      if (e instanceof RequestError && e.status === 401) clearAccount();
      throw e;
    } finally {
      locked.current = false;
      setBusy(false);
    }
    forgetDeletedWorkspace(id);
    announceWorkspaceDeletion(username, id);
  };
  // Project deletion needs a complete confirmed backup first, so it never
  // queues: it waits for synced changes, downloads the backup, then commits.
  const deleteProject = async (id: string, confirmation: string) => {
    if (!workspace) return;
    if (outbox.current)
      throw new Error(
        "Wait until all changes are saved so the backup includes them.",
      );
    await downloadBackup(workspace.id);
    await commitConfirmed({ type: "deleteProject", id, confirmation });
  };
  // The server copies confirmed records, so queued edits must sync first.
  const copyProject = async (
    projectId: string,
    target: string,
    key: string,
    requestId: string,
  ) => {
    if (!workspace) return;
    if (outbox.current)
      throw new Error(
        "Wait until all changes are saved so the copy includes them.",
      );
    if (locked.current)
      throw new Error("Wait for the current operation to finish.");
    locked.current = true;
    setBusy(true);
    let copied: { workspace: string; project: string };
    try {
      copied = await api(
        `/workspaces/${workspace.id}/copy`,
        post({ project: projectId, target, key, requestId }),
      );
    } catch (e) {
      if (e instanceof RequestError && e.status === 401) clearAccount();
      throw e;
    } finally {
      locked.current = false;
      setBusy(false);
    }
    setProjectEditor(undefined);
    visited.current.delete(copied.workspace);
    await selectWorkspace(copied.workspace);
    setPage(copied.project);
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
      // Filter panels are modal too; their keys belong to the panel.
      if (!username || isEditing || document.querySelector("dialog[open]"))
        return;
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
      if (e.key === "Escape") setDrawerOpen(false);
    };
    window.addEventListener("keydown", handle);
    return () => window.removeEventListener("keydown", handle);
  }, [username, isEditing, addIssue]);
  const commitConfirmed = async (
    operation: Mutation,
    requestId = crypto.randomUUID(),
  ) => {
    if (readOnly)
      throw new Error(
        "This workspace is read-only until its saved data is repaired and reloaded. Your draft is preserved.",
      );
    if (!workspace || locked.current || outbox.current)
      throw new Error("Wait for the current operation to finish.");
    const id = workspace.id;
    ++reads.current;
    locked.current = true;
    setBusy(true);
    setError("");
    try {
      const w = await api<WorkspaceSnapshot>(
        `/workspaces/${id}`,
        post({
          revision: workspace.revision,
          operation,
          requestId,
        }),
      );
      if (username) accept(username, w);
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
        visited.current.delete(id);
        forgetWorkspace();
        setWorkspace(null);
        setEditor(null);
        setProjectEditor(undefined);
      }
      if (e instanceof RequestError && e.status === 422) {
        setReadOnly(true);
        visited.current.delete(id);
        forgetWorkspace();
      }
      setError((e as Error).message);
      throw e;
    } finally {
      locked.current = false;
      setBusy(false);
    }
  };
  // Picture bytes cannot wait in the offline outbox, so picture changes save
  // directly: stage each new picture, then commit the issue with them.
  const savePictures = async (
    issue: IssueInput,
    revision: string | null,
    requestId: string,
    pictures: PictureChanges,
  ) => {
    if (!workspace) return;
    if (outbox.current)
      throw new Error(
        "Wait until queued changes sync before saving picture changes. Your draft and its pictures stay in this editor.",
      );
    if (!navigator.onLine)
      throw new Error(
        "Saving pictures needs a connection. Your draft and its pictures stay in this editor; reconnect and save again.",
      );
    if (!isCurrentRevision(revision))
      throw new Error(
        "Review the latest workspace changes before saving this draft.",
      );
    try {
      for (const picture of pictures.add)
        await uploadPicture(workspace.id, picture);
    } catch (e) {
      if (e instanceof RequestError && e.status === 401) clearAccount();
      throw e;
    }
    await commitConfirmed(
      {
        type: "saveIssue",
        issue,
        pictures: {
          keep: pictures.keep,
          add: pictures.add.map(({ upload, id }) => ({ upload, id })),
        },
      },
      requestId,
    );
  };
  const isCurrentRevision = (revision: string | null) =>
    revision === workspace?.revision || acceptedRevisions.current.has(revision);
  const commit = async (
    operation: Mutation,
    revision = workspace?.revision ?? null,
    requestId = crypto.randomUUID(),
  ) => {
    if (readOnly)
      throw new Error(
        "This workspace is read-only until its saved data is repaired and reloaded. Your draft is preserved.",
      );
    if (!workspace || !username || locked.current)
      throw new Error("Wait for the current operation to finish.");
    if (!isCurrentRevision(revision))
      throw new Error(
        "Review the latest workspace changes before saving this draft.",
      );
    const validated = mutation.safeParse(operation);
    if (!validated.success) throw new Error(validated.error.issues[0].message);
    const existing = outbox.current;
    const base = existing?.base ?? visited.current.get(workspace.id);
    if (!base) throw new Error("Reload this workspace before saving changes.");
    const next: Outbox = {
      base,
      changes: [
        ...(existing?.changes ?? []),
        {
          operation: validated.data,
          requestId,
          time: Math.floor(Date.now() / 1000),
        },
      ],
    };
    if (
      operation.type === "saveProject" &&
      workspace.projects.some(
        (project) =>
          project.id !== operation.project.id &&
          project.key === operation.project.key,
      )
    )
      throw new Error("This project key is already in use.");
    const preview = pendingWorkspace(next);
    try {
      if (!existing && readOutbox(username, base.id))
        throw new Error("Pending browser changes must be restored first.");
      saveOutbox(username, next);
    } catch {
      throw new Error(
        "The browser could not keep this change for background sync. Free browser storage and try saving again.",
      );
    }
    ++reads.current;
    outbox.current = next;
    setWorkspace(preview);
    setPending(next.changes.length);
    setSaved("");
  };

  const editorIsOpen = useEffectEvent(() => isEditing);
  const recoverFailedIssue = useEffectEvent(
    async (queued: Outbox, { status, message }: RequestError) => {
      const { operation, requestId } = queued.changes[0];
      if (
        !username ||
        queued.changes.length !== 1 ||
        isEditing ||
        operation.type !== "saveIssue"
      )
        return false;
      const fresh =
        status === 409
          ? await api<WorkspaceSnapshot>(`/workspaces/${queued.base.id}`)
          : queued.base;
      if (outbox.current !== queued || editorIsOpen()) return false;
      const issue = operation.issue;
      const key = `tackle:draft:${username}:${queued.base.id}:${issue.id ?? "new"}`;
      if (localStorage.getItem(key) !== null) return false;
      localStorage.setItem(
        key,
        JSON.stringify({
          issue,
          requestId,
          revision: queued.base.revision,
          error: status === 422 ? message : undefined,
        }),
      );
      clearOutbox(username, queued.base.id);
      outbox.current = null;
      setPending(0);
      accept(username, fresh);
      if (status === 422) {
        setReadOnly(true);
        forgetWorkspace();
      }
      setEditor(issue);
      return true;
    },
  );

  const drain = useEffectEvent(async () => {
    const started = outbox.current;
    if (!username || !started || sending.current || syncError) return;
    const {
      base,
      changes: [head],
    } = started;
    sending.current = true;
    try {
      const saved = await api<MutationResult>(`/workspaces/${base.id}`, {
        ...post({
          account: username,
          revision: base.revision,
          operation: head.operation,
          requestId: head.requestId,
        }),
        signal: AbortSignal.timeout(30_000),
      });
      const latest = outbox.current;
      if (!latest || latest.changes[0] !== head) return;
      const [, ...remaining] = latest.changes;
      const revision =
        saved.committedRevision === undefined
          ? saved.revision
          : saved.committedRevision;
      const { committedRevision: _, ...snapshot } = saved;
      if (remaining.length) {
        // A replay can return a newer snapshot. Keep the original revision guard
        // for dependent writes when another client advanced the workspace.
        const nextBase =
          revision === saved.revision
            ? snapshot
            : {
                ...pendingWorkspace({ base, changes: [head] }),
                revision,
              };
        const next: Outbox = {
          base: nextBase,
          changes: remaining as Outbox["changes"],
        };
        saveOutbox(username, next);
        outbox.current = next;
        visited.current.set(base.id, nextBase);
        setWorkspace(pendingWorkspace(next));
      } else {
        clearOutbox(username, base.id);
        outbox.current = null;
        accept(username, snapshot, revision === saved.revision);
        setSaved("All changes saved");
      }
      if (revision === saved.revision)
        acceptedRevisions.current.add(base.revision);
      setPending(remaining.length);
      if (remaining.length) advanceSync((step) => step + 1);
      setWorkspaces((list) =>
        list.map((item) =>
          item.id === snapshot.id
            ? { id: snapshot.id, name: snapshot.name }
            : item,
        ),
      );
    } catch (failure) {
      const latest = outbox.current;
      if (!latest || latest.changes[0] !== head) return;
      if (failure instanceof RequestError) {
        if (failure.status === 401) {
          clearAccount();
          return;
        }
        if (failure.status === 403) {
          try {
            clearOutbox(username, base.id);
          } catch {
            /* Hide revoked data even when browser storage is unavailable. */
          }
          outbox.current = null;
          setPending(0);
          setWorkspace(null);
          setEditor(null);
          setProjectEditor(undefined);
          visited.current.delete(base.id);
          forgetWorkspace();
          setError(failure.message);
          return;
        }
        if (failure.status === 409 || failure.status === 422) {
          if (failure.status === 422) {
            setReadOnly(true);
            forgetWorkspace();
          }
          try {
            if (await recoverFailedIssue(latest, failure)) {
              if (failure.status === 422) setError(failure.message);
              return;
            }
          } catch {
            /* Keep the complete queue when draft recovery fails. */
          }
        }
      }
      setSyncError((failure as Error).message);
    } finally {
      sending.current = false;
    }
  });
  useEffect(() => {
    if (pending && !syncError) void drain();
  }, [pending, syncError, syncStep, username]);
  useEffect(() => {
    if (!pending) return;
    const retry = () => setSyncError("");
    const prevent = (event: BeforeUnloadEvent) => event.preventDefault();
    window.addEventListener("online", retry);
    window.addEventListener("beforeunload", prevent);
    return () => {
      window.removeEventListener("online", retry);
      window.removeEventListener("beforeunload", prevent);
    };
  }, [pending]);
  const discardPending = () => {
    if (
      !username ||
      !outbox.current ||
      sending.current ||
      !window.confirm("Discard all pending changes for this workspace?")
    )
      return;
    const { base } = outbox.current;
    try {
      clearOutbox(username, base.id);
      outbox.current = null;
      setPending(0);
      setSyncError("");
      accept(username, base);
      if (readOnly) setReadOnly(true);
      void refresh();
    } catch {
      setError("Could not clear the pending changes from browser storage.");
    }
  };
  const selectWorkspace = async (id: string) => {
    if (locked.current || outbox.current || workspace?.id === id) return;
    const generation = ++reads.current;
    acceptedRevisions.current.clear();
    const cached = visited.current.get(id);
    setOpeningId(id);
    setWorkspace(cached ?? null);
    setReadOnly(false);
    navigate("all");
    try {
      if (username) {
        const queued = readOutbox(username, id);
        if (queued) {
          outbox.current = queued;
          visited.current.set(id, queued.base);
          setWorkspace(pendingWorkspace(queued));
          setPending(queued.changes.length);
          localStorage.setItem(`tackle:workspace:${username}`, id);
          return;
        }
      }
      const fresh = await load(id, {
        current: cached?.loadVersion,
        generation,
      });
      if (generation !== reads.current) return;
      if (!fresh && cached && username) rememberWorkspace(username, cached);
      localStorage.setItem(`tackle:workspace:${username}`, id);
    } catch (e) {
      if (generation === reads.current) setError((e as Error).message);
    } finally {
      setOpeningId((current) => (current === id ? null : current));
    }
  };
  const currentProject = workspace?.projects.find((p) => p.id === page);
  const allIssues = workspace?.issues ?? [],
    projects = workspace?.projects ?? [];
  const now = new Date(),
    filterScope = `${workspace?.id}:${page}`,
    pageColumnFilters = columnFilters[filterScope] ?? emptyColumnFilters(),
    columnRules = Object.values(pageColumnFilters).reduce(
      (n, f) => n + activeCount(f),
      0,
    );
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
        (assignee === "__none" ? !i.assignee : i.assignee === assignee)) &&
      matchesFilter(advanced, i, now),
  );
  const visibleCount = shown.filter((i) =>
    matchesFilter(pageColumnFilters[i.status], i, now),
  ).length;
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
      <AuthForm
        appError={error}
        onSignedIn={() => {
          setError("");
          setLoading(true);
          setSessionCheck((check) => check + 1);
        }}
      />
    );
  const navigationLabel = mobile
    ? "Open navigation"
    : sidebarCollapsed
      ? "Expand sidebar"
      : "Collapse sidebar";
  return (
    <div className="app-shell">
      {mobile && drawerOpen && (
        <button
          className="sidebar-scrim"
          tabIndex={-1}
          aria-label="Close navigation"
          onClick={() => setDrawerOpen(false)}
        />
      )}
      <aside
        ref={navigation}
        inert={mobile && !drawerOpen}
        aria-hidden={mobile && !drawerOpen ? true : undefined}
        className={`sidebar${drawerOpen ? " sidebar-open" : ""}${sidebarCollapsed ? " sidebar-collapsed" : ""}`}
        id="workspace-navigation"
        aria-label="Workspace navigation"
      >
        <div className="brand">
          <img src="/Tackle-mark.svg" alt="" width="20" height="20" />
          <strong>Tackle</strong>
          <button
            className="icon-button mobile-only"
            aria-label="Close navigation"
            onClick={() => setDrawerOpen(false)}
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
                value={workspace?.id ?? openingId ?? ""}
                disabled={busy || !!pending}
                onChange={(e) => void selectWorkspace(e.target.value)}
              >
                {!workspace && <option value="">Select workspace</option>}
                {workspaces.map((w) => (
                  <option key={w.id} value={w.id}>
                    {w.name}
                  </option>
                ))}
              </select>
              <small>
                {projects.length}{" "}
                {projects.length === 1 ? "project" : "projects"}
              </small>
            </label>
            <button
              className="icon-button"
              aria-label="Create workspace"
              title="Create workspace"
              onClick={() => setWorkspaceEditor(true)}
              disabled={busy || !!pending}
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
          <nav aria-label="Workspace views" className="workspace-nav">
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
                aria-current={page === item.id ? "page" : undefined}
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
          <nav aria-label="Project views">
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
                aria-current={page === p.id ? "page" : undefined}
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
            aria-current={page === "settings" ? "page" : undefined}
            onClick={() => navigate("settings")}
          >
            <Icon name="settings" />
          </button>
        </footer>
      </aside>
      <main className="main-pane" inert={mobile && drawerOpen}>
        <header className="app-header">
          <button
            ref={navigationToggle}
            type="button"
            className="icon-button"
            aria-label={navigationLabel}
            title={navigationLabel}
            aria-controls="workspace-navigation"
            aria-expanded={mobile ? drawerOpen : !sidebarCollapsed}
            onClick={() => {
              if (mobile) {
                setDrawerOpen(true);
                return;
              }
              const collapsed = !sidebarCollapsed;
              setSidebarCollapsed(collapsed);
              try {
                localStorage.setItem(sidebarPreference, String(collapsed));
              } catch {
                /* The current layout remains usable without storage. */
              }
            }}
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
              <IdTag
                text={currentProject.key}
                color={colors[currentProject.color]}
              />
            )}
          </div>
          <div className="header-actions">
            <span
              className={`save-state${pending ? " sync-pending" : ""}`}
              role="status"
            >
              <span
                className={`connection-dot ${busy || pending ? "pending" : ""}`}
              />
              {syncError
                ? "Sync paused"
                : pending
                  ? "Syncing…"
                  : busy
                    ? "Saving…"
                    : saved || "Workspace connected"}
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
              disabled={busy || isEditing || !!pending}
              onClick={() => void refresh()}
            >
              <Icon name="reload" className={busy ? "spin" : ""} />
            </button>
          </div>
        </header>
        {page === "settings" ? (
          <Settings
            key={workspace?.id ?? "none"}
            username={username}
            workspace={workspace}
            busy={busy}
            syncPending={!!pending}
            readOnly={readOnly}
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
              commitConfirmed({ type: "addMember", username: name })
            }
            onRemoveMember={(name) =>
              commitConfirmed({ type: "removeMember", username: name })
            }
            onEditProject={editProject}
            onCreateWorkspace={() => setWorkspaceEditor(true)}
            onRename={(name) => commit({ type: "renameWorkspace", name })}
            onDeleteWorkspace={deleteWorkspace}
          />
        ) : !workspace && openingId ? (
          <div className="empty-state" role="status">
            Opening your workspace…
          </div>
        ) : !workspace ? (
          <div className="empty-state">
            <Icon name="projects" size={32} />
            <h1>Create a workspace</h1>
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
          <Projects
            projects={projects}
            issues={allIssues}
            busy={busy || readOnly}
            onOpen={navigate}
            onEdit={editProject}
            onCreate={() => setProjectEditor(null)}
          />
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
                <span className="issue-count">
                  {visibleCount} {visibleCount === 1 ? "issue" : "issues"}
                </span>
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
                <button
                  type="button"
                  className={`advanced-filter${activeCount(advanced) ? " active" : ""}`}
                  aria-label="Advanced filters"
                  title="Advanced filters"
                  aria-haspopup="dialog"
                  aria-expanded={!!advancedAnchor}
                  onClick={(event) => setAdvancedAnchor(event.currentTarget)}
                >
                  <Icon name="filter" size={12} />
                  {activeCount(advanced) > 0 && (
                    <span className="mono">{activeCount(advanced)}</span>
                  )}
                </button>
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
            {advancedAnchor && (
              <FilterDialog
                anchor={advancedAnchor}
                filter={advanced}
                workspace={workspace}
                username={username}
                onApply={(next) => {
                  setAdvanced(next);
                  setAdvancedAnchor(null);
                }}
                onClose={() => setAdvancedAnchor(null)}
              />
            )}
            {(label ||
              priority ||
              query ||
              assignee ||
              activeCount(advanced) > 0 ||
              columnRules > 0) && (
              <div className="filter-summary">
                <Icon name="filter" size={12} />
                <span>{visibleCount} matching issues</span>
                <button
                  className="text-button"
                  onClick={() => {
                    setLabel("");
                    setPriority("");
                    setQuery("");
                    setAssignee("");
                    setAdvanced(emptyFilter());
                    setColumnFilters((all) => {
                      const { [filterScope]: _, ...rest } = all;
                      return rest;
                    });
                  }}
                >
                  Clear filters
                </button>
              </div>
            )}
            <IssueViews
              issues={shown}
              saving={busy}
              workspace={workspace}
              username={username}
              view={view}
              busy={busy || readOnly}
              onOpen={(i) => {
                if (!locked.current) setEditor(toInput(i));
              }}
              onAdd={addIssue}
              onMove={move}
              columnFilters={pageColumnFilters}
              onColumnFilter={(status, filter) =>
                setColumnFilters((all) => ({
                  ...all,
                  [filterScope]: {
                    ...(all[filterScope] ?? emptyColumnFilters()),
                    [status]: filter,
                  },
                }))
              }
              now={now}
            />
          </>
        )}
        <ToastViewport>
          <Pwa editing={isEditing || busy || !!pending} />
          {syncError && (
            <Notice
              tone="error"
              title="Sync paused"
              message={`${syncError} Your pending changes are kept in this tab.`}
            >
              <button type="button" onClick={() => setSyncError("")}>
                Retry sync
              </button>
              <button
                type="button"
                onClick={async () => {
                  try {
                    await navigator.clipboard.writeText(
                      JSON.stringify(outbox.current?.changes, null, 2),
                    );
                  } catch {
                    setError("Could not copy the pending changes.");
                  }
                }}
              >
                Copy pending changes
              </button>
              <button type="button" onClick={discardPending}>
                Discard pending changes
              </button>
            </Notice>
          )}
          {error && (
            <Notice
              tone="error"
              title={
                readOnly
                  ? "Saved data needs attention"
                  : "Something needs attention"
              }
              message={`${error}${readOnly ? " Read-only until the saved data is repaired." : ""}`}
              onDismiss={readOnly ? undefined : () => setError("")}
            />
          )}
        </ToastViewport>
      </main>
      {editor && workspace && (
        <IssueEditor
          key={`${workspace.id}:${editor.id ?? "new"}`}
          workspace={workspace}
          username={username}
          initial={editor}
          readOnly={readOnly}
          isCurrentRevision={isCurrentRevision}
          onClose={() => setEditor(null)}
          onSave={(issue, revision, requestId, pictures) =>
            pictures
              ? savePictures(issue, revision, requestId, pictures)
              : commit({ type: "saveIssue", issue }, revision, requestId)
          }
          onDelete={(id, revision) =>
            commit({ type: "deleteIssue", id }, revision)
          }
        />
      )}
      {projectEditor !== undefined && workspace && (
        <ProjectEditor
          initial={projectEditor ?? undefined}
          issueCount={
            workspace.issues.filter((i) => i.projectId === projectEditor?.id)
              .length
          }
          onClose={() => setProjectEditor(undefined)}
          onDelete={
            projectEditor?.id && !readOnly
              ? (confirmation) => deleteProject(projectEditor.id!, confirmation)
              : undefined
          }
          copyTargets={workspaces.filter((w) => w.id !== workspace.id)}
          onCopy={
            projectEditor?.id && !readOnly
              ? (target, key, requestId) =>
                  copyProject(projectEditor.id!, target, key, requestId)
              : undefined
          }
          onSave={(project) =>
            commit(
              { type: "saveProject", project },
              project.id ? projectRevision.current : workspace.revision,
            )
          }
        />
      )}
      {workspaceEditor && (
        <WorkspaceEditor
          onClose={() => setWorkspaceEditor(false)}
          onSave={async (name, requestId) => {
            ++reads.current;
            const w = await api<WorkspaceSnapshot>(
              "/workspaces",
              post({ name, requestId }),
            );
            setWorkspaces((list) => [...list, { id: w.id, name: w.name }]);
            accept(username, w);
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
