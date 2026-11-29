"use client";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import {
  activeCount,
  dateLabel,
  dateWindows,
  emptyFilter,
  subtaskFilters,
  validateFilter,
  type DateFilter,
  type IssueFilter,
  type SubtaskFilter,
} from "../lib/filters";
import {
  assigneeLabel,
  memberAssignee,
  priorities,
  statusLabels,
  statuses,
  type Status,
  type Workspace,
} from "../lib/model";
import { Dialog } from "./dialog";
import { Icon, PriorityIcon, StatusIcon } from "./icons";
import { Notice } from "./notice";

export type FilterWorkspace = Pick<
  Workspace,
  "members" | "cycles" | "projects" | "issues"
>;

type Choice<T> = readonly [value: T, text: string];
const statusChoices = statuses.map(
  (status) => [status, statusLabels[status]] as const,
);
const priorityChoices = priorities.map(
  (priority) =>
    [priority, priority === "None" ? "No priority" : priority] as const,
);

function filterSummary(filter: IssueFilter) {
  const count = activeCount(filter);
  return filter.completed.window !== "Any" && count === 1
    ? dateLabel(filter.completed.window)
    : count
      ? `${count} ${count === 1 ? "filter" : "filters"}`
      : "All time";
}

export function ColumnFilterButton({
  status,
  filter,
  workspace,
  username,
  hidden,
  onChange,
}: {
  status: Status;
  filter: IssueFilter;
  workspace: FilterWorkspace;
  username: string;
  hidden: number;
  onChange: (filter: IssueFilter) => void;
}) {
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null);
  const active = activeCount(filter) > 0;
  return (
    <>
      <button
        type="button"
        className={`column-filter${active ? " active" : ""}`}
        aria-label={`${statusLabels[status]} filters: ${filterSummary(filter)}${hidden ? `, ${hidden} hidden` : ""}`}
        aria-haspopup="dialog"
        aria-expanded={!!anchor}
        onClick={(event) => setAnchor(event.currentTarget)}
      >
        <Icon name="filter" size={12} />
        <span>{filterSummary(filter)}</span>
        {hidden > 0 && (
          <span className="column-filter-hidden">· {hidden} hidden</span>
        )}
      </button>
      {anchor && (
        <FilterDialog
          anchor={anchor}
          status={status}
          filter={filter}
          workspace={workspace}
          username={username}
          onApply={(next) => {
            onChange(next);
            setAnchor(null);
          }}
          onClose={() => setAnchor(null)}
        />
      )}
    </>
  );
}

function estimateValue(text: string) {
  const value = text.trim();
  if (!value) return null;
  return /^\+?\d+$/.test(value) && Number(value) <= 4294967295
    ? Number(value)
    : NaN;
}

/** Fields form a draft until Apply. A status identifies a column's filter. */
export function FilterDialog({
  anchor,
  status,
  filter,
  workspace,
  username,
  onApply,
  onClose,
}: {
  anchor: HTMLButtonElement;
  status?: Status;
  filter: IssueFilter;
  workspace: FilterWorkspace;
  username: string;
  onApply: (filter: IssueFilter) => void;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState(filter);
  const [min, setMin] = useState(filter.estimateMin?.toString() ?? "");
  const [max, setMax] = useState(filter.estimateMax?.toString() ?? "");
  const estimateMin = estimateValue(min);
  const estimateMax = estimateValue(max);
  const next = {
    ...draft,
    estimateMin: Number.isNaN(estimateMin) ? null : estimateMin,
    estimateMax: Number.isNaN(estimateMax) ? null : estimateMax,
  };
  const error =
    Number.isNaN(estimateMin) || Number.isNaN(estimateMax)
      ? "Estimate bounds must be positive whole numbers or zero."
      : validateFilter(next);
  const active = activeCount(next);
  const set = (change: Partial<IssueFilter>) =>
    setDraft((previous) => ({ ...previous, ...change }));
  const changed = <T,>(values: T[], value: T) =>
    values.includes(value)
      ? values.filter((item) => item !== value)
      : [...values, value];

  const projectChoices: Choice<string | null>[] = [
    [null, "Any project"],
    ...workspace.projects.map(({ id, name }) => [id, name] as const),
  ];
  if (
    draft.project &&
    !workspace.projects.some((p) => p.id === draft.project)
  ) {
    projectChoices.push([draft.project, `Missing project #${draft.project}`]);
  }
  const cycles = [...workspace.cycles].sort(
    (a, b) =>
      a.start.localeCompare(b.start) ||
      (a.name < b.name ? -1 : Number(a.name > b.name)),
  );

  return (
    <Dialog
      anchor={anchor}
      title={status ? `${statusLabels[status]} filters` : "Advanced filters"}
      description={
        status
          ? "Saved for this column in the current view"
          : "A focused view of your issues"
      }
      titleContext={
        <span className="filter-mark">
          {status ? (
            <StatusIcon status={status} />
          ) : (
            <Icon name="filter" size={14.4} />
          )}
        </span>
      }
      headerActions={
        active > 0 && <kbd className="filter-active">{active} active</kbd>
      }
      closeLabel="Discard filter changes"
      onClose={onClose}
      focusDialogOnOpen
    >
      <form
        className={`filter-form${error ? " filter-invalid" : ""}`}
        onSubmit={(event) => {
          event.preventDefault();
          if (!error) onApply(next);
        }}
      >
        <div className="filter-body">
          <div
            className="filter-fields"
            onScroll={(event) => {
              if (event.target === event.currentTarget)
                event.currentTarget
                  .querySelector<HTMLElement>(":popover-open")
                  ?.hidePopover();
            }}
          >
            <FilterSection label="Workflow" hint="Match any selected option">
              {!status && (
                <WorkflowChoices
                  label="Status"
                  choices={statusChoices}
                  selected={draft.statuses}
                  mark={(value) => <StatusIcon status={value} />}
                  onChange={(value) =>
                    set({ statuses: changed(draft.statuses, value) })
                  }
                />
              )}
              <WorkflowChoices
                label="Priority"
                choices={priorityChoices}
                selected={draft.priorities}
                mark={(value) => (
                  <PriorityIcon priority={value} decorative compact />
                )}
                onChange={(value) =>
                  set({ priorities: changed(draft.priorities, value) })
                }
              />
            </FilterSection>
            <FilterSection label="Dates" hint="Local timezone">
              <div className="filter-pair">
                <DateField
                  label="Created"
                  value={draft.created}
                  onChange={(created) => set({ created })}
                />
                <DateField
                  label="Completed"
                  value={draft.completed}
                  onChange={(completed) => set({ completed })}
                />
              </div>
            </FilterSection>
            <FilterSection label="People & organization">
              <div className="filter-pair">
                <FilterPicker
                  label="Assignee"
                  value={draft.assignee}
                  unsetLabel="Any assignee"
                  choices={stringChoices(
                    "Unassigned",
                    draft.assignee,
                    workspace.issues.map((issue) => issue.assignee),
                    [
                      ...[username, ...workspace.members].map(memberAssignee),
                      "AI",
                    ],
                    assigneeLabel,
                  )}
                  onChange={(assignee) => set({ assignee })}
                />
                <FilterPicker
                  label="Label"
                  value={draft.label}
                  unsetLabel="Any label"
                  choices={stringChoices(
                    "No label",
                    draft.label,
                    workspace.issues.map((issue) => issue.label),
                  )}
                  onChange={(label) => set({ label })}
                />
                <FilterPicker
                  label="Cycle"
                  value={draft.cycle}
                  unsetLabel="Any cycle"
                  choices={stringChoices(
                    "No cycle",
                    draft.cycle,
                    workspace.issues.map((issue) => issue.cycle),
                    cycles.map((cycle) => cycle.name),
                  )}
                  onChange={(cycle) => set({ cycle })}
                />
                <FilterPicker
                  label="Project"
                  value={draft.project}
                  choices={projectChoices}
                  onChange={(project) => set({ project })}
                />
              </div>
            </FilterSection>
            <FilterSection label="Details">
              <div className="filter-pair">
                <FilterPicker
                  label="Starred"
                  value={draft.starred}
                  choices={[
                    [null, "Any"],
                    [true, "Starred"],
                    [false, "Not starred"],
                  ]}
                  onChange={(starred) => set({ starred })}
                />
                <FilterPicker
                  label="Pictures"
                  value={draft.pictures}
                  choices={[
                    [null, "Any"],
                    [true, "Has pictures"],
                    [false, "No pictures"],
                  ]}
                  onChange={(pictures) => set({ pictures })}
                />
                <FilterPicker<SubtaskFilter>
                  label="Subtasks"
                  value={draft.subtasks}
                  inactiveValue="Any"
                  choices={subtaskFilters}
                  onChange={(subtasks) => set({ subtasks })}
                />
                <div className="filter-field">
                  <span
                    className="filter-caption"
                    data-active={
                      next.estimateMin !== null || next.estimateMax !== null
                    }
                  >
                    Estimate
                  </span>
                  <div className="filter-range">
                    <input
                      aria-label="Min estimate"
                      placeholder="Min"
                      inputMode="numeric"
                      value={min}
                      onChange={(event) => setMin(event.target.value)}
                    />
                    <span aria-hidden="true">–</span>
                    <input
                      aria-label="Max estimate"
                      placeholder="Max"
                      inputMode="numeric"
                      value={max}
                      onChange={(event) => setMax(event.target.value)}
                    />
                  </div>
                </div>
              </div>
            </FilterSection>
          </div>
        </div>
        <footer className="filter-footer">
          {error && (
            <Notice tone="error" title="Check your filters" message={error} />
          )}
          <div className="filter-actions">
            <button
              type="button"
              className="filter-clear"
              onClick={() => {
                setDraft(emptyFilter());
                setMin("");
                setMax("");
              }}
            >
              {status ? "Show all" : "Clear"}
            </button>
            <button type="button" className="filter-cancel" onClick={onClose}>
              Cancel
            </button>
            <button className="primary filter-apply" disabled={!!error}>
              Apply
            </button>
          </div>
        </footer>
      </form>
    </Dialog>
  );
}

function stringChoices(
  empty: string,
  selected: string | null,
  values: string[],
  leading: string[] = [],
  display = (value: string) => value,
): Choice<string | null>[] {
  const sorted = [
    ...new Set([...values, selected ?? ""].filter(Boolean)),
  ].sort();
  return [
    [null, "Any"],
    ["", empty],
    ...[...new Set([...leading.filter(Boolean), ...sorted])].map(
      (value) => [value, display(value)] as const,
    ),
  ];
}

function FilterSection({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: ReactNode;
}) {
  const heading = useId();
  const hintDetail =
    label === "Dates"
      ? "Weeks begin Monday. Dated windows exclude unknown dates. Date ranges include both endpoints."
      : "Select multiple statuses or priorities to match any of them. All other conditions must match.";
  return (
    <section className="filter-section" aria-labelledby={heading}>
      <div className="filter-section-heading">
        <h3 id={heading}>{label}</h3>
        {hint && (
          <span className="filter-hint" title={hintDetail}>
            {hint}
          </span>
        )}
      </div>
      {children}
    </section>
  );
}

function WorkflowChoices<T extends string>({
  label,
  choices,
  selected,
  mark,
  onChange,
}: {
  label: string;
  choices: readonly Choice<T>[];
  selected: T[];
  mark: (value: T) => ReactNode;
  onChange: (value: T) => void;
}) {
  const caption = useId();
  return (
    <div
      className="filter-workflow-field"
      role="group"
      aria-labelledby={caption}
    >
      <div
        id={caption}
        className="filter-caption"
        data-active={selected.length > 0}
      >
        {label}
      </div>
      <div className="filter-choices">
        {choices.map(([value, name]) => (
          <button
            key={value}
            type="button"
            className="filter-choice"
            aria-pressed={selected.includes(value)}
            onClick={() => onChange(value)}
          >
            {mark(value)}
            {name}
          </button>
        ))}
      </div>
    </div>
  );
}

function DateField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: DateFilter;
  onChange: (value: DateFilter) => void;
}) {
  return (
    <FilterPicker<DateFilter["window"]>
      label={label}
      value={value.window}
      inactiveValue="Any"
      choices={dateWindows}
      onChange={(window) => onChange({ ...value, window })}
    >
      {value.window === "Custom" &&
        (["from", "through"] as const).map((end) => (
          <input
            key={end}
            autoComplete="off"
            aria-label={`${label} ${end}`}
            placeholder={
              end === "from" ? "From YYYY-MM-DD" : "Through YYYY-MM-DD"
            }
            value={value[end]}
            onChange={(event) =>
              onChange({ ...value, [end]: event.target.value })
            }
          />
        ))}
    </FilterPicker>
  );
}

function FilterPicker<T>({
  label,
  value,
  unsetLabel,
  inactiveValue = null,
  choices,
  onChange,
  children,
}: {
  label: string;
  value: T;
  unsetLabel?: string;
  inactiveValue?: T | null;
  choices: readonly Choice<T>[];
  onChange: (value: T) => void;
  children?: ReactNode;
}) {
  const caption = useId();
  const menuId = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const selected = choices.findIndex(([option]) => option === value);
  const [open, setOpen] = useState(false);
  const [highlighted, setHighlighted] = useState(-1);
  const active = value !== inactiveValue;
  const optionId = (index: number) => `${menuId}-${index}`;
  const choose = (index: number) => {
    onChange(choices[index][0]);
    popup.current?.hidePopover();
    trigger.current?.focus({ preventScroll: true });
  };

  useEffect(() => {
    if (!open) return;
    const place = () => {
      const menu = popup.current;
      const button = trigger.current;
      if (!menu || !button) return;
      const rect = button.getBoundingClientRect();
      const viewport = window.visualViewport;
      const top = (viewport?.offsetTop ?? 0) + 8;
      const bottom =
        (viewport?.offsetTop ?? 0) +
        (viewport?.height ?? window.innerHeight) -
        8;
      const right = document.documentElement.clientWidth - 8;
      const width = Math.min(Math.max(269, rect.width), right - 8);
      const left = rect.left + width <= right ? rect.left : rect.right - width;
      const below = bottom - rect.bottom;
      const above = rect.top - top;
      const upward = Math.min(228, menu.scrollHeight) > below && above > below;
      menu.style.left = `${Math.max(8, left)}px`;
      menu.style.width = `${width}px`;
      menu.style.maxHeight = `min(228px, ${Math.max(0, upward ? above : below)}px)`;
      menu.style.top = `${upward ? rect.top - menu.offsetHeight : rect.bottom}px`;
      menu.style.visibility = "visible";
    };
    place();
    window.addEventListener("resize", place);
    window.visualViewport?.addEventListener("resize", place);
    return () => {
      window.removeEventListener("resize", place);
      window.visualViewport?.removeEventListener("resize", place);
    };
  }, [open]);

  useEffect(() => {
    if (!open || highlighted < 0) return;
    const menu = popup.current;
    const option = menu?.children[highlighted] as HTMLElement | undefined;
    if (!menu || !option) return;
    if (option.offsetTop < menu.scrollTop) menu.scrollTop = option.offsetTop;
    const end = option.offsetTop + option.offsetHeight;
    if (end > menu.scrollTop + menu.clientHeight)
      menu.scrollTop = end - menu.clientHeight;
  }, [highlighted, open]);

  return (
    <div className="filter-field">
      <span id={caption} className="filter-caption" data-active={active}>
        {label}
      </span>
      <button
        ref={trigger}
        type="button"
        className="filter-picker"
        role="combobox"
        aria-labelledby={caption}
        aria-controls={menuId}
        aria-expanded={open}
        aria-activedescendant={
          open && highlighted >= 0 ? optionId(highlighted) : undefined
        }
        data-active={active}
        popoverTarget={menuId}
        onKeyDown={(event) => {
          const menu = popup.current;
          if (!menu) return;
          const shown = menu.matches(":popover-open");
          if (event.key === "Escape" && shown) {
            event.preventDefault();
            menu.hidePopover();
          } else if (event.key === "Tab" && shown) {
            menu.hidePopover();
          } else if (
            ["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)
          ) {
            event.preventDefault();
            if (!shown) {
              menu.showPopover();
              setHighlighted(
                event.key === "Home"
                  ? 0
                  : event.key === "End"
                    ? choices.length - 1
                    : Math.max(0, selected),
              );
            } else {
              setHighlighted((previous) => {
                if (event.key === "Home") return 0;
                if (event.key === "End") return choices.length - 1;
                const delta = event.key === "ArrowDown" ? 1 : -1;
                return Math.max(
                  0,
                  Math.min(choices.length - 1, previous + delta),
                );
              });
            }
          } else if (
            (event.key === "Enter" || event.key === " ") &&
            shown &&
            highlighted >= 0
          ) {
            event.preventDefault();
            choose(highlighted);
          }
        }}
      >
        <span>{(!active && unsetLabel) || choices[selected]?.[1]}</span>
        <Icon name="chevron" size={10} />
      </button>
      <div
        id={menuId}
        ref={popup}
        className="filter-picker-menu"
        role="listbox"
        aria-labelledby={caption}
        popover="auto"
        onBeforeToggle={(event) => {
          if (event.newState === "open") {
            event.currentTarget.style.visibility = "";
            setHighlighted(-1);
          }
        }}
        onToggle={(event) => setOpen(event.newState === "open")}
      >
        {choices.map(([, text], index) => (
          <div
            key={index}
            id={optionId(index)}
            role="option"
            aria-selected={selected === index}
            data-highlighted={highlighted === index}
            title={text}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => choose(index)}
          >
            {text}
          </div>
        ))}
      </div>
      {children}
    </div>
  );
}
