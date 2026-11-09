"use client";
import { useEffect, useState } from "react";
export function Pwa({ editing }: { editing: boolean }) {
  const [waiting, setWaiting] = useState<ServiceWorker | null>(null),
    [online, setOnline] = useState(true);
  useEffect(() => {
    const changed = () => setOnline(navigator.onLine);
    changed();
    window.addEventListener("online", changed);
    window.addEventListener("offline", changed);
    if ("serviceWorker" in navigator && process.env.NODE_ENV === "production") {
      void navigator.serviceWorker
        .register("/sw.js")
        .then((reg) => {
          if (reg.waiting) setWaiting(reg.waiting);
          reg.addEventListener("updatefound", () => {
            const worker = reg.installing;
            worker?.addEventListener("statechange", () => {
              if (
                worker.state === "installed" &&
                navigator.serviceWorker.controller
              )
                setWaiting(worker);
            });
          });
        })
        .catch(() => {
          /* The app remains usable without installation support. */
        });
    }
    return () => {
      window.removeEventListener("online", changed);
      window.removeEventListener("offline", changed);
    };
  }, []);
  return (
    <>
      {!online && (
        <div className="connection-banner" role="status">
          Offline · You can keep editing. Reconnect to save.
        </div>
      )}
      {waiting && (
        <div className="update-banner" role="status">
          An update is ready.{" "}
          {editing ? (
            "Finish editing to update."
          ) : (
            <button
              onClick={() => {
                navigator.serviceWorker.addEventListener(
                  "controllerchange",
                  () => location.reload(),
                  { once: true },
                );
                waiting.postMessage({ type: "ACTIVATE" });
              }}
            >
              Update now
            </button>
          )}
        </div>
      )}
    </>
  );
}
