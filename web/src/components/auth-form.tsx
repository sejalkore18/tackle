"use client";
import { useEffect, useRef, useState } from "react";
import { api, post } from "../lib/client";
import { Icon } from "./icons";
import { Notice, ToastViewport } from "./notice";
import { HomeScreenHelp, Pwa } from "./pwa";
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
      <div className="welcome-brand">
        <span>
          <img src="/Tackle-mark.svg" alt="" width="24" height="24" />
        </span>
        <span>Tackle</span>
      </div>
      <section className="welcome-card" aria-labelledby="auth-heading">
        <h1 id="auth-heading">
          {create ? "Create your account" : "Welcome back"}
        </h1>
        <p className="muted">
          {create
            ? "Create an account to start a workspace."
            : "Sign in to access your workspaces."}
        </p>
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
          <div className="auth-control">
            <label htmlFor="auth-username">Username</label>
            <div className="auth-field">
              <Icon name="person" />
              <input
                id="auth-username"
                name="username"
                ref={usernameInput}
                autoCapitalize="none"
                spellCheck={false}
                autoComplete="username"
                placeholder="Enter your username"
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                disabled={busy}
                maxLength={256}
                required
              />
            </div>
          </div>
          <div className="auth-control">
            <label htmlFor="auth-password">Password</label>
            <div className="auth-field">
              <Icon name="lock" />
              <input
                id="auth-password"
                name="password"
                type={showPassword ? "text" : "password"}
                autoComplete={create ? "new-password" : "current-password"}
                autoCapitalize="none"
                spellCheck={false}
                placeholder="••••••••"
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
                <Icon name={showPassword ? "eye-off" : "eye"} />
                {showPassword ? "Hide" : "Show"}
              </button>
            </div>
          </div>
          {error && <Notice tone="error" message={error} />}
          <button
            type="submit"
            className="primary w-full"
            disabled={busy || !username.trim() || !password.trim()}
          >
            {busy ? "Connecting…" : create ? "Create account" : "Sign in"}
            {!busy && <Icon name="arrow" />}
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
      <HomeScreenHelp disabled={busy} />
      <ToastViewport>
        <Pwa editing={busy} />
        {appError && (
          <Notice tone="error" title="Could not connect" message={appError} />
        )}
      </ToastViewport>
    </main>
  );
}
