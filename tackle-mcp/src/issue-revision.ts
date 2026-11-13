import { createHash } from "node:crypto";

// Opaque, bounded read tokens carry field fingerprints, never description/image
// contents. They work across connector instances without server-side read caches.
const prefix = "issue-v1:";
const editable = ["title", "description", "status", "priority", "assignee", "label",
  "estimate", "cycle", "starred", "subtasks"] as const;
type Fields = Partial<Record<typeof editable[number], unknown>>;
const digest = (value: unknown) => createHash("sha256").update(JSON.stringify(value, (_key, item) => item && typeof item === "object" && !Array.isArray(item)
  ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a.localeCompare(b))) : item) ?? "null").digest("hex");

export function issueRevision(workspaceId: string, issueId: string, revision: string | null, fields: Fields) {
  return prefix + Buffer.from(JSON.stringify({ workspaceId, issueId, revision,
    fields: Object.fromEntries(editable.map((key) => [key, digest(fields[key])])),
  })).toString("base64url");
}

export class EditConflict extends Error {
  constructor(fields: string) {
    super(`409 Conflict: ${fields}. Fetch the issue again and merge the conflicting fields; no changes were saved.`);
  }
}

export function mergeIssueChanges<T extends Fields>(workspaceId: string, issueId: string,
  revision: string | null, actualRevision: string | null, current: Fields, changes: T): T {
  if (!revision?.startsWith(prefix)) {
    // Older callers can still pass the workspace revision, with its strict guard.
    if (revision !== actualRevision) throw new EditConflict("The workspace changed since the issue was fetched");
    return changes;
  }
  let token: { workspaceId: string; issueId: string; fields: Record<string, string> };
  try {
    if (revision.length > 4096) throw new Error();
    token = JSON.parse(Buffer.from(revision.slice(prefix.length), "base64url").toString());
    if (token.workspaceId !== workspaceId || token.issueId !== issueId ||
        !editable.every((key) => typeof token.fields?.[key] === "string" && /^[a-f0-9]{64}$/.test(token.fields[key]))) {
      throw new Error();
    }
  } catch {
    throw new EditConflict("The issue revision token is invalid or belongs to another issue");
  }
  const merged = { ...changes };
  const conflicts = [];
  for (const key of editable) {
    if (changes[key] === undefined) continue;
    // Sending an unchanged field is not an instruction to undo somebody else's edit.
    if (digest(changes[key]) === token.fields[key]) {
      delete merged[key];
    } else if (digest(current[key]) !== token.fields[key] && digest(changes[key]) !== digest(current[key])) {
      conflicts.push(key);
    }
  }
  if (conflicts.length) throw new EditConflict(`Concurrent edits to ${conflicts.join(", ")}`);
  return merged;
}
