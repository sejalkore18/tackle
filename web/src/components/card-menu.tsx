"use client";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { statusLabels, statuses, type Issue, type Status } from "../lib/model";
import { Icon, StatusIcon } from "./icons";

/** How long a touch must rest on a card before its menu opens. */
export const LONG_PRESS_MS = 450;
/** Finger travel that turns a press into a scroll. */
export const LONG_PRESS_SLOP = 10;

const items = (menu: HTMLElement | null) =>
  Array.from(menu?.querySelectorAll<HTMLElement>('[role^="menuitem"]') ?? []);

/** Touch menu for a long-pressed card: move it, star it or open it. */
export function CardMenu({
  issue,
  anchor,
  reference,
  onMove,
  onStar,
  onOpen,
  onClose,
}: {
  issue: Issue;
  anchor: HTMLElement;
  reference: string;
  onMove: (status: Status) => void;
  onStar: () => void;
  onOpen: () => void;
  onClose: () => void;
}) {
  const menu = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<{ left: number; top: number } | null>(
    null,
  );

  // Open below the card when it fits, otherwise above it, inside the viewport.
  useLayoutEffect(() => {
    const element = menu.current;
    if (!element) return;
    const card = anchor.getBoundingClientRect();
    const viewport = window.visualViewport;
    const top = viewport?.offsetTop ?? 0;
    const height = viewport?.height ?? window.innerHeight;
    const width = document.documentElement.clientWidth;
    const below = card.bottom + 6;
    const above = card.top - 6 - element.offsetHeight;
    const lowest = top + height - element.offsetHeight - 8;
    const preferred = below <= lowest || above < top + 8 ? below : above;
    setPlace({
      left: Math.max(
        8,
        Math.min(card.left + 16, width - element.offsetWidth - 8),
      ),
      // Stay inside the visible viewport even if the card is partly hidden.
      top: Math.max(top + 8, Math.min(preferred, lowest)),
    });
  }, [anchor]);

  // The parent passes a fresh callback each render; listeners use the latest.
  const close = useRef(onClose);
  close.current = onClose;

  useEffect(() => {
    const dismiss = (event: PointerEvent) => {
      if (
        !menu.current?.contains(event.target as Node) &&
        !anchor.contains(event.target as Node)
      )
        close.current();
    };
    // Escape closes the menu even before focus has moved into it.
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      close.current();
      anchor.focus({ preventScroll: true });
    };
    const resize = () => close.current();
    document.addEventListener("pointerdown", dismiss);
    document.addEventListener("keydown", escape, true);
    window.addEventListener("resize", resize);
    return () => {
      document.removeEventListener("pointerdown", dismiss);
      document.removeEventListener("keydown", escape, true);
      window.removeEventListener("resize", resize);
    };
  }, [anchor]);

  // Focus only once the menu is placed; hidden elements cannot take focus.
  useEffect(() => {
    if (!place) return;
    const checked = menu.current?.querySelector<HTMLElement>(
      '[aria-checked="true"]',
    );
    (checked ?? items(menu.current)[0])?.focus({ preventScroll: true });
  }, [place]);

  return (
    <div
      ref={menu}
      role="menu"
      aria-label={`Move ${reference}`}
      className="card-menu"
      style={
        place
          ? { left: place.left, top: place.top }
          : { left: 0, top: 0, visibility: "hidden" }
      }
      onKeyDown={(event) => {
        if (["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) {
          event.preventDefault();
          const all = items(menu.current);
          const at = all.indexOf(document.activeElement as HTMLElement);
          const next =
            event.key === "Home"
              ? 0
              : event.key === "End"
                ? all.length - 1
                : (at + (event.key === "ArrowDown" ? 1 : -1) + all.length) %
                  all.length;
          all[next]?.focus();
        }
      }}
    >
      <div className="card-menu-heading" aria-hidden="true">
        Move to
      </div>
      {statuses.map((status) => (
        <button
          key={status}
          type="button"
          role="menuitemradio"
          aria-checked={issue.status === status}
          tabIndex={-1}
          onClick={() => {
            onClose();
            if (issue.status !== status) onMove(status);
          }}
        >
          <StatusIcon status={status} />
          <span>{statusLabels[status]}</span>
          {issue.status === status && (
            <Icon name="check" size={14} className="card-menu-check" />
          )}
        </button>
      ))}
      <div className="card-menu-separator" role="separator" />
      <button
        type="button"
        role="menuitem"
        tabIndex={-1}
        onClick={() => {
          onClose();
          onStar();
        }}
      >
        <Icon name="star" size={16} />
        <span>{issue.starred ? "Unstar" : "Star"}</span>
      </button>
      <button
        type="button"
        role="menuitem"
        tabIndex={-1}
        onClick={() => {
          onClose();
          onOpen();
        }}
      >
        <Icon name="arrow" size={16} />
        <span>Open issue</span>
      </button>
    </div>
  );
}
