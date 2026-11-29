"use client";
import { useId, useLayoutEffect, useRef, type ReactNode } from "react";
import { Icon } from "./icons";
export function Dialog({
  title,
  titleContext,
  titleAction,
  titleSupplement,
  children,
  onClose,
  busy = false,
  suspended = false,
  fullScreenOnMobile = false,
  focusDialogOnOpen = false,
}: {
  title: string;
  titleContext?: ReactNode;
  titleAction?: ReactNode;
  titleSupplement?: ReactNode;
  children: ReactNode;
  onClose: () => void;
  busy?: boolean;
  suspended?: boolean;
  fullScreenOnMobile?: boolean;
  focusDialogOnOpen?: boolean;
}) {
  const titleId = useId();
  const ref = useRef<HTMLDialogElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const startedOnBackdrop = useRef(false);
  useLayoutEffect(() => {
    const dialog = ref.current;
    if (!dialog || suspended) return;
    const viewport = window.visualViewport;
    const updateViewport = () => {
      if (viewport && Math.abs(viewport.scale - 1) < 0.01) {
        dialog.style.setProperty(
          "--dialog-viewport-height",
          `${viewport.height}px`,
        );
        dialog.style.setProperty(
          "--dialog-viewport-top",
          `${viewport.offsetTop}px`,
        );
      } else {
        dialog.style.removeProperty("--dialog-viewport-height");
        dialog.style.removeProperty("--dialog-viewport-top");
      }
    };
    const opener = document.activeElement;
    updateViewport();
    viewport?.addEventListener("resize", updateViewport);
    viewport?.addEventListener("scroll", updateViewport);
    dialog.showModal();
    const touch = window.matchMedia(
      "(max-width: 900px) and (pointer: coarse)",
    ).matches;
    const firstField = touch
      ? null
      : dialog.querySelector<HTMLElement>(
          "[data-dialog-autofocus]:not(:disabled)",
        );
    const initialFocus = focusDialogOnOpen
      ? dialog
      : (firstField ?? heading.current);
    initialFocus?.focus({ preventScroll: true });
    return () => {
      viewport?.removeEventListener("resize", updateViewport);
      viewport?.removeEventListener("scroll", updateViewport);
      dialog.close();
      if (
        document.activeElement === document.body &&
        opener instanceof HTMLElement &&
        opener.isConnected
      ) {
        opener.focus({ preventScroll: true });
      }
    };
  }, [focusDialogOnOpen, suspended]);
  const isBackdrop = (target: EventTarget, x: number, y: number) => {
    const dialog = ref.current;
    if (!dialog || target !== dialog) return false;
    const bounds = dialog.getBoundingClientRect();
    return (
      x < bounds.left || x > bounds.right || y < bounds.top || y > bounds.bottom
    );
  };
  return (
    <dialog
      ref={ref}
      aria-labelledby={titleId}
      className={fullScreenOnMobile ? "dialog dialog-editor" : "dialog"}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) onClose();
      }}
      onPointerDown={(e) => {
        startedOnBackdrop.current = isBackdrop(e.target, e.clientX, e.clientY);
      }}
      onClick={(e) => {
        if (
          startedOnBackdrop.current &&
          isBackdrop(e.target, e.clientX, e.clientY) &&
          !busy
        )
          onClose();
        startedOnBackdrop.current = false;
      }}
    >
      <header className="dialog-header">
        <div className="dialog-heading">
          {titleContext}
          <div
            className={fullScreenOnMobile ? "dialog-title-badge" : undefined}
          >
            <h2
              id={titleId}
              ref={heading}
              tabIndex={focusDialogOnOpen ? undefined : -1}
            >
              {title}
            </h2>
            {titleAction}
          </div>
          {titleSupplement}
        </div>
        <div className="dialog-header-actions">
          {fullScreenOnMobile && (
            <kbd className="dialog-close-hint">Esc to close</kbd>
          )}
          <button
            type="button"
            aria-label="Close dialog"
            className="icon-button"
            onClick={onClose}
            disabled={busy}
          >
            <Icon name="close" />
          </button>
        </div>
      </header>
      {children}
    </dialog>
  );
}
