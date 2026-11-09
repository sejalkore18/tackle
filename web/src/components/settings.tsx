"use client";
import { useState } from "react";
import type { Project, Workspace } from "../lib/model";
import { Avatar } from "./issue-views";
import { Icon } from "./icons";
export function Settings({
  username,
  workspace,
  theme,
  busy,
  onTheme,
  onLogout,
  onAddMember,
  onEditProject,
  onCreateWorkspace,
  onRename,
}: {
  username: string;
  workspace: Workspace | null;
  theme: string;
  busy: boolean;
  onTheme: (theme: string) => void;
  onLogout: () => Promise<void>;
  onAddMember: (name: string) => Promise<void>;
  onEditProject: (project: Project) => void;
  onCreateWorkspace: () => void;
  onRename: (name: string) => Promise<void>;
}) {
  const [member, setMember] = useState(""),
    [message, setMessage] = useState(""),
    [error, setError] = useState("");
  const [name, setName] = useState(workspace?.name ?? "");
  return (
    <div className="settings-page page-scroll">
      <h1>Settings</h1>
      <p className="page-subtitle">Make Tackle your own.</p>
      <h2>Appearance</h2>
      <section className="settings-card horizontal">
        <div>
          <h3>Theme</h3>
          <p className="muted">Choose your workspace appearance.</p>
        </div>
        <div className="theme-choices">
          {["dark", "light"].map((t) => (
            <button
              key={t}
              className={theme === t ? "selected" : ""}
              aria-pressed={theme === t}
              onClick={() => onTheme(t)}
            >
              {t === "dark" ? "Dark" : "Light"}
            </button>
          ))}
        </div>
      </section>
      <h2>Session</h2>
      <section className="settings-card horizontal">
        <span className="account-name">
          <Avatar name={username} />
          {username}
        </span>
        <button
          disabled={busy}
          onClick={async () => {
            try {
              await onLogout();
            } catch (e) {
              setError((e as Error).message);
            }
          }}
        >
          Log out
        </button>
      </section>
      {workspace && (
        <>
          <h2>Workspace storage</h2>
          <section className="settings-card horizontal">
            <div>
              <h3>MongoDB</h3>
              <p className="muted">
                Shared with the native application. Changes save when you’re
                online.
              </p>
            </div>
            <span className="label-chip">Connected account</span>
          </section>
          <section className="settings-section">
            <h2>Workspace</h2>
            <form
              className="settings-card"
              onSubmit={async (e) => {
                e.preventDefault();
                try {
                  await onRename(name.trim());
                  setMessage("Workspace renamed.");
                  setError("");
                } catch (e) {
                  setError((e as Error).message);
                }
              }}
            >
              <label>
                Name
                <input
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  disabled={busy}
                  required
                />
              </label>
              <button
                disabled={
                  busy || name.trim() === workspace.name || !name.trim()
                }
              >
                Save name
              </button>
            </form>
          </section>
          <section className="settings-section">
            <h2>Add collaborators</h2>
            {workspace.owner === username && (
              <form
                className="settings-card"
                onSubmit={async (e) => {
                  e.preventDefault();
                  try {
                    await onAddMember(member.trim());
                    setMember("");
                    setMessage("Collaborator added.");
                    setError("");
                  } catch (e) {
                    setError((e as Error).message);
                  }
                }}
              >
                <div className="collaborator-form">
                  <label>
                    Username
                    <input
                      value={member}
                      onChange={(e) => setMember(e.target.value)}
                      disabled={busy}
                      required
                    />
                  </label>
                  <button className="primary" disabled={busy || !member.trim()}>
                    {busy ? "Adding…" : "Add collaborator"}
                  </button>
                </div>
              </form>
            )}
            {workspace.members.length > 1 && (
              <div className="workspace-access">
                <h3>Workspace access</h3>
                {workspace.members.map((n) => (
                  <div className="access-row" key={n}>
                    <Avatar name={n} />
                    <span>{n}</span>
                    {n === workspace.owner && (
                      <small className="muted">Owner</small>
                    )}
                  </div>
                ))}
              </div>
            )}
          </section>
          <section className="settings-section">
            <h2>Manage projects</h2>
            {workspace.projects.map((p) => (
              <div className="manage-project" key={p.id}>
                <span>{p.name}</span>
                <span className="mono muted">{p.key}</span>
                <button onClick={() => onEditProject(p)} disabled={busy}>
                  Edit
                </button>
              </div>
            ))}
          </section>
        </>
      )}
      <section className="settings-section">
        <h2>Install on iPhone</h2>
        <div className="settings-card">
          <p>
            Open this site in Safari, tap Share, then Add to Home Screen. Open
            Tackle from its icon for the standalone experience.
          </p>
          <p className="muted">
            Drafts stay on this device until you save or cancel. Reconnect to
            commit changes. On an offline reload, reconnect and sign in to
            recover your drafts.
          </p>
        </div>
      </section>
      <button onClick={onCreateWorkspace} disabled={busy}>
        <Icon name="plus" /> Create workspace
      </button>
      {message && (
        <p role="status" className="success">
          {message}
        </p>
      )}
      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}
    </div>
  );
}
