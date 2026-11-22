import { z } from "zod";
import { mutation, type WorkspaceSnapshot } from "./model";
import { optimisticWorkspace } from "./optimistic-workspace";
import { workspaceSnapshot } from "./workspace-cache";

const outbox = z.object({
  base: workspaceSnapshot,
  changes: z
    .array(
      z.object({
        operation: mutation,
        requestId: z.uuid(),
        time: z.number(),
      }),
    )
    .nonempty(),
});

export type Outbox = z.infer<typeof outbox>;
const key = (account: string, id: string) =>
  `tackle:pending:${encodeURIComponent(account)}:${id}`;

export function readOutbox(account: string, id: string): Outbox | null {
  const saved = sessionStorage.getItem(key(account, id));
  if (!saved) return null;
  const result = outbox.safeParse(JSON.parse(saved));
  if (!result.success || result.data.base.id !== id)
    throw new Error(
      "The queued browser changes could not be read. Their recovery copy was preserved.",
    );
  return result.data;
}

export function saveOutbox(account: string, value: Outbox) {
  sessionStorage.setItem(key(account, value.base.id), JSON.stringify(value));
}

export function clearOutbox(account: string, id: string) {
  sessionStorage.removeItem(key(account, id));
}

export function purgeUnavailableOutboxes(account: string, ids: string[]) {
  const prefix = key(account, "");
  const available = new Set(ids);
  for (const name of Object.keys(sessionStorage)) {
    if (name.startsWith(prefix) && !available.has(name.slice(prefix.length)))
      sessionStorage.removeItem(name);
  }
}

export function pendingWorkspace({ base, changes }: Outbox): WorkspaceSnapshot {
  return changes.reduce(
    (workspace, { operation, time }) => ({
      ...optimisticWorkspace(workspace, operation, time),
      loadVersion: workspace.loadVersion,
    }),
    base,
  );
}
