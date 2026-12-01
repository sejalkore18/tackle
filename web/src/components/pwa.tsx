"use client";
import { useEffect, useEffectEvent, useRef, useState } from "react";
import { Dialog } from "./dialog";
import { Icon } from "./icons";
import { Notice } from "./notice";

export function useHomeScreen() {
  const [mode, setMode] = useState<"installed" | "apple-mobile" | null>(null);
  useEffect(() => {
    const apple = navigator as Navigator & { standalone?: boolean };
    const standalone = window.matchMedia("(display-mode: standalone)");
    const update = () => {
      const mobile =
        typeof apple.standalone === "boolean" ||
        /iPhone|iPad|iPod/.test(apple.userAgent);
      setMode(
        standalone.matches || apple.standalone
          ? "installed"
          : mobile
            ? "apple-mobile"
            : null,
      );
    };
    update();
    standalone.addEventListener("change", update);
    return () => standalone.removeEventListener("change", update);
  }, []);
  return mode;
}

/**
 * Publishes how much of the layout viewport the on-screen keyboard covers as
 * `--keyboard-inset`, so bottom safe-area padding is only dropped under the
 * keyboard. iOS Home Screen apps report 100lvh taller than the layout
 * viewport, so CSS alone cannot tell.
 */
export function useKeyboardInset() {
  useEffect(() => {
    const viewport = window.visualViewport;
    if (!viewport) return;
    const root = document.documentElement;
    const update = () => {
      if (Math.abs(viewport.scale - 1) < 0.01)
        root.style.setProperty(
          "--keyboard-inset",
          `${Math.max(0, window.innerHeight - viewport.height - viewport.offsetTop)}px`,
        );
      else root.style.removeProperty("--keyboard-inset");
    };
    update();
    viewport.addEventListener("resize", update);
    viewport.addEventListener("scroll", update);
    return () => {
      viewport.removeEventListener("resize", update);
      viewport.removeEventListener("scroll", update);
      root.style.removeProperty("--keyboard-inset");
    };
  }, []);
}

export function HomeScreenInstructions() {
  return (
    <ol>
      <li>
        Open Tackle in Safari and tap <strong>Share</strong>.
      </li>
      <li>
        Tap <strong>Add to Home Screen</strong>.
      </li>
      <li>
        Turn on <strong>Open as Web App</strong> if shown, then tap{" "}
        <strong>Add</strong>.
      </li>
      <li>Open Tackle from its Home Screen icon.</li>
    </ol>
  );
}

export function HomeScreenHelp({ disabled }: { disabled: boolean }) {
  const mode = useHomeScreen();
  const [open, setOpen] = useState(false);
  if (mode !== "apple-mobile") return null;
  return (
    <>
      <button
        type="button"
        className="text-button welcome-install"
        disabled={disabled}
        onClick={() => setOpen(true)}
      >
        Add to Home Screen
      </button>
      {open && (
        <Dialog
          title="Install on iPhone or iPad"
          onClose={() => setOpen(false)}
        >
          <div className="simple-form-body settings-install">
            <HomeScreenInstructions />
          </div>
        </Dialog>
      )}
    </>
  );
}

export function Pwa({ editing }: { editing: boolean }) {
  const [waiting, setWaiting] = useState<ServiceWorker | null>(null),
    [online, setOnline] = useState(true),
    // "Later" hides this worker's notice; a newer update shows it again.
    [postponed, setPostponed] = useState<ServiceWorker | null>(null),
    [updating, setUpdating] = useState(false);
  const activating = useRef(false);
  // A new waiting worker starts a fresh notice, even after a stalled update.
  useEffect(() => setUpdating(false), [waiting]);
  const finishRequestedUpdate = useEffectEvent(() => {
    const requested = activating.current;
    activating.current = false;
    if (requested && !editing) window.location.reload();
  });
  useEffect(() => {
    let active = true;
    let registration: ServiceWorkerRegistration | undefined;
    let installing: ServiceWorker | null = null;
    const workers =
      "serviceWorker" in navigator ? navigator.serviceWorker : null;
    const showWaiting = () =>
      setWaiting(workers?.controller ? (registration?.waiting ?? null) : null);
    const watchInstall = () => {
      installing?.removeEventListener("statechange", showWaiting);
      installing = registration?.installing ?? null;
      installing?.addEventListener("statechange", showWaiting);
      showWaiting();
    };
    const controllerChanged = () => {
      // A worker activated by another window must not reload an open editor.
      showWaiting();
      finishRequestedUpdate();
    };
    const checkForUpdate = () => {
      setOnline(navigator.onLine);
      if (!navigator.onLine || document.visibilityState !== "visible") return;
      showWaiting();
      void registration?.update().catch(() => {
        /* Keep the current worker when the update server is unreachable. */
      });
    };
    setOnline(navigator.onLine);
    window.addEventListener("online", checkForUpdate);
    window.addEventListener("offline", checkForUpdate);
    document.addEventListener("visibilitychange", checkForUpdate);
    if (workers && process.env.NODE_ENV === "production") {
      workers.addEventListener("controllerchange", controllerChanged);
      void workers
        .register("/sw.js", { updateViaCache: "none" })
        .then((reg) => {
          if (!active) return;
          registration = reg;
          registration.addEventListener("updatefound", watchInstall);
          watchInstall();
        })
        .catch(() => {
          /* The app remains usable when registration is unavailable. */
        });
    }
    return () => {
      active = false;
      window.removeEventListener("online", checkForUpdate);
      window.removeEventListener("offline", checkForUpdate);
      document.removeEventListener("visibilitychange", checkForUpdate);
      workers?.removeEventListener("controllerchange", controllerChanged);
      registration?.removeEventListener("updatefound", watchInstall);
      installing?.removeEventListener("statechange", showWaiting);
    };
  }, []);
  return (
    <>
      {!online && (
        <Notice
          tone="warning"
          title="You’re offline"
          message="Changes sync when you reconnect."
        />
      )}
      {waiting && waiting !== postponed && (
        <UpdateNotice
          editing={editing}
          online={online}
          updating={updating}
          onLater={() => setPostponed(waiting)}
          onUpdate={() => {
            activating.current = true;
            setUpdating(true);
            waiting.postMessage({ type: "ACTIVATE" });
          }}
        />
      )}
    </>
  );
}

/** Tackle's update toast: a raised card lit by a violet stroke, or amber offline. */
function UpdateNotice({
  editing,
  online,
  updating,
  onLater,
  onUpdate,
}: {
  editing: boolean;
  online: boolean;
  updating: boolean;
  onLater: () => void;
  onUpdate: () => void;
}) {
  const body = updating
    ? "Reloading with the latest version."
    : editing
      ? "Finish your current changes to update."
      : online
        ? "Install the latest version of Tackle when you’re ready."
        : "Reconnect to install it. Changes sync when you’re back online.";
  return (
    <section
      className={`update-notice${online ? "" : " update-notice-offline"}`}
      role="status"
      aria-label="Update"
    >
      <span className="update-notice-stroke" aria-hidden="true" />
      <div className="update-notice-row">
        <span className="update-notice-icon" aria-hidden="true">
          {updating ? (
            <svg className="spin" viewBox="0 0 16 16" width="16" height="16">
              <circle cx="8" cy="8" r="6" fill="none" strokeWidth="1.6" />
              <path d="M8 2a6 6 0 0 1 6 6" fill="none" strokeWidth="1.6" />
            </svg>
          ) : (
            <Icon name="upload" size={16} />
          )}
        </span>
        <div className="update-notice-text">
          <strong>
            {updating ? "Updating Tackle…" : "An update is ready"}
          </strong>
          <p>{body}</p>
        </div>
      </div>
      {!updating && (
        <div className="update-notice-actions">
          {editing && (
            <span className="update-notice-hint">
              <Icon name="compose" size={12} />
              Waiting for your draft
            </span>
          )}
          <button
            type="button"
            className="update-notice-later"
            onClick={onLater}
          >
            Later
          </button>
          <button
            type="button"
            className="primary"
            disabled={editing || !online}
            onClick={onUpdate}
          >
            Update now
          </button>
        </div>
      )}
    </section>
  );
}
