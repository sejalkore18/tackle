"use client";
import { useEffect, useRef, useState } from "react";
import {
  assigneeLabel,
  colors,
  labelColor,
  statusLabels,
  statuses,
  type Issue,
  type Status,
} from "../lib/model";
import {
  matchesFilter,
  type ColumnFilters,
  type IssueFilter,
} from "../lib/filters";
import { Icon, IdTag, PriorityIcon, StatusIcon } from "./icons";
import { CardMenu, LONG_PRESS_MS, LONG_PRESS_SLOP } from "./card-menu";
import { ColumnFilterButton, type FilterWorkspace } from "./issue-filters";
export function Avatar({ name }: { name: string }) {
  return (
    <span
      className={`avatar ${name ? "" : "unassigned"}`}
      title={assigneeLabel(name)}
    >
      {name ? name[0].toUpperCase() : <Icon name="person" size={12} />}
    </span>
  );
}
export function IssueViews({
  issues,
  workspace,
  username,
  view,
  busy,
  saving,
  onOpen,
  onAdd,
  onMove,
  onStar,
  columnFilters,
  onColumnFilter,
  now,
}: {
  issues: Issue[];
  workspace: FilterWorkspace;
  username: string;
  view: "board" | "list";
  busy: boolean;
  saving: boolean;
  onOpen: (issue: Issue) => void;
  onAdd: (status: Status) => void;
  onMove: (id: string, status: Status, before: string | null) => void;
  /** Toggles an issue's star; used by the touch long-press menu. */
  onStar: (issue: Issue) => void;
  /** View-only filters per status; each changes only its own column. */
  columnFilters: ColumnFilters;
  onColumnFilter: (status: Status, filter: IssueFilter) => void;
  now: Date;
}) {
  const [drag, setDrag] = useState<string | null>(null),
    [over, setOver] = useState<string | null>(null),
    [lane, setLane] = useState(0),
    [menu, setMenu] = useState<{
      issue: Issue;
      anchor: HTMLElement;
      reference: string;
    } | null>(null);
  // A touch that rests on a card opens its menu instead of the issue.
  const press = useRef<{
    x: number;
    y: number;
    timer: number;
    opened: boolean;
  } | null>(null);
  const endPress = () => {
    if (press.current) window.clearTimeout(press.current.timer);
  };
  const board = useRef<HTMLDivElement>(null),
    rail = useRef<HTMLElement>(null);
  const lanes = statuses.map((status) => {
    const all = issues.filter((i) => i.status === status);
    return {
      status,
      all,
      group: all.filter((i) => matchesFilter(columnFilters[status], i, now)),
    };
  });
  /** Scroll offset that puts a lane against the board's left padding. */
  const laneOffset = (column: HTMLElement) =>
    column.offsetLeft -
    parseFloat(getComputedStyle(board.current!).paddingLeft);
  const showLane = (index: number) => {
    const column = board.current?.children[index] as HTMLElement | undefined;
    if (!column) return;
    board.current!.scrollTo({ left: laneOffset(column), behavior: "smooth" });
    setLane(index);
  };
  useEffect(() => {
    rail.current?.children[lane]?.scrollIntoView({
      block: "nearest",
      inline: "nearest",
    });
  }, [lane]);
  return (
    <>
      {view === "board" && (
        <nav className="lane-rail" ref={rail} aria-label="Board lanes">
          {lanes.map(({ status, group }, index) => (
            <button
              key={status}
              type="button"
              aria-current={lane === index || undefined}
              aria-label={`${statusLabels[status]}, ${group.length} ${group.length === 1 ? "issue" : "issues"}`}
              onClick={() => showLane(index)}
            >
              <span className={`column-accent status-${status}`} />
              <StatusIcon status={status} />
              <span>{statusLabels[status]}</span>
              <span className="count mono">{group.length}</span>
            </button>
          ))}
        </nav>
      )}
      <div
        ref={board}
        className={view === "board" ? "board" : "issue-groups"}
        onScroll={(event) => {
          if (event.target !== event.currentTarget) return;
          setMenu(null);
          if (view !== "board") return;
          const left = event.currentTarget.scrollLeft;
          const columns = Array.from(
            event.currentTarget.children,
          ) as HTMLElement[];
          const nearest = columns.reduce(
            (best, column, index) =>
              Math.abs(laneOffset(column) - left) <
              Math.abs(laneOffset(columns[best]) - left)
                ? index
                : best,
            0,
          );
          if (nearest !== lane) setLane(nearest);
        }}
      >
        {lanes.map(({ status, all, group }) => {
          const filterRow = (
            <div className="column-filter-row">
              <ColumnFilterButton
                status={status}
                filter={columnFilters[status]}
                workspace={workspace}
                username={username}
                hidden={all.length - group.length}
                onChange={(filter) => onColumnFilter(status, filter)}
              />
            </div>
          );
          return (
            <section
              key={status}
              className={`${view === "board" ? "board-column" : "issue-group"} ${over === status ? "drag-over" : ""}`}
              onDragOver={(e) => {
                if (drag && !busy) {
                  e.preventDefault();
                  setOver(status);
                }
              }}
              onDragLeave={(e) => {
                if (!e.currentTarget.contains(e.relatedTarget as Node))
                  setOver(null);
              }}
              onDrop={(e) => {
                e.preventDefault();
                if (drag && !busy) {
                  onMove(drag, status, null);
                  setDrag(null);
                  setOver(null);
                }
              }}
            >
              <div className={`column-accent status-${status}`} />
              <header className="group-heading">
                <StatusIcon status={status} />
                <h2>{statusLabels[status]}</h2>
                <span className="count mono">{group.length}</span>
                {/* List groups keep their filter in the (sticky) heading. */}
                {view === "list" && filterRow}
                <button
                  className="icon-button"
                  aria-label={`New issue in ${statusLabels[status]}`}
                  onClick={() => onAdd(status)}
                  disabled={busy}
                >
                  <Icon name="plus" />
                </button>
              </header>
              {view === "board" && filterRow}
              <div className="group-issues">
                {group.map((issue) => {
                  const project = workspace.projects.find(
                      (p) => p.id === issue.projectId,
                    ),
                    done = issue.subtasks.filter((t) => t.done).length,
                    reference = `${project?.key ?? ""}-${issue.number}`;
                  return (
                    <button
                      key={issue.id}
                      className={`${view === "board" ? "issue-card" : "issue-row"} ${drag === issue.id ? "dragging" : ""}${menu?.issue.id === issue.id ? " lifted" : ""}`}
                      disabled={saving}
                      draggable={!busy}
                      onDragStart={(e) => {
                        setDrag(issue.id);
                        e.dataTransfer.effectAllowed = "move";
                        e.dataTransfer.setData("text/plain", issue.id);
                      }}
                      onDragEnd={() => {
                        setDrag(null);
                        setOver(null);
                      }}
                      onDrop={(e) => {
                        if (drag && !busy) {
                          e.preventDefault();
                          e.stopPropagation();
                          onMove(drag, status, issue.id);
                          setDrag(null);
                          setOver(null);
                        }
                      }}
                      onPointerDown={(event) => {
                        if (event.pointerType !== "touch" || busy) return;
                        endPress();
                        const card = event.currentTarget;
                        press.current = {
                          x: event.clientX,
                          y: event.clientY,
                          opened: false,
                          timer: window.setTimeout(() => {
                            if (press.current) press.current.opened = true;
                            navigator.vibrate?.(8);
                            setMenu({ issue, anchor: card, reference });
                          }, LONG_PRESS_MS),
                        };
                      }}
                      onPointerMove={(event) => {
                        const start = press.current;
                        if (
                          start &&
                          Math.hypot(
                            event.clientX - start.x,
                            event.clientY - start.y,
                          ) > LONG_PRESS_SLOP
                        )
                          endPress();
                      }}
                      onPointerUp={endPress}
                      onPointerCancel={endPress}
                      onContextMenu={(event) => {
                        if (press.current) event.preventDefault();
                      }}
                      onClick={(event) => {
                        if (press.current?.opened) {
                          event.preventDefault();
                          press.current = null;
                          return;
                        }
                        press.current = null;
                        onOpen(issue);
                      }}
                    >
                      <span className="card-top">
                        <IdTag
                          className="issue-reference"
                          text={reference}
                          color={project ? colors[project.color] : undefined}
                        />
                        {issue.starred && (
                          <Icon name="star" size={12} className="starred" />
                        )}
                        <span className="card-priority">
                          <PriorityIcon priority={issue.priority} />
                        </span>
                      </span>
                      <span className="card-title">{issue.title}</span>
                      {view === "board" &&
                        (issue.subtasks.length ? (
                          <span
                            className={`subtask-progress${done === issue.subtasks.length ? " complete" : ""}`}
                          >
                            <Icon name="check" size={12} />
                            <span className="mono">
                              {done}/{issue.subtasks.length} subtasks
                            </span>
                            <span className="mini-track">
                              <span
                                style={{
                                  width: `${(done / issue.subtasks.length) * 100}%`,
                                }}
                              />
                            </span>
                          </span>
                        ) : (
                          issue.description && (
                            <span className="card-description">
                              {issue.description.replace(/[#*_`]/g, "")}
                            </span>
                          )
                        ))}
                      <span className="card-footer">
                        {issue.label && (
                          <span
                            className="label-chip"
                            style={{
                              color: labelColor(issue.label),
                              borderColor: `color-mix(in srgb, ${labelColor(issue.label)} 25%, transparent)`,
                              background: `color-mix(in srgb, ${labelColor(issue.label)} 9%, var(--card))`,
                            }}
                          >
                            <span className="label-dot" />
                            {issue.label}
                          </span>
                        )}
                        {issue.estimate > 0 && (
                          <span className="estimate mono">
                            {issue.estimate}{" "}
                            {issue.estimate === 1 ? "pt" : "pts"}
                          </span>
                        )}
                        <Avatar name={issue.assignee} />
                      </span>
                    </button>
                  );
                })}
                {view === "board" ? (
                  <button
                    className="add-in-column"
                    onClick={() => onAdd(status)}
                    disabled={busy}
                  >
                    <Icon name="plus" size={12} /> New issue
                  </button>
                ) : (
                  !group.length && (
                    <p className="issue-group-empty">No issues</p>
                  )
                )}
              </div>
            </section>
          );
        })}
      </div>
      {menu && (
        <CardMenu
          issue={menu.issue}
          anchor={menu.anchor}
          reference={menu.reference}
          onMove={(status) => onMove(menu.issue.id, status, null)}
          onStar={() => onStar(menu.issue)}
          onOpen={() => onOpen(menu.issue)}
          onClose={() => setMenu(null)}
        />
      )}
    </>
  );
}
