"use client";
import { useState } from "react";
import { api, post } from "../lib/client";
import { Notice } from "./notice";
import { Pwa } from "./pwa";
export function AuthForm({
  onSignedIn,
  appError,
}: {
  onSignedIn: (username: string) => void;
  appError?: string;
}) {
  const [create, setCreate] = useState(false),
    [username, setUsername] = useState(""),
    [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  return (
    <main className="welcome">
      <Pwa editing={false} />
      <div className="welcome-brand">
        <img src="/Tackle-mark.svg" alt="" width="32" height="32" />
        <span>Tackle</span>
      </div>
      <section className="welcome-card">
        <h1>{create ? "Create your account" : "Welcome to Tackle"}</h1>
        <p className="muted">A little less friction. A lot more flow.</p>
        {appError && (
          <Notice tone="error" title="Could not connect" message={appError} />
        )}
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            setBusy(true);
            setError("");
            const secret = password;
            setPassword("");
            try {
              const user = await api<{ username: string }>(
                "/auth",
                post({ username, password: secret, create }),
              );
              onSignedIn(user.username);
            } catch (e) {
              setError((e as Error).message);
            } finally {
              setBusy(false);
            }
          }}
        >
          <label>
            Username
            <input
              autoFocus
              autoComplete="username"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              disabled={busy}
              maxLength={256}
              required
            />
          </label>
          <label>
            Password
            <input
              type="password"
              autoComplete={create ? "new-password" : "current-password"}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              disabled={busy}
              maxLength={1024}
              required
            />
          </label>
          {error && <Notice tone="error" message={error} />}
          <button
            className="primary w-full"
            disabled={busy || !username.trim() || !password.trim()}
          >
            {busy ? "Connecting…" : create ? "Create account" : "Sign in"}
          </button>
        </form>
        <button
          className="text-button auth-switch"
          disabled={busy}
          onClick={() => {
            setCreate(!create);
            setPassword("");
            setError("");
          }}
        >
          {create ? "Back to sign in" : "Create new user"}
        </button>
      </section>
      <p className="welcome-footnote">Your workspace, wherever you work.</p>
    </main>
  );
}
