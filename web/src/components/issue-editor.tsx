"use client";
import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type ComponentPropsWithRef,
  type CSSProperties,
  type ReactNode,
  type UIEvent,
} from "react";
import { flushSync } from "react-dom";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { z } from "zod";
import {
  issueInput,
  memberAssignee,
  assigneeLabel,
  colors,
  labelColor,
  priorities,
  statuses,
  statusLabels,
  type Issue,
  type IssueInput,
  type Workspace,
} from "../lib/model";
import { readLocal } from "../lib/client";
import { maxPictures, tooMany } from "../lib/pictures";
import { preparePicture, type NewPicture } from "../lib/picture-upload";
import { Dialog } from "./dialog";
import { Notice } from "./notice";
import { Icon, PriorityIcon, StatusIcon } from "./icons";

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
/** Saved pictures to keep, in order, and new draft-only pictures to attach. */
export interface PictureChanges {
  keep: string[];
  add: NewPicture[];
}
interface SavedDraft {
  issue: IssueInput;
  revision: string | null;
  requestId: string;
  error?: string;
}
const recoverySchema = issueInput.extend({
  title: z.string().max(4000),
  subtasks: z
    .array(z.object({ text: z.string().max(4000), done: z.boolean() }).strict())
    .max(1000),
});

function IssueProperty({
  label,
  icon,
  color,
  children,
}: {
  label: string;
  icon?: ReactNode;
  color?: string;
  children: ReactNode;
}) {
  return (
    <label className="issue-property">
      <span>{label}</span>
      <span
        className={`issue-property-value${color ? " issue-property-tinted" : ""}`}
        style={
          color ? ({ "--property-color": color } as CSSProperties) : undefined
        }
      >
        {icon}
        {children}
      </span>
    </label>
  );
}

/** Saved creation date in the local format; legacy issues may have none. */
const createdDate = (createdAt: number | null) =>
  createdAt === null
    ? "Unknown"
    : new Date(createdAt * 1000).toLocaleDateString();

function GrowingTextarea({
  className,
  value,
  ...props
}: ComponentPropsWithRef<"textarea"> & { className: string; value: string }) {
  return (
    <div className={`growing-textarea ${className}`} data-value={value}>
      <textarea rows={1} value={value} {...props} />
    </div>
  );
}

export function IssueEditor({
  workspace,
  username,
  initial,
  readOnly = false,
  onClose,
  onSave,
  isCurrentRevision,
  onDelete,
}: {
  workspace: Workspace;
  username: string;
  initial: IssueInput;
  readOnly?: boolean;
  isCurrentRevision: (revision: string | null) => boolean;
  onClose: () => void;
  onSave: (
    issue: IssueInput,
    revision: string | null,
    requestId: string,
    pictures?: PictureChanges,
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
    [preview, setPreview] = useState(initial.id !== undefined),
    [deleting, setDeleting] = useState(false),
    [confirm, setConfirm] = useState("");
  const [copied, setCopied] = useState<"reference" | "markdown" | null>(null);
  const [focusMode, setFocusMode] = useState(false);
  // Picture changes stay in this editor until Save; Cancel discards them.
  const [newPictures, setNewPictures] = useState<NewPicture[]>([]),
    [removedPictures, setRemovedPictures] = useState<string[]>([]),
    [addingPictures, setAddingPictures] = useState(0);
  const pictureInput = useRef<HTMLInputElement>(null);
  const pictureUrls = useRef(new Set<string>());
  useEffect(() => {
    const urls = pictureUrls.current;
    return () => urls.forEach((url) => URL.revokeObjectURL(url));
  }, []);
  const [showHeaderTitle, setShowHeaderTitle] = useState(false);
  const wordCount = useMemo(
    () => draft.description.match(/\S+/g)?.length ?? 0,
    [draft.description],
  );
  const description = useRef<HTMLTextAreaElement>(null);
  const titleField = useRef<HTMLDivElement>(null);
  const addedSubtask = useRef<number | null>(null);
  const deletePrompt = useRef<HTMLHeadingElement>(null);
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
        if (typeof saved.error === "string") setError(saved.error);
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
  const savedPictures =
    workspace.issues.find((i) => i.id === draft.id)?.pictures ?? [];
  const keptPictures = savedPictures.filter(
    (p) => !removedPictures.includes(p.id),
  );
  const picturesChanged = newPictures.length > 0 || removedPictures.length > 0;
  const addPictures = async (files: Blob[]) => {
    if (keptPictures.length + newPictures.length + files.length > maxPictures) {
      setError(tooMany);
      return;
    }
    setError("");
    setAddingPictures((n) => n + files.length);
    for (const file of files) {
      try {
        const picture = await preparePicture(file);
        pictureUrls.current.add(picture.url);
        setNewPictures((list) =>
          list.length + keptPictures.length < maxPictures
            ? [...list, picture]
            : list,
        );
      } catch (e) {
        setError((e as Error).message);
      } finally {
        setAddingPictures((n) => n - 1);
      }
    }
  };
  const removeNewPicture = (picture: NewPicture) => {
    URL.revokeObjectURL(picture.url);
    pictureUrls.current.delete(picture.url);
    setNewPictures((list) => list.filter((p) => p !== picture));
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
      await onSave(
        parsed.data,
        revision,
        requestId || crypto.randomUUID(),
        picturesChanged
          ? { keep: keptPictures.map((p) => p.id), add: newPictures }
          : undefined,
      );
      finished.current = true;
      try {
        if (!preserveRecovery.current) localStorage.removeItem(key);
      } catch {
        /* The queued save remains available for sync. */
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
  const issueReference = current ? `${project?.key}-${current.number}` : null;
  const completedSubtasks = draft.subtasks.filter((task) => task.done).length;
  const conflict = !isCurrentRevision(revision);
  const updateHeaderTitle = (event: UIEvent<HTMLElement>) => {
    const titleBounds = titleField.current?.getBoundingClientRect();
    if (titleBounds)
      setShowHeaderTitle(
        titleBounds.bottom <= event.currentTarget.getBoundingClientRect().top,
      );
  };
  const copy = async (value: string, target: "reference" | "markdown") => {
    setCopied(null);
    try {
      await navigator.clipboard.writeText(value);
      setCopied(target);
    } catch {
      setError("Could not copy to the clipboard.");
    }
  };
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
      title={issueReference ?? "New issue"}
      titleContext={
        project && (
          <div className="issue-modal-project">
            <span
              className="issue-project-mark"
              style={{ background: colors[project.color] }}
              aria-hidden="true"
            />
            <span className="issue-modal-project-name" title={project.name}>
              {project.name}
            </span>
            <span aria-hidden="true">/</span>
          </div>
        )
      }
      titleAction={
        issueReference && (
          <>
            <button
              type="button"
              className="icon-button"
              aria-label="Copy issue reference"
              title={copied === "reference" ? "Copied" : "Copy issue reference"}
              onClick={() => void copy(issueReference, "reference")}
            >
              <Icon
                name={copied === "reference" ? "check" : "copy"}
                size={13}
              />
            </button>
            <span className="sr-only" role="status">
              {copied === "reference" ? "Issue reference copied" : ""}
            </span>
          </>
        )
      }
      titleSupplement={
        showHeaderTitle &&
        draft.title.trim() && (
          <span className="issue-header-title" aria-hidden="true">
            {draft.title}
          </span>
        )
      }
      onClose={discard}
      busy={busy}
      suspended={busy}
      fullScreenOnMobile
      focusDialogOnOpen
    >
      <form
        className="editor-form"
        onPaste={(e) => {
          const files = [...e.clipboardData.files].filter((f) =>
            f.type.startsWith("image/"),
          );
          if (!files.length || busy || readOnly) return;
          e.preventDefault(); // Keep the Markdown source unchanged.
          void addPictures(files);
        }}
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
        <div
          className={`editor-scroll${focusMode ? " editor-focus-mode" : ""}`}
          onScroll={updateHeaderTitle}
        >
          <div className="editor-document" onScroll={updateHeaderTitle}>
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
            <section className="editor-main">
              <label className="sr-only" htmlFor="issue-title">
                Issue title
              </label>
              <div
                className="issue-title-field"
                data-title={draft.title}
                ref={titleField}
              >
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
              {current && (
                <p className="issue-created">
                  Created {createdDate(current.createdAt)}
                </p>
              )}
              <div className="description-header">
                <span>
                  <Icon name="list" size={14} /> Description
                </span>
                <div className="description-actions">
                  <button
                    type="button"
                    className="text-button description-focus"
                    aria-pressed={focusMode}
                    onClick={() => setFocusMode(!focusMode)}
                  >
                    <Icon name="expand" size={14} /> Focus
                  </button>
                  <div className="segmented">
                    <button
                      type="button"
                      className={!preview ? "selected" : ""}
                      aria-pressed={!preview}
                      onClick={() => setPreview(false)}
                    >
                      Write
                    </button>
                    <button
                      type="button"
                      className={preview ? "selected" : ""}
                      aria-pressed={preview}
                      onClick={() => setPreview(true)}
                    >
                      Preview
                    </button>
                  </div>
                </div>
              </div>
              <div className="markdown-editor">
                {!preview ? (
                  <>
                    <div
                      className="format-toolbar"
                      role="group"
                      aria-label="Markdown formatting"
                    >
                      <button
                        type="button"
                        aria-label="Bold"
                        title="Bold"
                        onClick={() => format("**")}
                      >
                        <b>B</b>
                      </button>
                      <button
                        type="button"
                        aria-label="Italic"
                        title="Italic"
                        onClick={() => format("*")}
                      >
                        <i>I</i>
                      </button>
                      <button
                        type="button"
                        aria-label="Code"
                        title="Inline code"
                        onClick={() => format("`")}
                      >
                        <code>&lt;/&gt;</code>
                      </button>
                      <span className="format-divider" aria-hidden="true" />
                      <button
                        type="button"
                        aria-label="Heading 3"
                        title="Heading 3"
                        onClick={() => format("\n### ", "")}
                      >
                        H3
                      </button>
                      <button
                        type="button"
                        aria-label="List"
                        title="Bullet list"
                        onClick={() => format("\n- ", "")}
                      >
                        <Icon name="list" size={14} />
                      </button>
                      <button
                        type="button"
                        aria-label="Task list"
                        title="Task list"
                        onClick={() => format("\n- [ ] ", "")}
                      >
                        <Icon name="checklist" size={14} />
                      </button>
                      <button
                        type="button"
                        aria-label="Link"
                        title="Insert link"
                        onClick={() => format("[", "](https://)")}
                      >
                        <Icon name="link" size={14} />
                      </button>
                      <button
                        type="button"
                        aria-label="Attach picture"
                        title="Attach picture (or paste one)"
                        onClick={() => pictureInput.current?.click()}
                        disabled={busy || readOnly}
                      >
                        <Icon name="picture" size={14} />
                      </button>
                      <input
                        ref={pictureInput}
                        type="file"
                        accept="image/png,image/jpeg,image/gif,image/webp"
                        multiple
                        hidden
                        aria-label="Picture files"
                        onChange={(e) => {
                          const files = [...(e.target.files ?? [])];
                          e.target.value = "";
                          if (files.length) void addPictures(files);
                        }}
                      />
                    </div>
                    <label className="sr-only" htmlFor="issue-description">
                      Description
                    </label>
                    <GrowingTextarea
                      ref={description}
                      id="issue-description"
                      className="description-input"
                      placeholder="Add context, technical notes, or a little more detail…"
                      value={draft.description}
                      onChange={(e) => set("description", e.target.value)}
                      disabled={busy}
                      maxLength={1000000}
                    />
                  </>
                ) : (
                  <div
                    className="markdown"
                    onClick={(event) => {
                      if (
                        event.defaultPrevented ||
                        (event.target instanceof Element &&
                          event.target.closest("a[href]"))
                      )
                        return;
                      const selection = window.getSelection();
                      if (
                        selection &&
                        !selection.isCollapsed &&
                        event.currentTarget.contains(selection.anchorNode)
                      )
                        return;
                      // Mount and focus within the click so iOS can open the keyboard.
                      flushSync(() => setPreview(false));
                      description.current?.focus();
                    }}
                  >
                    <Markdown
                      remarkPlugins={[remarkGfm]}
                      components={{
                        img: ({ alt }) => (
                          <span className="muted">
                            [External image: {alt || "image"}]
                          </span>
                        ),
                        table: ({ children }) => (
                          <div className="markdown-table">
                            <table>{children}</table>
                          </div>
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
                <div className="markdown-editor-footer">
                  <span>
                    <Icon name="document" size={14} /> Markdown supported
                  </span>
                  <span className="markdown-counts">
                    {wordCount.toLocaleString()} words,{" "}
                    {draft.description.length.toLocaleString()} characters
                  </span>
                </div>
              </div>
              {(keptPictures.length > 0 ||
                newPictures.length > 0 ||
                addingPictures > 0) && (
                <section className="attachments" aria-label="Pictures">
                  <h3>Pictures</h3>
                  <div className="attachment-list">
                    {current &&
                      keptPictures.map((p, index) => {
                        const url = `/api/workspaces/${workspace.id}/pictures/${current.id}/${encodeURIComponent(p.id)}`;
                        return (
                          <figure key={p.id} className="attachment">
                            <a
                              target="_blank"
                              rel="noopener noreferrer"
                              href={url}
                            >
                              <img
                                alt={`Picture ${index + 1}`}
                                src={url}
                                width={p.width}
                                height={p.height}
                              />
                            </a>
                            <button
                              type="button"
                              className="icon-button attachment-remove"
                              aria-label={`Remove picture ${index + 1}`}
                              disabled={busy || readOnly}
                              onClick={() =>
                                setRemovedPictures((ids) => [...ids, p.id])
                              }
                            >
                              <Icon name="close" size={12} />
                            </button>
                          </figure>
                        );
                      })}
                    {newPictures.map((p, index) => (
                      <figure key={p.id} className="attachment unsaved">
                        <a
                          target="_blank"
                          rel="noopener noreferrer"
                          href={p.url}
                        >
                          <img
                            alt={`New picture ${index + 1}`}
                            src={p.url}
                            width={p.width}
                            height={p.height}
                          />
                        </a>
                        <figcaption>Not saved</figcaption>
                        <button
                          type="button"
                          className="icon-button attachment-remove"
                          aria-label={`Remove new picture ${index + 1}`}
                          disabled={busy}
                          onClick={() => removeNewPicture(p)}
                        >
                          <Icon name="close" size={12} />
                        </button>
                      </figure>
                    ))}
                    {addingPictures > 0 && (
                      <p className="muted" role="status">
                        Preparing picture…
                      </p>
                    )}
                  </div>
                  <p className="muted">
                    {picturesChanged
                      ? "Picture changes save with the issue and need a connection. They are not kept in this device's draft recovery copy."
                      : "Open a picture to view or save its full resolution."}
                  </p>
                </section>
              )}
              <section
                className="subtasks-section"
                aria-labelledby="subtasks-heading"
              >
                <div className="subtasks-header">
                  <h3 id="subtasks-heading">Sub-issues</h3>
                  <span className="subtasks-count mono">
                    {completedSubtasks}/{draft.subtasks.length}
                  </span>
                  {draft.subtasks.length > 0 && (
                    <progress
                      aria-label="Completed sub-issues"
                      max={draft.subtasks.length}
                      value={completedSubtasks}
                    />
                  )}
                </div>
                <div className="subtasks">
                  {draft.subtasks.map((task, index) => {
                    const titleId = `subtask-title-${index}`;
                    const editId = `edit-${titleId}`;
                    return (
                      <div
                        className={`subtask${task.done ? " subtask-done" : ""}`}
                        key={index}
                      >
                        <label className="subtask-check">
                          <input
                            aria-label={`Complete sub-issue ${index + 1}`}
                            type="checkbox"
                            checked={task.done}
                            disabled={busy}
                            onChange={(e) =>
                              set(
                                "subtasks",
                                draft.subtasks.map((t, j) =>
                                  j === index
                                    ? { ...t, done: e.target.checked }
                                    : t,
                                ),
                              )
                            }
                          />
                        </label>
                        <GrowingTextarea
                          className="subtask-title"
                          id={titleId}
                          ref={(field) => {
                            if (field && addedSubtask.current === index) {
                              addedSubtask.current = null;
                              field.focus();
                            }
                          }}
                          aria-label={`Sub-issue ${index + 1}`}
                          placeholder="Sub-issue title"
                          value={task.text}
                          disabled={busy}
                          onKeyDown={(e) => {
                            if (
                              e.key !== "Enter" ||
                              e.shiftKey ||
                              e.metaKey ||
                              e.ctrlKey ||
                              e.nativeEvent.isComposing
                            )
                              return;
                            e.preventDefault();
                            const edit =
                              e.currentTarget.form?.elements.namedItem(editId);
                            if (edit instanceof HTMLButtonElement) edit.focus();
                          }}
                          onChange={(e) =>
                            set(
                              "subtasks",
                              draft.subtasks.map((t, j) =>
                                j === index
                                  ? { ...t, text: e.target.value }
                                  : t,
                              ),
                            )
                          }
                        />
                        <div className="subtask-actions">
                          <button
                            id={editId}
                            type="button"
                            className="icon-button subtask-edit"
                            disabled={busy}
                            aria-label={`Edit sub-issue ${index + 1}`}
                            aria-controls={titleId}
                            title="Edit sub-issue"
                            onClick={(e) => {
                              const title =
                                e.currentTarget.form?.elements.namedItem(
                                  titleId,
                                );
                              if (title instanceof HTMLTextAreaElement) {
                                title.focus();
                                title.select();
                              }
                            }}
                          >
                            <Icon name="compose" size={14} />
                          </button>
                          <button
                            type="button"
                            className="icon-button subtask-remove"
                            disabled={busy}
                            aria-label={`Remove sub-issue ${index + 1}`}
                            onClick={() =>
                              set(
                                "subtasks",
                                draft.subtasks.filter((_, j) => j !== index),
                              )
                            }
                          >
                            <Icon name="trash" size={13} />
                          </button>
                        </div>
                      </div>
                    );
                  })}
                  <button
                    type="button"
                    className="add-subtask"
                    aria-label="Add sub-issue"
                    disabled={busy}
                    onClick={() => {
                      addedSubtask.current = draft.subtasks.length;
                      set("subtasks", [
                        ...draft.subtasks,
                        { text: "", done: false },
                      ]);
                    }}
                  >
                    <Icon name="plus" size={16} /> Add a sub-issue…
                  </button>
                </div>
              </section>
            </section>
            {deleting && current && (
              <div className="delete-confirmation issue-delete">
                <div className="issue-delete-header">
                  <span className="issue-delete-badge" aria-hidden="true">
                    <Icon name="trash" size={16} />
                  </span>
                  <div>
                    <h3 ref={deletePrompt} tabIndex={-1}>
                      Delete this issue?
                    </h3>
                    <p>
                      {issueReference} and its pictures are removed permanently.
                    </p>
                  </div>
                </div>
                <label className="issue-delete-field">
                  <span>
                    Type <strong>{issueReference}</strong> to confirm
                  </span>
                  <input
                    value={confirm}
                    onChange={(e) => setConfirm(e.target.value)}
                    disabled={busy}
                    placeholder={issueReference ?? undefined}
                    autoCapitalize="characters"
                    autoComplete="off"
                    spellCheck={false}
                  />
                </label>
                <div className="issue-delete-actions">
                  <button
                    type="button"
                    onClick={cancelDeletion}
                    disabled={busy}
                  >
                    Cancel deletion
                  </button>
                  <button
                    type="button"
                    className="danger-button"
                    disabled={busy || confirm !== issueReference}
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
              </div>
            )}
          </div>
          <aside className="editor-inspector">
            <h3 className="eyebrow">Properties</h3>
            <IssueProperty
              label="Project"
              icon={
                project && (
                  <span
                    className="issue-project-mark"
                    style={{ background: colors[project.color] }}
                    aria-hidden="true"
                  />
                )
              }
            >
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
            </IssueProperty>
            <IssueProperty
              label="Status"
              icon={<StatusIcon status={draft.status} />}
              color={draft.status === "InReview" ? "var(--accent)" : undefined}
            >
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
            </IssueProperty>
            <IssueProperty
              label="Priority"
              icon={<PriorityIcon priority={draft.priority} decorative />}
            >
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
            </IssueProperty>
            <IssueProperty
              label="Assignee"
              icon={
                draft.assignee ? (
                  <span className="issue-assignee-mark" aria-hidden="true">
                    {draft.assignee === "AI"
                      ? "AI"
                      : draft.assignee[0].toUpperCase()}
                  </span>
                ) : (
                  <Icon name="person" />
                )
              }
            >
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
            </IssueProperty>
            <IssueProperty
              label="Label"
              color={draft.label ? labelColor(draft.label) : undefined}
              icon={
                draft.label && (
                  <span
                    className="label-dot"
                    style={{ color: labelColor(draft.label) }}
                    aria-hidden="true"
                  />
                )
              }
            >
              <input
                list="issue-labels"
                placeholder="Add label…"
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
            </IssueProperty>
            <IssueProperty label="Estimate">
              <input
                type="number"
                min="0"
                max="4294967295"
                value={draft.estimate}
                disabled={busy}
                onChange={(e) => set("estimate", Number(e.target.value))}
              />
              <span className="issue-estimate-unit" aria-hidden="true">
                pts
              </span>
            </IssueProperty>
            <IssueProperty label="Cycle">
              <input
                value={draft.cycle}
                placeholder="Add cycle…"
                disabled={busy}
                onChange={(e) => set("cycle", e.target.value)}
              />
            </IssueProperty>
            <label className="issue-starred">
              <span>
                <Icon name="star" /> Starred
              </span>
              <input
                type="checkbox"
                checked={draft.starred}
                disabled={busy}
                onChange={(e) => set("starred", e.target.checked)}
              />
            </label>
            {current && (
              <dl className="issue-date muted">
                <dt>Created</dt>
                <dd className="mono">{createdDate(current.createdAt)}</dd>
              </dl>
            )}
          </aside>
        </div>
        {error && <Notice tone="error" message={error} />}
        <footer className="dialog-footer">
          <div className="editor-utilities">
            {current && (
              <button
                ref={deleteTrigger}
                type="button"
                aria-label="Delete issue"
                title="Delete issue"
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
              title="Copy issue as Markdown"
              onClick={() =>
                void copy(
                  `# ${draft.title}\n\n${draft.description}\n\n${draft.subtasks.map((t) => `- [${t.done ? "x" : " "}] ${t.text}`).join("\n")}`,
                  "markdown",
                )
              }
            >
              <Icon name="copy" />
            </button>
            <span role="status" className="copy-feedback muted">
              {copied === "markdown" ? "Copied" : ""}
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
            </button>
          </div>
        </footer>
      </form>
    </Dialog>
  );
}
