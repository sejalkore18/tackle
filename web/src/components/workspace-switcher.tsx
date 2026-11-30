"use client";
import { useEffect, useId, useRef, useState, type CSSProperties } from "react";
import type { WorkspaceSummary } from "../lib/model";
import { Icon } from "./icons";

/** Monogram colours, in the native app's category order. */
const COLORS = [
  "var(--accent)",
  "var(--green)",
  "var(--amber)",
  "var(--cyan)",
  "var(--rose)",
  "var(--muted)",
];

const tone = (index: number) =>
  ({
    "--workspace-color": COLORS[Math.max(index, 0) % COLORS.length],
  }) as CSSProperties;

const initial = (name: string) => name.trim()[0]?.toUpperCase() ?? "W";

const menuItems = (menu: HTMLElement | null) =>
  Array.from(menu?.querySelectorAll<HTMLElement>('[role^="menuitem"]') ?? []);

const countLabel = (count: number) =>
  `${count} ${count === 1 ? "project" : "projects"}`;

/** Sidebar control that names the open workspace and opens a menu to switch or create one. */
export function WorkspaceSwitcher({
  workspaces,
  currentId,
  projectCount,
  disabled,
  onSelect,
  onCreate,
}: {
  workspaces: WorkspaceSummary[];
  currentId: string | null;
  /** Projects in the open workspace; null while it is not loaded. */
  projectCount: number | null;
  disabled: boolean;
  onSelect: (id: string) => void;
  onCreate: () => void;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const menuId = useId();
  const index = workspaces.findIndex((w) => w.id === currentId);
  const current = index >= 0 ? workspaces[index] : undefined;
  const name = current?.name ?? "Choose workspace";

  useEffect(() => {
    if (!open) return;
    const dismiss = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", dismiss);
    const checked = menu.current?.querySelector<HTMLElement>(
      '[aria-checked="true"]',
    );
    (checked ?? menuItems(menu.current)[0])?.focus();
    return () => document.removeEventListener("pointerdown", dismiss);
  }, [open]);

  useEffect(() => {
    if (disabled) setOpen(false);
  }, [disabled]);

  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) trigger.current?.focus();
  };

  const moveFocus = (key: string) => {
    const all = menuItems(menu.current);
    const at = all.indexOf(document.activeElement as HTMLElement);
    const next =
      key === "Home"
        ? 0
        : key === "End"
          ? all.length - 1
          : (at + (key === "ArrowDown" ? 1 : -1) + all.length) % all.length;
    all[next]?.focus();
  };

  return (
    <div className="workspace-picker" ref={root}>
      <button
        ref={trigger}
        type="button"
        className="workspace-trigger"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        aria-label={`Switch workspace: ${name}`}
        title="Switch workspace"
        disabled={disabled}
        onClick={() => setOpen((shown) => !shown)}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown" || event.key === "ArrowUp") {
            event.preventDefault();
            setOpen(true);
          }
        }}
      >
        <span className="workspace-avatar" style={tone(index)}>
          {current ? initial(current.name) : "T"}
        </span>
        <span className="workspace-label">
          <span className="workspace-name">{name}</span>
          {current && projectCount !== null && (
            <small>{countLabel(projectCount)}</small>
          )}
        </span>
        <Icon name="selector" size={14} className="workspace-selector" />
      </button>
      {open && (
        <div
          ref={menu}
          id={menuId}
          role="menu"
          aria-label="Workspaces"
          className="workspace-menu"
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              close(true);
            } else if (event.key === "Tab") {
              close(false);
            } else if (
              ["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)
            ) {
              event.preventDefault();
              moveFocus(event.key);
            }
          }}
        >
          <div className="workspace-menu-heading" aria-hidden="true">
            Your workspaces
          </div>
          <div className="workspace-choices">
            {workspaces.map((w, i) => {
              const selected = w.id === currentId;
              return (
                <button
                  key={w.id}
                  type="button"
                  role="menuitemradio"
                  aria-checked={selected}
                  tabIndex={-1}
                  className="workspace-choice"
                  aria-label={w.name}
                  title={w.name}
                  onClick={() => {
                    close(true);
                    if (!selected) onSelect(w.id);
                  }}
                >
                  <span className="workspace-avatar" style={tone(i)}>
                    {initial(w.name)}
                  </span>
                  <span className="workspace-label">
                    <span className="workspace-name">{w.name}</span>
                    {selected && projectCount !== null && (
                      <small>{countLabel(projectCount)}</small>
                    )}
                  </span>
                  {selected && (
                    <Icon name="check" size={14} className="workspace-check" />
                  )}
                </button>
              );
            })}
          </div>
          <div className="workspace-menu-separator" role="separator" />
          <button
            type="button"
            role="menuitem"
            tabIndex={-1}
            className="workspace-create"
            onClick={() => {
              close(false);
              onCreate();
            }}
          >
            <span className="workspace-create-icon">
              <Icon name="plus" size={12} />
            </span>
            Create workspace
          </button>
        </div>
      )}
    </div>
  );
}
