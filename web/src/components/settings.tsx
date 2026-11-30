"use client";
import { useRef, useState } from "react";
import { downloadBackup } from "../lib/backup";
import { colors, type Project, type Workspace } from "../lib/model";
import { Avatar } from "./issue-views";
import { Icon } from "./icons";
import { Notice } from "./notice";
import { HomeScreenInstructions, useHomeScreen } from "./pwa";

type Feedback = {
  section: "account" | "workspace" | "people";
  tone: "success" | "error";
  message: string;
};

export function Settings({
  username,
  workspace,
  theme,
  busy,
  syncPending,
  readOnly,
  onTheme,
  onLogout,
  onAddMember,
  onRemoveMember,
  onEditProject,
  onCreateWorkspace,
  onRename,
  onDeleteWorkspace,
}: {
  username: string;
  workspace: Workspace | null;
  theme: string;
  busy: boolean;
  syncPending: boolean;
  readOnly: boolean;
  onTheme: (theme: string) => void;
  onLogout: () => Promise<void>;
  onAddMember: (name: string) => Promise<void>;
  /** Owner-only; revokes the collaborator's access to this workspace. */
  onRemoveMember: (name: string) => Promise<void>;
  onEditProject: (project: Project) => void;
  onCreateWorkspace: () => void;
  onRename: (name: string) => Promise<void>;
  /** Owner-only permanent deletion; resolves once the server confirms it. */
  onDeleteWorkspace: (confirmation: string) => Promise<void>;
}) {
  const [member, setMember] = useState("");
  const [name, setName] = useState(workspace?.name ?? "");
  const [feedback, setFeedback] = useState<Feedback>();
  const [backingUp, setBackingUp] = useState(false);
  const [deleting, setDeleting] = useState(false),
    [confirmDelete, setConfirmDelete] = useState(""),
    [removing, setRemoving] = useState(false);
  const canDelete = workspace?.owner === username;
  const [confirmRemove, setConfirmRemove] = useState<string | null>(null);
  const homeScreen = useHomeScreen();
  const page = useRef<HTMLDivElement>(null);
  const canInvite = workspace?.owner === username;
  const showPeople = canInvite || (workspace?.members.length ?? 0) > 1;
  const workspaceBusy = busy || readOnly;

  const report = (section: Feedback["section"], error: unknown) =>
    setFeedback({ section, tone: "error", message: (error as Error).message });
  const notice = (section: Feedback["section"]) =>
    feedback?.section === section && (
      <Notice tone={feedback.tone} message={feedback.message} />
    );

  return (
    <div className="settings-page page-scroll" ref={page}>
      <div className="workspace-page-heading">
        <h1>Settings</h1>
        <p>Appearance, account, and workspace access</p>
      </div>
      <nav className="settings-jump" aria-label="Settings sections">
        {[
          ["appearance", "Appearance"],
          ["account", "Account"],
          ...(workspace ? [["workspace", "Workspace"]] : []),
          ["install", "Home Screen"],
        ].map(([id, label]) => (
          <button
            type="button"
            key={id}
            onClick={() => {
              const heading = page.current?.querySelector<HTMLHeadingElement>(
                `#settings-${id}`,
              );
              heading?.focus({ preventScroll: true });
              heading?.scrollIntoView({ block: "start" });
            }}
          >
            {label}
          </button>
        ))}
      </nav>

      <section className="settings-section">
        <h2 id="settings-appearance" tabIndex={-1}>
          Appearance
        </h2>
        <div className="theme-choices" role="group" aria-label="Theme">
          {["dark", "light"].map((choice) => (
            <button
              key={choice}
              className={theme === choice ? "selected" : ""}
              aria-pressed={theme === choice}
              onClick={() => onTheme(choice)}
            >
              <span
                className={`theme-preview theme-preview-${choice}`}
                aria-hidden="true"
              >
                <span />
              </span>
              <span>{choice === "dark" ? "Dark" : "Bluelight"}</span>
              {theme === choice && <Icon name="check" size={14} />}
            </button>
          ))}
        </div>
      </section>

      <section className="settings-section">
        <h2 id="settings-account" tabIndex={-1}>
          Account
        </h2>
        <div className="settings-card settings-account">
          <span className="account-name">
            <Avatar name={username} />
            <span>{username}</span>
          </span>
          <button
            disabled={busy || syncPending}
            onClick={async () => {
              try {
                await onLogout();
              } catch (error) {
                report("account", error);
              }
            }}
          >
            Log out
          </button>
        </div>
        {notice("account")}
      </section>

      <section className="settings-section">
        <div className="settings-section-heading">
          <h2 id="settings-workspace" tabIndex={-1}>
            Workspace
          </h2>
          <button onClick={onCreateWorkspace} disabled={busy || syncPending}>
            <Icon name="plus" /> Create workspace
          </button>
        </div>
        {workspace && (
          <div className="settings-card">
            <form
              className="settings-inline-form"
              onSubmit={async (e) => {
                e.preventDefault();
                try {
                  await onRename(name.trim());
                  setFeedback({
                    section: "workspace",
                    tone: "success",
                    message: "Workspace rename queued.",
                  });
                } catch (error) {
                  report("workspace", error);
                }
              }}
            >
              <label>
                Name
                <input
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  disabled={workspaceBusy}
                  required
                />
              </label>
              <button
                disabled={
                  workspaceBusy ||
                  name.trim() === workspace.name ||
                  !name.trim()
                }
              >
                Save name
              </button>
            </form>
            <div className="settings-storage">
              <div>
                <h3>Workspace storage</h3>
                <p className="muted">
                  Shared with the native app. Changes save when you’re online.
                </p>
              </div>
              <span className="label-chip">MongoDB</span>
            </div>
            <div className="settings-storage">
              <div>
                <h3>Backup</h3>
                <p className="muted">
                  Download every project, issue, and picture as a file native
                  Tackle can read.
                </p>
                {syncPending && (
                  <p className="settings-warning" role="status">
                    Changes still waiting to sync are not included in the
                    backup.
                  </p>
                )}
              </div>
              <button
                disabled={backingUp}
                onClick={async () => {
                  setBackingUp(true);
                  try {
                    const file = await downloadBackup(workspace.id);
                    setFeedback({
                      section: "workspace",
                      tone: "success",
                      message: `Backup downloaded as ${file}.`,
                    });
                  } catch (error) {
                    report("workspace", error);
                  } finally {
                    setBackingUp(false);
                  }
                }}
              >
                <Icon name="download" />{" "}
                {backingUp ? "Preparing…" : "Download backup"}
              </button>
            </div>
            {canDelete && (
              <div className="settings-storage">
                <div>
                  <h3>Delete workspace</h3>
                  <p className="muted">
                    Permanently delete this workspace for everyone.
                  </p>
                </div>
                <button
                  className="danger-text"
                  aria-expanded={deleting}
                  disabled={removing}
                  onClick={() => {
                    setDeleting(!deleting);
                    setConfirmDelete("");
                  }}
                >
                  <Icon name="trash" /> Delete workspace…
                </button>
              </div>
            )}
            {canDelete && deleting && (
              <div className="delete-confirmation settings-delete">
                <p>
                  Permanently delete <strong>{workspace.name}</strong>, its{" "}
                  {workspace.projects.length}{" "}
                  {workspace.projects.length === 1 ? "project" : "projects"} and{" "}
                  {workspace.issues.length}{" "}
                  {workspace.issues.length === 1 ? "issue" : "issues"},
                  including pictures, for everyone. This deletes its MongoDB
                  database, removes every collaborator’s access, creates no
                  backup, and cannot be undone. Changes waiting to sync here are
                  discarded. Other devices, including native Tackle, remove
                  their cached copies and managed backups when they reconnect.
                  Type the workspace name to confirm.
                </p>
                <input
                  aria-label="Confirm workspace name"
                  value={confirmDelete}
                  onChange={(e) => setConfirmDelete(e.target.value)}
                  disabled={removing}
                  autoComplete="off"
                  spellCheck={false}
                />
                <button
                  type="button"
                  onClick={() => {
                    setDeleting(false);
                    setConfirmDelete("");
                  }}
                  disabled={removing}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  className="danger-button"
                  disabled={
                    removing || busy || confirmDelete.trim() !== workspace.name
                  }
                  onClick={async () => {
                    setRemoving(true);
                    try {
                      await onDeleteWorkspace(confirmDelete);
                    } catch (error) {
                      report("workspace", error);
                      setRemoving(false);
                    }
                  }}
                >
                  {removing ? "Deleting…" : "Delete workspace"}
                </button>
              </div>
            )}
            {notice("workspace")}
          </div>
        )}
      </section>

      {workspace && showPeople && (
        <section className="settings-section">
          <h2>Workspace access</h2>
          <div className="settings-card">
            {canInvite && (
              <form
                className="settings-inline-form"
                onSubmit={async (e) => {
                  e.preventDefault();
                  try {
                    await onAddMember(member.trim());
                    setMember("");
                    setFeedback({
                      section: "people",
                      tone: "success",
                      message: "Collaborator added.",
                    });
                  } catch (error) {
                    report("people", error);
                  }
                }}
              >
                <label>
                  Username
                  <input
                    value={member}
                    onChange={(e) => setMember(e.target.value)}
                    disabled={workspaceBusy}
                    autoCapitalize="none"
                    spellCheck={false}
                    required
                  />
                </label>
                <button
                  className="primary"
                  disabled={workspaceBusy || syncPending || !member.trim()}
                >
                  {busy ? "Adding…" : "Add collaborator"}
                </button>
              </form>
            )}
            {notice("people")}
            {workspace.members.length > 1 && (
              <ul className="workspace-access">
                {workspace.members.map((member) => (
                  <li className="access-row" key={member}>
                    <Avatar name={member} />
                    <span>{member}</span>
                    <small className="muted">
                      {member === workspace.owner ? "Owner" : "Collaborator"}
                    </small>
                    {canInvite && member !== workspace.owner && (
                      <button
                        className="danger-text"
                        aria-label={`Remove ${member}`}
                        aria-expanded={confirmRemove === member}
                        disabled={workspaceBusy || syncPending}
                        onClick={() =>
                          setConfirmRemove(
                            confirmRemove === member ? null : member,
                          )
                        }
                      >
                        Remove
                      </button>
                    )}
                    {confirmRemove === member && (
                      <div className="delete-confirmation access-remove">
                        <p>
                          Remove <strong>{member}</strong> from this workspace?
                          They lose access on every device the next time it
                          checks in. Issues assigned to them stay as they are.
                        </p>
                        <button
                          type="button"
                          onClick={() => setConfirmRemove(null)}
                          disabled={busy}
                        >
                          Cancel
                        </button>
                        <button
                          type="button"
                          className="danger-button"
                          disabled={workspaceBusy || syncPending}
                          onClick={async () => {
                            try {
                              await onRemoveMember(member);
                              setConfirmRemove(null);
                              setFeedback({
                                section: "people",
                                tone: "success",
                                message: `Removed ${member} from this workspace.`,
                              });
                            } catch (error) {
                              report("people", error);
                            }
                          }}
                        >
                          {busy ? "Removing…" : `Remove ${member}`}
                        </button>
                      </div>
                    )}
                  </li>
                ))}
              </ul>
            )}
          </div>
        </section>
      )}

      {!!workspace?.projects.length && (
        <section className="settings-section">
          <h2>Manage projects</h2>
          <ul className="settings-card settings-projects">
            {workspace.projects.map((project) => (
              <li className="manage-project" key={project.id}>
                <span
                  className="project-dot"
                  style={{ background: colors[project.color] }}
                />
                <span className="settings-project-name">{project.name}</span>
                <span className="mono muted">{project.key}</span>
                <button
                  onClick={() => onEditProject(project)}
                  disabled={workspaceBusy}
                >
                  Edit
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}

      <section className="settings-section">
        <h2 id="settings-install" tabIndex={-1}>
          Home Screen
        </h2>
        <div className="settings-card settings-install">
          {homeScreen === "installed" ? (
            <p>Running as an installed app.</p>
          ) : (
            <HomeScreenInstructions />
          )}
          <p className="muted">
            {homeScreen === "installed"
              ? "Reconnect and sign in to recover drafts after an offline reload."
              : "Sign in if prompted. Drafts are stored in the app where you edit them."}
          </p>
        </div>
      </section>
    </div>
  );
}
