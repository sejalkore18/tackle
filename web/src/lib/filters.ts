import { statuses, type Issue, type Status } from "./model";

/** Date windows match native `DateWindow`; dates use the viewer's local calendar. */
export const dateWindows = [
  ["Any", "All time"],
  ["Today", "Today"],
  ["ThisWeek", "This week"],
  ["Last7Days", "Last 7 days"],
  ["Last30Days", "Last 30 days"],
  ["Unknown", "Unknown date"],
  ["Custom", "Date range…"],
] as const;
export type DateWindow = (typeof dateWindows)[number][0];
export interface DateFilter {
  window: DateWindow;
  /** Inclusive YYYY-MM-DD bounds for `Custom`; an empty bound is open-ended. */
  from: string;
  through: string;
}
export const subtaskFilters = [
  ["Any", "Any progress"],
  ["None", "No subtasks"],
  ["Incomplete", "Has incomplete"],
  ["Complete", "All complete"],
] as const;
export type SubtaskFilter = (typeof subtaskFilters)[number][0];
/** View-only predicates; they never change saved issues or their order. */
export interface IssueFilter {
  statuses: Status[];
  priorities: Issue["priority"][];
  assignee: string | null;
  label: string | null;
  cycle: string | null;
  project: string | null;
  starred: boolean | null;
  pictures: boolean | null;
  estimateMin: number | null;
  estimateMax: number | null;
  subtasks: SubtaskFilter;
  created: DateFilter;
  completed: DateFilter;
}
export type ColumnFilters = Record<Status, IssueFilter>;

const anyDate = (): DateFilter => ({ window: "Any", from: "", through: "" });
export const emptyFilter = (): IssueFilter => ({
  statuses: [],
  priorities: [],
  assignee: null,
  label: null,
  cycle: null,
  project: null,
  starred: null,
  pictures: null,
  estimateMin: null,
  estimateMax: null,
  subtasks: "Any",
  created: anyDate(),
  completed: anyDate(),
});
export const emptyColumnFilters = (): ColumnFilters =>
  Object.fromEntries(statuses.map((s) => [s, emptyFilter()])) as ColumnFilters;

export const dateLabel = (window: DateWindow) =>
  dateWindows.find(([w]) => w === window)?.[1] ?? "All time";

const pad = (n: number) => String(n).padStart(2, "0");
const localDay = (d: Date) =>
  `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
/** The local calendar date `days` before `now`'s date, as YYYY-MM-DD. */
const daysBefore = (now: Date, days: number) =>
  localDay(new Date(now.getFullYear(), now.getMonth(), now.getDate() - days));
const isDate = (value: string) => {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!m) return false;
  const d = new Date(+m[1], +m[2] - 1, +m[3]);
  return localDay(d) === value;
};

export function validateDate(filter: DateFilter): string | null {
  if (filter.window !== "Custom") return null;
  if (
    (filter.from && !isDate(filter.from)) ||
    (filter.through && !isDate(filter.through))
  )
    return "Use dates in YYYY-MM-DD format.";
  if (filter.from && filter.through && filter.from > filter.through)
    return "The start date must be on or before the end date.";
  return null;
}

export function validateFilter(filter: IssueFilter): string | null {
  const dates = validateDate(filter.created) ?? validateDate(filter.completed);
  if (dates) return dates;
  if (
    filter.estimateMin !== null &&
    filter.estimateMax !== null &&
    filter.estimateMin > filter.estimateMax
  )
    return "The minimum estimate must not exceed the maximum.";
  return null;
}

/** Whether a saved Unix timestamp (seconds, or null) falls in the window. */
export function matchesDate(
  filter: DateFilter,
  timestamp: number | null,
  now: Date,
): boolean {
  if (filter.window === "Any") return true;
  if (filter.window === "Unknown") return timestamp === null;
  if (timestamp === null) return false;
  const date = localDay(new Date(timestamp * 1000));
  if (filter.window === "Custom")
    return (
      validateDate(filter) === null &&
      (!filter.from || date >= filter.from) &&
      (!filter.through || date <= filter.through)
    );
  const today = localDay(now);
  const start = {
    Today: today,
    ThisWeek: daysBefore(now, (now.getDay() + 6) % 7),
    Last7Days: daysBefore(now, 6),
    Last30Days: daysBefore(now, 29),
  }[filter.window];
  return date >= start && date <= today;
}

export function matchesFilter(
  filter: IssueFilter,
  issue: Issue,
  now: Date,
): boolean {
  return (
    (!filter.statuses.length || filter.statuses.includes(issue.status)) &&
    (!filter.priorities.length || filter.priorities.includes(issue.priority)) &&
    (filter.assignee === null || filter.assignee === issue.assignee) &&
    (filter.label === null || filter.label === issue.label) &&
    (filter.cycle === null || filter.cycle === issue.cycle) &&
    (filter.project === null || filter.project === issue.projectId) &&
    (filter.starred === null || filter.starred === issue.starred) &&
    (filter.pictures === null ||
      filter.pictures === issue.pictures.length > 0) &&
    (filter.estimateMin === null || issue.estimate >= filter.estimateMin) &&
    (filter.estimateMax === null || issue.estimate <= filter.estimateMax) &&
    (filter.subtasks === "Any" ||
      (filter.subtasks === "None"
        ? issue.subtasks.length === 0
        : filter.subtasks === "Incomplete"
          ? issue.subtasks.some((t) => !t.done)
          : issue.subtasks.length > 0 &&
            issue.subtasks.every((t) => t.done))) &&
    matchesDate(filter.created, issue.createdAt, now) &&
    matchesDate(filter.completed, issue.completedAt, now)
  );
}

export function activeCount(filter: IssueFilter): number {
  return [
    filter.statuses.length > 0,
    filter.priorities.length > 0,
    filter.assignee !== null,
    filter.label !== null,
    filter.cycle !== null,
    filter.project !== null,
    filter.starred !== null,
    filter.pictures !== null,
    filter.estimateMin !== null || filter.estimateMax !== null,
    filter.subtasks !== "Any",
    filter.created.window !== "Any",
    filter.completed.window !== "Any",
  ].filter(Boolean).length;
}
