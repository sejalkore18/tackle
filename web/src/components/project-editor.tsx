"use client";
import { useEffect, useRef, useState } from "react";
import { colors, projectInput, type ProjectInput } from "../lib/model";
import { Dialog } from "./dialog";
import { Icon } from "./icons";
import { Notice } from "./notice";
export function ProjectEditor({
  initial,
  issueCount = 0,
  onClose,
  onSave,
  onDelete,
}: {
  initial?: ProjectInput;
  issueCount?: number;
  onClose: () => void;
  onSave: (project: ProjectInput) => Promise<void>;
  /** Downloads a complete backup, then deletes the saved project. */
  onDelete?: (confirmation: string) => Promise<void>;
}) {
  const [draft, setDraft] = useState<ProjectInput>(
    initial ?? { name: "", key: "", description: "", color: 0 },
  );
  const [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const [deleting, setDeleting] = useState(false),
    [confirm, setConfirm] = useState("");
  const deletePrompt = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (deleting) deletePrompt.current?.focus();
  }, [deleting]);
  const savedName = initial?.name ?? "";
  const issues = `${issueCount} ${issueCount === 1 ? "issue" : "issues"}`;
  return (
    <Dialog
      title={initial ? "Edit project" : "New project"}
      onClose={onClose}
      busy={busy}
      suspended={busy}
    >
      <form
        className="simple-form"
        onSubmit={async (e) => {
          e.preventDefault();
          const parsed = projectInput.safeParse(draft);
          if (!parsed.success) {
            setError(parsed.error.issues[0].message);
            return;
          }
          setBusy(true);
          try {
            await onSave(parsed.data);
            onClose();
          } catch (e) {
            setError((e as Error).message);
          } finally {
            setBusy(false);
          }
        }}
      >
        <div className="simple-form-body">
          <label>
            Name
            <input
              data-dialog-autofocus
              value={draft.name}
              onChange={(e) => setDraft({ ...draft, name: e.target.value })}
              required
              maxLength={4000}
              disabled={busy}
            />
          </label>
          <label>
            Issue prefix
            <input
              value={draft.key}
              onChange={(e) =>
                setDraft({ ...draft, key: e.target.value.toUpperCase() })
              }
              maxLength={8}
              placeholder="e.g. PLT"
              required
              disabled={busy}
            />
          </label>
          <label>
            Description
            <textarea
              value={draft.description}
              onChange={(e) =>
                setDraft({ ...draft, description: e.target.value })
              }
              rows={4}
              disabled={busy}
            />
          </label>
          <fieldset>
            <legend>Project color</legend>
            <div className="color-choices">
              {colors.map((color, i) => (
                <button
                  type="button"
                  aria-label={`Color ${i + 1}`}
                  aria-pressed={draft.color === i}
                  className={draft.color === i ? "chosen" : ""}
                  style={{ color }}
                  key={color}
                  onClick={() => setDraft({ ...draft, color: i })}
                  disabled={busy}
                >
                  <span aria-hidden="true" />
                </button>
              ))}
            </div>
          </fieldset>
          {deleting && onDelete && (
            <div className="delete-confirmation">
              <p ref={deletePrompt} tabIndex={-1}>
                Permanently delete <strong>{savedName}</strong> and its {issues}{" "}
                for everyone in this workspace? A complete workspace backup
                downloads first; nothing is deleted if it fails. Type the
                project name to confirm.
              </p>
              <input
                aria-label="Confirm project name"
                value={confirm}
                onChange={(e) => setConfirm(e.target.value)}
                disabled={busy}
                autoComplete="off"
                spellCheck={false}
              />
              <button
                type="button"
                onClick={() => {
                  setDeleting(false);
                  setConfirm("");
                }}
                disabled={busy}
              >
                Cancel deletion
              </button>
              <button
                type="button"
                className="danger-button"
                disabled={busy || confirm.trim() !== savedName}
                onClick={async () => {
                  setBusy(true);
                  setError("");
                  try {
                    await onDelete(confirm);
                    onClose();
                  } catch (e) {
                    setError((e as Error).message);
                  } finally {
                    setBusy(false);
                  }
                }}
              >
                {busy ? "Deleting…" : "Back up and delete"}
              </button>
            </div>
          )}
          {error && <Notice tone="error" message={error} />}
        </div>
        <footer className="dialog-footer">
          {onDelete && (
            <div className="editor-utilities">
              <button
                type="button"
                aria-label="Delete project"
                title="Delete project"
                aria-expanded={deleting}
                className="icon-button danger-text"
                disabled={busy}
                onClick={() => {
                  setDeleting(!deleting);
                  setConfirm("");
                }}
              >
                <Icon name="trash" />
              </button>
            </div>
          )}
          <div className="dialog-actions">
            <button type="button" onClick={onClose} disabled={busy}>
              Cancel
            </button>
            <button className="primary" disabled={busy || deleting}>
              {busy ? "Saving…" : initial ? "Save" : "Create project"}
            </button>
          </div>
        </footer>
      </form>
    </Dialog>
  );
}
export function WorkspaceEditor({
  onClose,
  onSave,
}: {
  onClose: () => void;
  onSave: (name: string, requestId: string) => Promise<void>;
}) {
  const [name, setName] = useState(""),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const [requestId] = useState(() => crypto.randomUUID());
  return (
    <Dialog title="Create workspace" onClose={onClose} busy={busy}>
      <form
        className="simple-form"
        onSubmit={async (e) => {
          e.preventDefault();
          setBusy(true);
          try {
            await onSave(name.trim(), requestId);
            onClose();
          } catch (e) {
            setError((e as Error).message);
          } finally {
            setBusy(false);
          }
        }}
      >
        <div className="simple-form-body">
          <label>
            Name
            <input
              data-dialog-autofocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              required
              maxLength={4000}
              disabled={busy}
            />
          </label>
          <p className="muted">
            Saved to your Tackle account in MongoDB. Available on your other
            devices after they reload.
          </p>
          {error && <Notice tone="error" message={error} />}
        </div>
        <footer className="dialog-footer">
          <div className="dialog-actions">
            <button type="button" onClick={onClose} disabled={busy}>
              Cancel
            </button>
            <button className="primary" disabled={busy || !name.trim()}>
              {busy ? "Creating…" : "Create workspace"}
            </button>
          </div>
        </footer>
      </form>
    </Dialog>
  );
}
