"use client";
import { useEffect, useRef, useState } from "react";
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
  const [showPassword, setShowPassword] = useState(false);
  const usernameInput = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (matchMedia("(pointer: fine)").matches)
      usernameInput.current?.focus({ preventScroll: true });
  }, []);
  return (
    <main className="welcome">
      <Pwa editing={false} />
      <div className="welcome-brand">
        <span>
          <img src="/Tackle-mark.svg" alt="" width="24" height="24" />
        </span>
        <span>Tackle</span>
      </div>
      <section className="welcome-card">
        <h1>{create ? "Create your account" : "Welcome back"}</h1>
        <p className="muted">
          {create
            ? "Create an account to start a workspace."
            : "Sign in to access your workspaces."}
        </p>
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
              ref={usernameInput}
              autoCapitalize="none"
              spellCheck={false}
              autoComplete="username"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              disabled={busy}
              maxLength={256}
              required
            />
          </label>
          <div className="auth-password">
            <label htmlFor="auth-password">Password</label>
            <div className="auth-password-field">
              <input
                id="auth-password"
                type={showPassword ? "text" : "password"}
                autoComplete={create ? "new-password" : "current-password"}
                autoCapitalize="none"
                spellCheck={false}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                disabled={busy}
                maxLength={1024}
                required
              />
              <button
                type="button"
                className="text-button"
                aria-controls="auth-password"
                aria-label={showPassword ? "Hide password" : "Show password"}
                disabled={busy}
                onClick={() => setShowPassword(!showPassword)}
              >
                {showPassword ? "Hide" : "Show"}
              </button>
            </div>
          </div>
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
            setShowPassword(false);
            setError("");
          }}
        >
          {create ? "Back to sign in" : "Create new user"}
        </button>
      </section>
    </main>
  );
}
