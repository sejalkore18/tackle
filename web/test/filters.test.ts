import assert from "node:assert/strict";
import { test } from "node:test";
import {
  activeCount,
  emptyColumnFilters,
  emptyFilter,
  matchesDate,
  matchesFilter,
  validateFilter,
  type DateFilter,
  type IssueFilter,
} from "../src/lib/filters";
import { blankIssue, type Issue } from "../src/lib/model";

// Monday 2026-11-02 at 00:05 local time, as in native's filter tests.
const now = new Date(2026, 10, 2, 0, 5);
const at = (month: number, day: number, hour = 12, minute = 0) =>
  Math.floor(new Date(2026, month - 1, day, hour, minute).getTime() / 1000);
const window = (w: DateFilter["window"], from = "", through = "") => ({
  window: w,
  from,
  through,
});
const issue = (change: Partial<Issue> = {}): Issue => ({
  ...blankIssue("2"),
  title: "Filtered",
  id: "5",
  number: "1",
  createdAt: null,
  completedAt: null,
  pictures: [],
  ...change,
});

test("rolling windows include the seventh and thirtieth local calendar dates", () => {
  const week = window("Last7Days");
  assert.ok(matchesDate(week, at(10, 27, 0, 0), now));
  assert.ok(!matchesDate(week, at(10, 26, 23, 59), now));
  assert.ok(matchesDate(week, at(11, 2, 0, 1), now));
  assert.ok(!matchesDate(week, at(11, 3, 0, 0), now)); // Future dates stay out.
  const month = window("Last30Days");
  assert.ok(matchesDate(month, at(10, 4, 0, 0), now));
  assert.ok(!matchesDate(month, at(10, 3, 23, 59), now));
});

test("today and this week follow local midnight and Monday-based weeks", () => {
  assert.ok(matchesDate(window("Today"), at(11, 2, 0, 0), now));
  assert.ok(!matchesDate(window("Today"), at(11, 1, 23, 59), now));
  assert.ok(matchesDate(window("ThisWeek"), at(11, 2, 0, 0), now));
  assert.ok(!matchesDate(window("ThisWeek"), at(11, 1, 23, 59), now)); // Sunday.
  const sunday = new Date(2026, 10, 8, 22);
  assert.ok(matchesDate(window("ThisWeek"), at(11, 2, 0, 0), sunday));
  assert.ok(!matchesDate(window("ThisWeek"), at(11, 1, 12), sunday));
});

test("unknown dates match only the Unknown window and All time", () => {
  assert.ok(matchesDate(window("Unknown"), null, now));
  assert.ok(!matchesDate(window("Unknown"), at(11, 2), now));
  assert.ok(matchesDate(window("Any"), null, now));
  for (const w of ["Today", "ThisWeek", "Last7Days", "Custom"] as const)
    assert.ok(!matchesDate(window(w), null, now));
});

test("custom ranges include both end dates, allow open ends, and reject bad input", () => {
  const range = window("Custom", "2026-10-30", "2026-11-01");
  assert.ok(matchesDate(range, at(10, 30, 0, 0), now));
  assert.ok(matchesDate(range, at(11, 1, 23, 59), now));
  assert.ok(!matchesDate(range, at(10, 29, 23, 59), now));
  assert.ok(!matchesDate(range, at(11, 2, 0, 0), now));
  assert.ok(matchesDate(window("Custom", "", "2026-11-01"), at(1, 1), now));
  const reversed = window("Custom", "2026-11-03", "2026-11-01");
  assert.ok(!matchesDate(reversed, at(11, 2), now));
  const invalid = { ...emptyFilter(), created: reversed };
  assert.match(validateFilter(invalid) ?? "", /on or before/);
  invalid.created = window("Custom", "2026-02-30", "");
  assert.match(validateFilter(invalid) ?? "", /YYYY-MM-DD/);
});

test("detail filters combine and never change the issue", () => {
  const subject = issue({
    starred: true,
    estimate: 5,
    createdAt: at(11, 1),
    subtasks: [{ text: "Ship it", done: false }],
  });
  const copy = structuredClone(subject);
  const filter = {
    ...emptyFilter(),
    starred: true,
    pictures: false,
    estimateMin: 3,
    estimateMax: 5,
    subtasks: "Incomplete" as const,
    created: window("Last7Days"),
  };
  assert.ok(matchesFilter(filter, subject, now));
  assert.ok(!matchesFilter({ ...filter, estimateMax: 4 }, subject, now));
  assert.ok(!matchesFilter({ ...filter, subtasks: "Complete" }, subject, now));
  assert.ok(!matchesFilter({ ...filter, subtasks: "None" }, subject, now));
  assert.ok(!matchesFilter({ ...filter, pictures: true }, subject, now));
  assert.ok(matchesFilter(emptyFilter(), subject, now));
  assert.deepEqual(subject, copy);
  assert.match(
    validateFilter({ ...emptyFilter(), estimateMin: 6, estimateMax: 5 }) ?? "",
    /minimum estimate/,
  );
});

test("each column starts without rules", () => {
  for (const filter of Object.values(emptyColumnFilters()))
    assert.deepEqual(filter, emptyFilter());
});

test("workflow choices match any selected option and combine with organization rules", () => {
  const filter: IssueFilter = {
    ...emptyFilter(),
    statuses: ["Backlog", "InReview"],
    priorities: ["Urgent", "High"],
    assignee: "",
    label: "Design",
    cycle: "Sprint 12",
    project: "2",
  };
  const subject = issue({
    status: "InReview",
    priority: "High",
    assignee: "",
    label: "Design",
    cycle: "Sprint 12",
  });
  assert.equal(activeCount(filter), 6);
  assert.ok(matchesFilter(filter, subject, now));
  assert.ok(
    matchesFilter(
      filter,
      { ...subject, status: "Backlog", priority: "Urgent" },
      now,
    ),
  );
  for (const change of [
    { status: "Done" },
    { priority: "Medium" },
    { assignee: "AI" },
    { label: "" },
    { cycle: "Sprint 13" },
    { projectId: "3" },
  ] as const)
    assert.ok(!matchesFilter(filter, { ...subject, ...change }, now));
});
