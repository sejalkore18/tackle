"use client";
import { useEffect, useRef, useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { z } from "zod";
import {
  issueInput,
  memberAssignee,
  assigneeLabel,
  priorities,
  statuses,
  statusLabels,
  type Issue,
  type IssueInput,
  type Workspace,
} from "../lib/model";
import { readLocal } from "../lib/client";
import { Dialog } from "./dialog";
import { Notice } from "./notice";
import { Icon, StatusIcon } from "./icons";

export function toInput(issue: Issue): IssueInput {
  const {
    id,
    projectId,
    title,
    description,
    status,
    priority,
    assignee,
    label,
    estimate,
    cycle,
    starred,
    subtasks,
  } = issue;
  return {
    id,
    projectId,
    title,
    description,
    status,
    priority,
    assignee,
    label,
    estimate,
    cycle,
    starred,
    subtasks,
  };
}
interface SavedDraft {
  issue: IssueInput;
  revision: string | null;
  requestId: string;
}
const recoverySchema = issueInput.extend({
  title: z.string().max(4000),
  subtasks: z
    .array(z.object({ text: z.string().max(4000), done: z.boolean() }).strict())
    .max(1000),
});
export function IssueEditor({
  workspace,
  username,
  initial,
  readOnly = false,
  onClose,
  onSave,
  onDelete,
}: {
  workspace: Workspace;
  username: string;
  initial: IssueInput;
  readOnly?: boolean;
  onClose: () => void;
  onSave: (
    issue: IssueInput,
    revision: string | null,
    requestId: string,
  ) => Promise<void>;
  onDelete: (id: string, revision: string | null) => Promise<void>;
}) {
  const key = `tackle:draft:${username}:${workspace.id}:${initial.id ?? "new"}`;
  const [draft, setDraft] = useState(initial),
    [revision, setRevision] = useState(workspace.revision),
    [requestId, setRequestId] = useState("");
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [storageError, setStorageError] = useState(""),
    [ready, setReady] = useState(false),
    [recovered, setRecovered] = useState(false),
    [preview, setPreview] = useState(false),
    [deleting, setDeleting] = useState(false),
    [confirm, setConfirm] = useState("");
  const [copyFeedback, setCopyFeedback] = useState("");
  const description = useRef<HTMLTextAreaElement>(null);
  const properties = useRef<HTMLHeadingElement>(null);
  const deletePrompt = useRef<HTMLParagraphElement>(null);
  const deleteTrigger = useRef<HTMLButtonElement>(null);
  const finished = useRef(false);
  const preserveRecovery = useRef(false);
  useEffect(() => {
    setRequestId(crypto.randomUUID());
    try {
      const saved = readLocal<SavedDraft>(key);
      if (saved) {
        if (
          !recoverySchema.safeParse(saved.issue).success ||
          !(saved.revision === null || typeof saved.revision === "string") ||
          !z.uuid().safeParse(saved.requestId).success ||
          saved.issue.id !== initial.id ||
          !workspace.projects.some((p) => p.id === saved.issue.projectId)
        )
          throw new Error(
            "The saved draft is malformed and has been preserved. Export or clear browser data before replacing it.",
          );
        setDraft(saved.issue);
        setRevision(saved.revision);
        setRequestId(saved.requestId);
        setRecovered(true);
      } else setRequestId(crypto.randomUUID());
    } catch (e) {
      preserveRecovery.current = true;
      setStorageError((e as Error).message);
    }
    setReady(true);
  }, [key, initial.id, initial.projectId]);
  useEffect(() => {
    if (!ready || !requestId || finished.current || storageError) return;
    try {
      localStorage.setItem(
        key,
        JSON.stringify({ issue: draft, revision, requestId }),
      );
    } catch {
      setStorageError(
        "This browser could not keep a recovery copy. Keep this editor open until you save, or copy the draft before leaving.",
      );
    }
  }, [draft, revision, requestId, ready, key, storageError]);
  useEffect(() => {
    const prevent = (e: BeforeUnloadEvent) => {
      e.preventDefault();
    };
    window.addEventListener("beforeunload", prevent);
    return () => window.removeEventListener("beforeunload", prevent);
  }, []);
  useEffect(() => {
    if (deleting) deletePrompt.current?.focus();
  }, [deleting]);
  const cancelDeletion = () => {
    setDeleting(false);
    setConfirm("");
    deleteTrigger.current?.focus();
  };
  const set = <K extends keyof IssueInput>(field: K, value: IssueInput[K]) =>
    setDraft((old) => ({ ...old, [field]: value }));
  const discard = () => {
    if (!busy) {
      try {
        if (!preserveRecovery.current) localStorage.removeItem(key);
      } catch {
        /* Reported by the next recovery attempt. */
      }
      finished.current = true;
      onClose();
    }
  };
  const save = async () => {
    const parsed = issueInput.safeParse(draft);
    if (!parsed.success) {
      setError(parsed.error.issues[0].message);
      return;
    }
    setBusy(true);
    setError("");
    try {
      await onSave(parsed.data, revision, requestId || crypto.randomUUID());
      finished.current = true;
      try {
        if (!preserveRecovery.current) localStorage.removeItem(key);
      } catch {
        /* The confirmed server save remains successful. */
      }
      onClose();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const current = workspace.issues.find((i) => i.id === draft.id);
  const project = workspace.projects.find((p) => p.id === draft.projectId);
  const conflict = revision !== workspace.revision;
  const format = (prefix: string, suffix = prefix) => {
    const input = description.current;
    if (!input) return;
    const start = input.selectionStart,
      end = input.selectionEnd;
    input.focus();
    // Browser editing commands preserve the textarea's native undo stack.
    document.execCommand(
      "insertText",
      false,
      `${prefix}${draft.description.slice(start, end)}${suffix}`,
    );
    set("description", input.value);
  };
  const names = [
    ...new Set([
      "",
      "AI",
      ...workspace.members.map(memberAssignee),
      draft.assignee,
    ]),
  ];
  return (
    <Dialog
      title={current ? `${project?.key}-${current.number}` : "New issue"}
      onClose={discard}
      busy={busy}
      fullScreenOnMobile
    >
      <form
        className="editor-form"
        onSubmit={(e) => {
          e.preventDefault();
          void save();
        }}
        onKeyDown={(e) => {
          if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
            e.preventDefault();
            if (!busy && !conflict && !readOnly) void save();
          }
        }}
      >
        <div className="editor-scroll">
          {recovered && (
            <Notice
              tone="info"
              message="Recovered a draft saved on this device."
            />
          )}
          {storageError && (
            <Notice
              tone="error"
              title="Draft storage needs attention"
              message={storageError}
            />
          )}
          {readOnly && (
            <Notice
              tone="error"
              title="Workspace is read-only"
              message="Saved data could not be validated. Your draft is preserved. Repair and reload the workspace before saving."
            />
          )}
          {conflict && (
            <Notice
              tone="warning"
              title="This workspace changed on another device."
              message="Your draft is preserved. Review the latest saved issue before applying your draft."
            >
              {current && (
                <details className="conflict-details">
                  <summary>Latest saved version</summary>
                  <p>{current.title}</p>
                  <pre>{current.description}</pre>
                  <p>
                    {statusLabels[current.status]} · {current.priority} ·{" "}
                    {assigneeLabel(current.assignee)}
                  </p>
                </details>
              )}
              <button
                type="button"
                onClick={() => {
                  setRevision(workspace.revision);
                  setRequestId(crypto.randomUUID());
                  setError("");
                }}
              >
                I reviewed it · Use latest revision
              </button>
            </Notice>
          )}
          <div className="editor-columns">
            <section className="editor-main">
              <label className="sr-only" htmlFor="issue-title">
                Issue title
              </label>
              <div className="issue-title-field" data-title={draft.title}>
                <textarea
                  id="issue-title"
                  className="title-input"
                  rows={1}
                  placeholder="Issue title"
                  value={draft.title}
                  disabled={busy}
                  onChange={(e) => set("title", e.target.value)}
                  maxLength={4000}
                />
              </div>
              <button
                type="button"
                className="editor-properties-link"
                onClick={() => {
                  properties.current?.focus({ preventScroll: true });
                  properties.current?.scrollIntoView({ block: "start" });
                }}
              >
                <StatusIcon status={draft.status} />
                Properties
                <Icon name="chevron" />
              </button>
              <div className="description-header">
                <span>Description</span>
                <div className="segmented">
                  <button
                    type="button"
                    className={!preview ? "selected" : ""}
                    onClick={() => setPreview(false)}
                  >
                    Write
                  </button>
                  <button
                    type="button"
                    className={preview ? "selected" : ""}
                    onClick={() => setPreview(true)}
                  >
                    Preview
                  </button>
                </div>
              </div>
              {!preview ? (
                <>
                  <div className="format-toolbar">
                    <button
                      type="button"
                      aria-label="Bold"
                      onClick={() => format("**")}
                    >
                      <b>B</b>
                    </button>
                    <button
                      type="button"
                      aria-label="Italic"
                      onClick={() => format("*")}
                    >
                      <i>I</i>
                    </button>
                    <button
                      type="button"
                      aria-label="Code"
                      onClick={() => format("`")}
                    >
                      <code>&lt;/&gt;</code>
                    </button>
                    <button type="button" onClick={() => format("\n- ", "")}>
                      List
                    </button>
                    <button
                      type="button"
                      onClick={() => format("[", "](https://)")}
                    >
                      Link
                    </button>
                  </div>
                  <label className="sr-only" htmlFor="issue-description">
                    Description
                  </label>
                  <textarea
                    ref={description}
                    id="issue-description"
                    className="description-input"
                    placeholder="Add context, technical notes, or a little more detail…"
                    value={draft.description}
                    onChange={(e) => set("description", e.target.value)}
                    disabled={busy}
                    maxLength={1000000}
                  />
                  <p className="markdown-hint">Markdown supported</p>
                </>
              ) : (
                <div className="markdown">
                  <Markdown
                    remarkPlugins={[remarkGfm]}
                    components={{
                      img: ({ alt }) => (
                        <span className="muted">
                          [External image: {alt || "image"}]
                        </span>
                      ),
                      a: ({ children, href }) => (
                        <a
                          href={href}
                          target="_blank"
                          rel="noopener noreferrer"
                        >
                          {children}
                        </a>
                      ),
                    }}
                  >
                    {draft.description || "Nothing to preview yet."}
                  </Markdown>
                </div>
              )}
              {!!current?.pictures.length && (
                <section className="attachments">
                  <h3>Pictures</h3>
                  {current.pictures.map((p) => (
                    <a
                      key={p.id}
                      target="_blank"
                      rel="noopener noreferrer"
                      href={`/api/workspaces/${workspace.id}/pictures/${current.id}/${encodeURIComponent(p.id)}`}
                    >
                      <img
                        alt={`Attachment ${p.id}`}
                        src={`/api/workspaces/${workspace.id}/pictures/${current.id}/${encodeURIComponent(p.id)}`}
                        width={p.width}
                        height={p.height}
                      />
                    </a>
                  ))}
                  <p className="muted">
                    Open a picture to view or save its full resolution.
                  </p>
                </section>
              )}
              <div className="subtasks-header">
                <h3>Sub-issues</h3>
                <span className="mono muted">
                  {draft.subtasks.filter((t) => t.done).length}/
                  {draft.subtasks.length}
                </span>
              </div>
              <div className="subtasks">
                {draft.subtasks.map((task, index) => (
                  <div className="subtask" key={index}>
                    <input
                      aria-label={`Complete sub-issue ${index + 1}`}
                      type="checkbox"
                      checked={task.done}
                      disabled={busy}
                      onChange={(e) =>
                        set(
                          "subtasks",
                          draft.subtasks.map((t, j) =>
                            j === index ? { ...t, done: e.target.checked } : t,
                          ),
                        )
                      }
                    />
                    <input
                      aria-label={`Sub-issue ${index + 1}`}
                      value={task.text}
                      disabled={busy}
                      onChange={(e) =>
                        set(
                          "subtasks",
                          draft.subtasks.map((t, j) =>
                            j === index ? { ...t, text: e.target.value } : t,
                          ),
                        )
                      }
                    />
                    <button
                      type="button"
                      className="icon-button"
                      disabled={busy}
                      aria-label={`Remove sub-issue ${index + 1}`}
                      onClick={() =>
                        set(
                          "subtasks",
                          draft.subtasks.filter((_, j) => j !== index),
                        )
                      }
                    >
                      <Icon name="close" size={12} />
                    </button>
                  </div>
                ))}
              </div>
              <button
                type="button"
                className="text-button"
                disabled={busy}
                onClick={() =>
                  set("subtasks", [
                    ...draft.subtasks,
                    { text: "", done: false },
                  ])
                }
              >
                <Icon name="plus" size={12} /> Add sub-issue
              </button>
            </section>
            <aside className="editor-inspector">
              <h3 className="eyebrow" ref={properties} tabIndex={-1}>
                Properties
              </h3>
              <label>
                Project
                <select
                  value={draft.projectId}
                  disabled={busy || !!draft.id}
                  onChange={(e) => set("projectId", e.target.value)}
                >
                  {workspace.projects.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Status
                <span className="select-with-icon">
                  <StatusIcon status={draft.status} />
                  <select
                    aria-label="Status"
                    value={draft.status}
                    disabled={busy}
                    onChange={(e) =>
                      set("status", e.target.value as IssueInput["status"])
                    }
                  >
                    {statuses.map((s) => (
                      <option key={s} value={s}>
                        {statusLabels[s]}
                      </option>
                    ))}
                  </select>
                </span>
              </label>
              <label>
                Priority
                <select
                  value={draft.priority}
                  disabled={busy}
                  onChange={(e) =>
                    set("priority", e.target.value as IssueInput["priority"])
                  }
                >
                  {priorities.map((p) => (
                    <option key={p}>{p}</option>
                  ))}
                </select>
              </label>
              <label>
                Assignee
                <select
                  value={draft.assignee}
                  disabled={busy}
                  onChange={(e) => set("assignee", e.target.value)}
                >
                  {names.map((n) => (
                    <option key={n} value={n}>
                      {assigneeLabel(n)}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Label
                <input
                  list="issue-labels"
                  value={draft.label}
                  disabled={busy}
                  onChange={(e) => set("label", e.target.value)}
                />
                <datalist id="issue-labels">
                  {["Design", "Feature", "Improvement", "Bug", "Docs"].map(
                    (l) => (
                      <option key={l}>{l}</option>
                    ),
                  )}
                </datalist>
              </label>
              <label>
                Estimate
                <input
                  type="number"
                  min="0"
                  max="4294967295"
                  value={draft.estimate}
                  disabled={busy}
                  onChange={(e) => set("estimate", Number(e.target.value))}
                />
              </label>
              <label>
                Cycle
                <input
                  value={draft.cycle}
                  disabled={busy}
                  onChange={(e) => set("cycle", e.target.value)}
                />
              </label>
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={draft.starred}
                  disabled={busy}
                  onChange={(e) => set("starred", e.target.checked)}
                />
                <Icon name="star" /> Starred
              </label>
              <p className="issue-date mono muted">
                {current?.createdAt != null
                  ? new Date(current.createdAt * 1000).toLocaleDateString()
                  : "Creation date unknown"}
              </p>
            </aside>
          </div>
          {deleting && current && (
            <div className="delete-confirmation">
              <p ref={deletePrompt} tabIndex={-1}>
                Permanently delete this issue? Type{" "}
                <strong>
                  {project?.key}-{current.number}
                </strong>{" "}
                to confirm.
              </p>
              <input
                aria-label="Confirm issue reference"
                value={confirm}
                onChange={(e) => setConfirm(e.target.value)}
                disabled={busy}
                autoCapitalize="characters"
                autoComplete="off"
                spellCheck={false}
              />
              <button type="button" onClick={cancelDeletion} disabled={busy}>
                Cancel deletion
              </button>
              <button
                type="button"
                className="danger-button"
                disabled={
                  busy || confirm !== `${project?.key}-${current.number}`
                }
                onClick={async () => {
                  setBusy(true);
                  try {
                    await onDelete(current.id, revision);
                    finished.current = true;
                    try {
                      if (!preserveRecovery.current)
                        localStorage.removeItem(key);
                    } catch {
                      /* The confirmed deletion remains successful. */
                    }
                    onClose();
                  } catch (e) {
                    setError((e as Error).message);
                  } finally {
                    setBusy(false);
                  }
                }}
              >
                Delete issue
              </button>
            </div>
          )}
        </div>
        {error && <Notice tone="error" message={error} />}
        <footer className="dialog-footer">
          <div className="editor-utilities">
            {current && (
              <button
                ref={deleteTrigger}
                type="button"
                aria-label="Delete issue"
                aria-expanded={deleting}
                className="icon-button danger-text"
                disabled={busy || readOnly}
                onClick={() => {
                  if (deleting) cancelDeletion();
                  else setDeleting(true);
                }}
              >
                <Icon name="trash" />
              </button>
            )}
            <button
              type="button"
              className="icon-button"
              aria-label="Copy issue as Markdown"
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(
                    `# ${draft.title}\n\n${draft.description}\n\n${draft.subtasks.map((t) => `- [${t.done ? "x" : " "}] ${t.text}`).join("\n")}`,
                  );
                  setCopyFeedback("Copied");
                } catch {
                  setError("Could not copy to the clipboard.");
                }
              }}
            >
              <Icon name="copy" />
            </button>
            <span role="status" className="copy-feedback muted">
              {copyFeedback}
            </span>
          </div>
          <div className="dialog-actions">
            <button type="button" onClick={discard} disabled={busy}>
              Cancel
            </button>
            <button
              className="primary"
              disabled={busy || !ready || conflict || readOnly}
            >
              {busy ? "Saving…" : current ? "Save" : "Create issue"}
              <kbd aria-hidden="true">⌘ ↵</kbd>
            </button>
          </div>
        </footer>
      </form>
    </Dialog>
  );
}
