"use client";
import { useEffect, useRef, useState } from "react";
import {
  colors,
  projectInput,
  type ProjectInput,
  type WorkspaceSummary,
} from "../lib/model";
import { Dialog } from "./dialog";
import { Icon } from "./icons";
import { Notice } from "./notice";
export function ProjectEditor({
  initial,
  issueCount = 0,
  onClose,
  onSave,
  onDelete,
  copyTargets = [],
  onCopy,
}: {
  initial?: ProjectInput;
  issueCount?: number;
  onClose: () => void;
  onSave: (project: ProjectInput) => Promise<void>;
  /** Downloads a complete backup, then deletes the saved project. */
  onDelete?: (confirmation: string) => Promise<void>;
  /** Other workspaces the user belongs to. */
  copyTargets?: WorkspaceSummary[];
  /** Copies the saved project and its issues into another workspace. */
  onCopy?: (target: string, key: string, requestId: string) => Promise<void>;
}) {
  const [draft, setDraft] = useState<ProjectInput>(
    initial ?? { name: "", key: "", description: "", color: 0 },
  );
  const [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const [deleting, setDeleting] = useState(false),
    [confirm, setConfirm] = useState("");
  const deletePrompt = useRef<HTMLParagraphElement>(null);
  const [copying, setCopying] = useState(false),
    [copyTarget, setCopyTarget] = useState(copyTargets[0]?.id ?? ""),
    [copyKey, setCopyKey] = useState(initial?.key ?? "");
  // One ID per destination and key, so a retried request never copies twice.
  const copyRequest = useRef(crypto.randomUUID());
  const copyPrompt = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (copying) copyPrompt.current?.focus();
  }, [copying]);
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
          {copying && onCopy && (
            <div className="copy-project">
              <p ref={copyPrompt} tabIndex={-1}>
                Copy <strong>{savedName}</strong> and its {issues} to another
                workspace. Issues keep their numbers, order, details, and
                pictures; this project stays unchanged.
              </p>
              {copyTargets.length ? (
                <>
                  <label>
                    Destination workspace
                    <select
                      value={copyTarget}
                      onChange={(e) => {
                        setCopyTarget(e.target.value);
                        copyRequest.current = crypto.randomUUID();
                      }}
                      disabled={busy}
                    >
                      {copyTargets.map((w) => (
                        <option key={w.id} value={w.id}>
                          {w.name}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Project key in destination
                    <input
                      value={copyKey}
                      onChange={(e) => {
                        setCopyKey(e.target.value.toUpperCase());
                        copyRequest.current = crypto.randomUUID();
                      }}
                      maxLength={8}
                      disabled={busy}
                      autoComplete="off"
                      spellCheck={false}
                    />
                  </label>
                  <div className="copy-project-actions">
                    <button
                      type="button"
                      onClick={() => setCopying(false)}
                      disabled={busy}
                    >
                      Cancel copy
                    </button>
                    <button
                      type="button"
                      className="primary"
                      disabled={busy || !copyTarget || !copyKey.trim()}
                      onClick={async () => {
                        setBusy(true);
                        setError("");
                        try {
                          await onCopy(
                            copyTarget,
                            copyKey,
                            copyRequest.current,
                          );
                        } catch (e) {
                          setError((e as Error).message);
                          setBusy(false);
                        }
                      }}
                    >
                      {busy ? "Copying…" : "Copy to workspace"}
                    </button>
                  </div>
                </>
              ) : (
                <p>Create or join another workspace to copy this project.</p>
              )}
            </div>
          )}
          {error && <Notice tone="error" message={error} />}
        </div>
        <footer className="dialog-footer">
          {(onDelete || onCopy) && (
            <div className="editor-utilities">
              {onCopy && (
                <button
                  type="button"
                  aria-label="Copy project"
                  title="Copy to another workspace"
                  aria-expanded={copying}
                  className="icon-button"
                  disabled={busy}
                  onClick={() => {
                    setCopying(!copying);
                    setDeleting(false);
                  }}
                >
                  <Icon name="copy" />
                </button>
              )}
              {onDelete && (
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
                    setCopying(false);
                  }}
                >
                  <Icon name="trash" />
                </button>
              )}
            </div>
          )}
          <div className="dialog-actions">
            <button type="button" onClick={onClose} disabled={busy}>
              Cancel
            </button>
            <button className="primary" disabled={busy || deleting || copying}>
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
