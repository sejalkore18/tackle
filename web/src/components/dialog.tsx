"use client";
import { useId, useLayoutEffect, useRef, type ReactNode } from "react";
import { Icon } from "./icons";
export function Dialog({
  title,
  titleContext,
  titleAction,
  titleSupplement,
  description,
  headerActions,
  closeLabel = "Close dialog",
  anchor,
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
  description?: string;
  headerActions?: ReactNode;
  closeLabel?: string;
  anchor?: HTMLElement;
  children: ReactNode;
  onClose: () => void;
  busy?: boolean;
  suspended?: boolean;
  fullScreenOnMobile?: boolean;
  focusDialogOnOpen?: boolean;
}) {
  const titleId = useId();
  const descriptionId = useId();
  const ref = useRef<HTMLDialogElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const startedOnBackdrop = useRef(false);
  useLayoutEffect(() => {
    const dialog = ref.current;
    if (!dialog || suspended) return;
    const viewport = window.visualViewport;
    const placeAtAnchor = () => {
      if (!anchor || !dialog.open) return;
      const rect = anchor.getBoundingClientRect();
      const { offsetWidth: width, offsetHeight: height } = dialog;
      const viewportWidth = document.documentElement.clientWidth;
      const inset = viewportWidth - width <= 16 ? 8 : 0;
      const viewportTop = viewport?.offsetTop ?? 0;
      const top = viewportTop + inset;
      const bottom =
        viewportTop + (viewport?.height ?? window.innerHeight) - inset;
      const right = viewportWidth - inset;
      const [x, y] = [
        [rect.left, rect.bottom],
        [rect.right - width, rect.bottom],
        [rect.left, rect.top - height],
        [rect.right - width, rect.top - height],
      ].find(
        ([x, y]) =>
          x >= inset && x + width <= right && y >= top && y + height <= bottom,
      ) ?? [rect.left, rect.bottom];
      dialog.style.left = `${Math.max(inset, Math.min(x, right - width))}px`;
      dialog.style.top = `${Math.max(top, Math.min(y, bottom - height))}px`;
    };
    // iOS Home Screen apps report a visual viewport (and 100dvh) shorter than
    // the screen by the top safe area even without a keyboard, so there the
    // dialog fills the large viewport unless a text field could have the
    // keyboard open. Only visual viewport events re-evaluate this, so a blur
    // alone never moves the footer under a pending tap while the keyboard is
    // still closing.
    const standalone = window.matchMedia("(display-mode: standalone)").matches;
    const updateViewport = () => {
      if (!viewport || Math.abs(viewport.scale - 1) >= 0.01) {
        dialog.style.removeProperty("--dialog-viewport-height");
        dialog.style.removeProperty("--dialog-viewport-top");
      } else if (standalone && !acceptsText(document.activeElement, dialog)) {
        dialog.style.setProperty("--dialog-viewport-height", "100lvh");
        dialog.style.setProperty("--dialog-viewport-top", "0px");
      } else {
        dialog.style.setProperty(
          "--dialog-viewport-height",
          `${viewport.height}px`,
        );
        dialog.style.setProperty(
          "--dialog-viewport-top",
          `${viewport.offsetTop}px`,
        );
      }
      placeAtAnchor();
    };
    const opener = anchor ?? document.activeElement;
    updateViewport();
    viewport?.addEventListener("resize", updateViewport);
    viewport?.addEventListener("scroll", updateViewport);
    dialog.showModal();
    const observer = anchor ? new ResizeObserver(placeAtAnchor) : null;
    observer?.observe(dialog);
    if (anchor) {
      observer?.observe(anchor);
      window.addEventListener("resize", placeAtAnchor);
      placeAtAnchor();
    }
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
      window.removeEventListener("resize", placeAtAnchor);
      observer?.disconnect();
      dialog.close();
      if (
        (anchor || document.activeElement === document.body) &&
        opener instanceof HTMLElement &&
        opener.isConnected
      ) {
        opener.focus({ preventScroll: true });
      }
    };
  }, [anchor, focusDialogOnOpen, suspended]);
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
      aria-describedby={description ? descriptionId : undefined}
      className={`dialog${fullScreenOnMobile ? " dialog-editor" : ""}${anchor ? " dialog-anchored" : ""}`}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) onClose();
      }}
      onPointerDown={(e) => {
        startedOnBackdrop.current =
          isBackdrop(e.target, e.clientX, e.clientY) &&
          !ref.current?.querySelector(":popover-open");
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
            {description && <p id={descriptionId}>{description}</p>}
            {titleAction}
          </div>
          {titleSupplement}
        </div>
        <div className="dialog-header-actions">
          {headerActions}
          {fullScreenOnMobile && (
            <kbd className="dialog-close-hint">Esc to close</kbd>
          )}
          <button
            type="button"
            aria-label={closeLabel}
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

const nonTextInputs = new Set([
  "button",
  "checkbox",
  "color",
  "file",
  "hidden",
  "image",
  "radio",
  "range",
  "reset",
  "submit",
]);

/** Whether focus is on a field inside the dialog that opens a text keyboard. */
function acceptsText(element: Element | null, dialog: HTMLDialogElement) {
  if (!(element instanceof HTMLElement) || !dialog.contains(element))
    return false;
  if (element instanceof HTMLTextAreaElement) return !element.readOnly;
  if (element instanceof HTMLInputElement)
    return !element.readOnly && !nonTextInputs.has(element.type);
  return element.isContentEditable;
}
