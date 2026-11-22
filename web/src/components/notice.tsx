"use client";
import { useState, type ReactNode } from "react";
import { Icon } from "./icons";

type Tone = "error" | "warning" | "info" | "success";

export function ToastViewport({ children }: { children: ReactNode }) {
  return <div className="toast-viewport">{children}</div>;
}

export function Notice({
  tone,
  message,
  title,
  onDismiss,
  children,
}: {
  tone: Tone;
  message: string;
  title?: string;
  onDismiss?: () => void;
  children?: ReactNode;
}) {
  const [copyError, setCopyError] = useState(false);
  const long = message.length > 180 || message.split("\n").length > 2;
  const firstSentence = message.split(/(?<=\.)\s/)[0];
  const summary = long
    ? firstSentence.length <= 170 && !firstSentence.includes("\n")
      ? firstSentence
      : "Open Details for the full message and recovery steps."
    : message;

  return (
    <div
      className={`notice notice-${tone}`}
      role={tone === "error" ? "alert" : "status"}
    >
      <span className="notice-icon" aria-hidden="true">
        <Icon name={tone === "success" ? "check" : "alert"} size={16} />
      </span>
      <div className="notice-content">
        {title && <strong className="notice-title">{title}</strong>}
        <p className="notice-body">{summary}</p>
        {long && (
          <details className="notice-details">
            <summary>Details</summary>
            <div className="notice-detail-content">
              <pre>{message}</pre>
              <button
                type="button"
                onClick={async () => {
                  try {
                    await navigator.clipboard.writeText(message);
                    setCopyError(false);
                  } catch {
                    setCopyError(true);
                  }
                }}
              >
                Copy details
              </button>
              {copyError && (
                <span>
                  Could not copy details. Select the text above to copy it.
                </span>
              )}
            </div>
          </details>
        )}
        {children && <div className="notice-actions">{children}</div>}
      </div>
      {onDismiss && (
        <button
          type="button"
          className="icon-button notice-dismiss"
          aria-label="Dismiss notice"
          onClick={onDismiss}
        >
          <Icon name="close" size={12} />
        </button>
      )}
    </div>
  );
}
