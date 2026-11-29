import type { Document } from "mongodb";
import { integer, restore, type Records } from "./records";

// Record IDs are u64 values that can exceed Number.MAX_SAFE_INTEGER, so the
// encoder writes them from their decimal text instead of a JS number.
class Digits {
  constructor(readonly text: string) {}
}
const digits = (value: unknown) => new Digits(integer(value).toString());
function encode(value: unknown, indent = ""): string {
  if (value instanceof Digits) return value.text;
  if (Array.isArray(value)) {
    if (!value.length) return "[]";
    const inner = `${indent}  `;
    return `[\n${value.map((v) => inner + encode(v, inner)).join(",\n")}\n${indent}]`;
  }
  if (value && typeof value === "object") {
    const entries = Object.entries(value).filter(([, v]) => v !== undefined);
    if (!entries.length) return "{}";
    const inner = `${indent}  `;
    return `{\n${entries
      .map(([k, v]) => `${inner}${JSON.stringify(k)}: ${encode(v, inner)}`)
      .join(",\n")}\n${indent}}`;
  }
  return JSON.stringify(value);
}

/**
 * Serialize a confirmed MongoDB workspace as native `workspace.json`, the format
 * native backups use. Every record and picture is validated first; optional
 * fields follow native `skip_serializing_if` rules so older formats stay valid.
 */
export function nativeBackup(id: string, records: Records): string {
  const workspace = restore(id, records, "full");
  const m = records.metadata;
  const projects = new Map(records.projects.map((p) => [p._id, p]));
  const issues = new Map(records.issues.map((i) => [i._id, i]));
  const pictures = new Map(records.pictures.map((p) => [p._id, p]));
  const cycles: Document[] = Array.isArray(m.cycles) ? m.cycles : [];
  return `${encode({
    version: digits(m.format_version),
    next_id: new Digits(workspace.nextRecordId),
    teamspaces: [
      {
        id: digits(m.local_id),
        name: workspace.name,
        cycles: cycles.length
          ? cycles.map((c) => ({
              id: digits(c.id),
              name: c.name,
              start: c.start,
              end: c.end,
            }))
          : undefined,
      },
    ],
    projects: workspace.projects.map((p) => {
      const saved = projects.get(p.id)!;
      return {
        id: new Digits(p.id),
        teamspace_id: digits(saved.teamspace_id),
        name: p.name,
        key: p.key,
        description: p.description,
        color: digits(saved.color),
        next_issue: new Digits(p.nextIssue),
      };
    }),
    issues: workspace.issues.map((i) => {
      const saved = issues.get(i.id)!;
      return {
        id: new Digits(i.id),
        project_id: new Digits(i.projectId),
        number: new Digits(i.number),
        title: i.title,
        created_at: i.createdAt === null ? undefined : digits(i.createdAt),
        completed_at:
          i.completedAt === null ? undefined : digits(i.completedAt),
        description: i.description,
        pictures: i.pictures.length
          ? (saved.picture_ids as string[]).map((key) => {
              const picture = pictures.get(key)!;
              return {
                id: picture.id,
                width: digits(picture.width),
                height: digits(picture.height),
                png_base64: picture.png_base64,
              };
            })
          : undefined,
        status: i.status,
        priority: i.priority,
        assignee: i.assignee,
        label: i.label,
        starred: i.starred || undefined,
        estimate: i.estimate ? digits(i.estimate) : undefined,
        cycle: i.cycle || undefined,
        subtasks: i.subtasks.length ? i.subtasks : undefined,
      };
    }),
  })}\n`;
}

/** A download filename: ASCII-safe workspace name plus the UTC date. */
export function backupFilename(name: string, now = new Date()) {
  const slug =
    name
      .normalize("NFKD")
      .replace(/[^A-Za-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 60)
      .toLowerCase() || "workspace";
  return `tackle-${slug}-backup-${now.toISOString().slice(0, 10)}.json`;
}
