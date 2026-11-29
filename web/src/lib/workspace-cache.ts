import { z } from "zod";
import {
  type WorkspaceSnapshot,
  issueInput,
  projectInput,
  recordId,
  workspaceId,
} from "./model";

// One confirmed snapshot per tab. The caller must verify the session and current
// membership before reading it. Pictures here are descriptors, never PNG bytes.
const key = "tackle:active-workspace:v1";
export const workspaceSnapshot = z.object({
  id: workspaceId,
  nextRecordId: z.string().regex(/^[1-9][0-9]{0,18}$/),
  name: z.string(),
  owner: z.string(),
  members: z.array(z.string()),
  revision: z.string().nullable(),
  loadVersion: z.string().nullable(),
  // Snapshots cached before cycle records existed have none.
  cycles: z
    .array(
      z.object({
        id: recordId,
        name: z.string(),
        start: z.string(),
        end: z.string(),
      }),
    )
    .default([]),
  projects: z.array(
    projectInput.extend({
      id: recordId,
      nextIssue: recordId,
      name: z.string(),
      key: z.string(),
    }),
  ),
  issues: z.array(
    issueInput.extend({
      id: recordId,
      title: z.string(),
      subtasks: z.array(z.object({ text: z.string(), done: z.boolean() })),
      number: recordId,
      createdAt: z.number().nullable(),
      completedAt: z.number().nullable(),
      pictures: z.array(
        z.object({ id: z.string(), width: z.number(), height: z.number() }),
      ),
    }),
  ),
});
export function cachedWorkspace(
  username: string,
  id: string,
): WorkspaceSnapshot | undefined {
  try {
    const raw = sessionStorage.getItem(key);
    if (!raw) return;
    const entry = JSON.parse(raw);
    if (entry.username !== username || entry.workspace?.id !== id) return;
    const result = workspaceSnapshot.safeParse(entry.workspace);
    if (result.success) return result.data;
  } catch {
    /* A fresh authorized read is always available. */
  }
}
export function rememberWorkspace(
  username: string,
  workspace: WorkspaceSnapshot,
) {
  try {
    sessionStorage.setItem(key, JSON.stringify({ username, workspace }));
  } catch {
    /* Tab storage is optional. */
  }
}
export function forgetWorkspace() {
  try {
    sessionStorage.removeItem(key);
  } catch {
    /* Storage may be unavailable. */
  }
}
