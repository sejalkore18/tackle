import { z } from "zod";
import { maxPictures, pictureId } from "./pictures";

export const statuses = ["Backlog", "InProgress", "InReview", "Done"] as const;
export const priorities = ["Urgent", "High", "Medium", "Low", "None"] as const;
export type Status = (typeof statuses)[number];
export const statusLabels: Record<Status, string> = {
  Backlog: "Backlog",
  InProgress: "In progress",
  InReview: "In review",
  Done: "Done",
};
// Saved project color indexes map to these hues; keep the order stable.
export const colors = [
  "var(--project-violet, #a796ff)",
  "var(--green)",
  "var(--amber)",
  "var(--cyan)",
  "var(--rose)",
  "var(--project-neutral, #cac6d8)",
];
export const recordId = z
  .string()
  .regex(/^[1-9][0-9]{0,18}$/)
  .refine(
    (v) => BigInt(v) <= 9223372036854775807n,
    "Record ID is out of range.",
  );
export const workspaceId = z.string().regex(/^[a-f0-9]{24}$/);
const title = z.string().trim().min(1, "Enter a title.").max(4000);
export const issueInput = z
  .object({
    id: recordId.optional(),
    projectId: recordId,
    title,
    description: z.string().max(1_000_000),
    status: z.enum(statuses),
    priority: z.enum(priorities),
    assignee: z.string().max(256),
    label: z.string().max(256),
    estimate: z.number().int().min(0).max(4294967295),
    cycle: z.string().max(1000),
    starred: z.boolean(),
    subtasks: z
      .array(
        z
          .object({
            text: z.string().trim().min(1).max(4000),
            done: z.boolean(),
          })
          .strict(),
      )
      .max(1000),
  })
  .strict();
export type IssueInput = z.infer<typeof issueInput>;
export interface Picture {
  id: string;
  width: number;
  height: number;
}
export interface Issue extends IssueInput {
  id: string;
  number: string;
  createdAt: number | null;
  completedAt: number | null;
  pictures: Picture[];
}
export const projectInput = z
  .object({
    id: recordId.optional(),
    name: title,
    key: z
      .string()
      .trim()
      .toUpperCase()
      .regex(/^[A-Z0-9]{1,8}$/, "Use 1–8 letters or numbers."),
    description: z.string().max(100_000),
    color: z.number().int().min(0).max(5),
  })
  .strict();
export type ProjectInput = z.infer<typeof projectInput>;
export interface Project extends ProjectInput {
  id: string;
  nextIssue: string;
}
export interface WorkspaceSummary {
  id: string;
  name: string;
}
/** A dated teamspace cycle. Issues reference it by name; dates are YYYY-MM-DD. */
export interface Cycle {
  id: string;
  name: string;
  start: string;
  end: string;
}
export type CycleState = "Upcoming" | "Active" | "Completed";
/** The cycle's state on the viewer's local calendar date; both ends are active. */
export function cycleState(cycle: Cycle, now = new Date()): CycleState {
  const pad = (n: number) => String(n).padStart(2, "0");
  const today = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
  return today < cycle.start
    ? "Upcoming"
    : today > cycle.end
      ? "Completed"
      : "Active";
}
export interface Workspace extends WorkspaceSummary {
  nextRecordId: string;
  revision: string | null;
  owner: string;
  members: string[];
  cycles: Cycle[];
  projects: Project[];
  issues: Issue[];
}
export interface WorkspaceSnapshot extends Workspace {
  loadVersion: string | null;
}
export interface MutationResult extends WorkspaceSnapshot {
  committedRevision?: string | null;
}
export const mutation = z.discriminatedUnion("type", [
  z
    .object({
      type: z.literal("saveIssue"),
      issue: issueInput,
      // Present only when the editor changed pictures: the saved pictures to
      // keep, in order, followed by staged uploads to attach.
      pictures: z
        .object({
          keep: z.array(pictureId).max(maxPictures),
          add: z
            .array(z.object({ upload: z.uuid(), id: pictureId }).strict())
            .max(maxPictures),
        })
        .strict()
        .optional(),
    })
    .strict(),
  z.object({ type: z.literal("deleteIssue"), id: recordId }).strict(),
  z.object({ type: z.literal("saveProject"), project: projectInput }).strict(),
  z
    .object({
      type: z.literal("moveIssue"),
      id: recordId,
      status: z.enum(statuses),
      before: recordId.nullable(),
    })
    .strict(),
  z
    .object({
      type: z.literal("moveProject"),
      id: recordId,
      before: recordId.nullable(),
    })
    .strict(),
  z
    .object({
      type: z.literal("deleteProject"),
      id: recordId,
      confirmation: z.string().max(4000),
    })
    .strict(),
  z.object({ type: z.literal("renameWorkspace"), name: title }).strict(),
  z
    .object({
      type: z.literal("addMember"),
      username: z.string().trim().min(1).max(256),
    })
    .strict(),
  z
    .object({
      type: z.literal("removeMember"),
      username: z.string().trim().min(1).max(256),
    })
    .strict(),
]);
export type Mutation = z.infer<typeof mutation>;
export const mutationRequest = z
  .object({
    account: z.string().min(1).max(256).optional(),
    revision: z.string().nullable(),
    operation: mutation,
    requestId: z.string().uuid(),
  })
  .strict();
export const memberAssignee = (name: string) => (name === "AI" ? "AI " : name);
export const assigneeLabel = (value: string) =>
  value === "AI " ? "AI (member)" : value || "Unassigned";
export const labelColor = (value: string) =>
  ({
    Design: colors[4],
    Bug: colors[4],
    Feature: "var(--accent)",
    Improvement: colors[3],
    Docs: colors[2],
  })[value] ?? "var(--muted)";
export function inToday(issue: Issue, now = new Date()) {
  return (
    issue.status === "InProgress" ||
    issue.status === "InReview" ||
    (issue.status === "Done" &&
      issue.completedAt !== null &&
      new Date(issue.completedAt * 1000).toDateString() === now.toDateString())
  );
}
export function blankIssue(
  projectId: string,
  status: Status = "Backlog",
): IssueInput {
  return {
    projectId,
    title: "",
    description: "",
    status,
    priority: "Medium",
    assignee: "AI",
    label: "",
    estimate: 0,
    cycle: "",
    starred: false,
    subtasks: [],
  };
}
