"use client";
import { useState } from "react";
import { colors, projectInput, type ProjectInput } from "../lib/model";
import { Dialog } from "./dialog";
import { Notice } from "./notice";
export function ProjectEditor({
  initial,
  onClose,
  onSave,
}: {
  initial?: ProjectInput;
  onClose: () => void;
  onSave: (project: ProjectInput) => Promise<void>;
}) {
  const [draft, setDraft] = useState<ProjectInput>(
    initial ?? { name: "", key: "", description: "", color: 0 },
  );
  const [busy, setBusy] = useState(false),
    [error, setError] = useState("");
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
          {error && <Notice tone="error" message={error} />}
        </div>
        <footer className="dialog-footer">
          <div className="dialog-actions">
            <button type="button" onClick={onClose} disabled={busy}>
              Cancel
            </button>
            <button className="primary" disabled={busy}>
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
