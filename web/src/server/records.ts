import type { Document } from "mongodb";
import { createHash } from "node:crypto";
import { crc32 } from "node:zlib";
import { AppError } from "../lib/errors";
import {
  priorities,
  statuses,
  type Cycle,
  type Issue,
  type Project,
  type Workspace,
} from "../lib/model";

const invalid = () =>
  new AppError(
    "Invalid or unsupported workspace data. Saved data has been preserved; editing is disabled.",
    422,
  );
export function integer(value: unknown): bigint {
  if (
    typeof value === "bigint" ||
    (typeof value === "number" && Number.isSafeInteger(value)) ||
    (typeof value === "string" && /^[0-9]+$/.test(value))
  ) {
    const n = BigInt(value);
    if (n >= 0n && n <= 9223372036854775807n) return n;
  }
  throw invalid();
}
function string(value: unknown): string {
  if (typeof value !== "string") throw invalid();
  return value;
}
function boolean(value: unknown): boolean {
  if (typeof value !== "boolean") throw invalid();
  return value;
}
function validatePng(bytes: Buffer) {
  let offset = 8,
    hasData = false,
    ended = false;
  while (offset < bytes.length) {
    if (offset + 12 > bytes.length) throw invalid();
    const size = bytes.readUInt32BE(offset),
      end = offset + 12 + size;
    if (
      end > bytes.length ||
      crc32(bytes.subarray(offset + 4, end - 4)) !== bytes.readUInt32BE(end - 4)
    )
      throw invalid();
    const type = bytes.toString("ascii", offset + 4, offset + 8);
    if (offset === 8 && (type !== "IHDR" || size !== 13)) throw invalid();
    if (type === "IDAT") hasData = true;
    if (type === "IEND") {
      if (size !== 0 || end !== bytes.length) throw invalid();
      ended = true;
    }
    offset = end;
  }
  if (!hasData || !ended) throw invalid();
}
function date(value: unknown): number | null {
  if (value === undefined || value === null) return null;
  const result = Number(integer(value));
  if (result > 8210266876799) throw invalid(); // chrono's upper timestamp bound
  return result;
}
// Canonical calendar dates only, matching the native YYYY-MM-DD encoding.
function calendarDate(value: unknown): string {
  const text = string(value);
  const parsed = new Date(`${text}T00:00:00Z`);
  if (
    !/^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(text) ||
    Number.isNaN(parsed.getTime()) ||
    parsed.toISOString().slice(0, 10) !== text
  )
    throw invalid();
  return text;
}
function cycles(
  value: unknown,
  version: number,
  useId: (v: unknown) => string,
) {
  if (value === undefined) return [];
  if (!Array.isArray(value) || version < 6) throw invalid();
  const names = new Set<string>();
  return value.map((c: Document): Cycle => {
    const name = string(c.name),
      start = calendarDate(c.start),
      end = calendarDate(c.end),
      key = name.toLowerCase();
    if (!name.trim() || name.trim() !== name || end < start || names.has(key))
      throw invalid();
    names.add(key);
    return { id: useId(c.id), name, start, end };
  });
}
export function ordered(order: unknown, records: Document[]): Document[] {
  if (!Array.isArray(order)) throw invalid();
  const map = new Map(records.map((r) => [string(r._id), r]));
  if (map.size !== records.length) throw invalid();
  const result = order.map((id) => {
    const r = map.get(string(id));
    if (!r) throw invalid();
    map.delete(id);
    return r;
  });
  if (map.size) throw invalid();
  return result;
}
export function members(metadata: Document): string[] {
  const owner = string(metadata.username);
  if (
    !owner.trim() ||
    owner !== owner.trim() ||
    (metadata.owner !== undefined && metadata.owner !== owner)
  )
    throw invalid();
  const collaborators = metadata.collaborators ?? [];
  if (
    !Array.isArray(collaborators) ||
    collaborators.some(
      (n) =>
        typeof n !== "string" || !n.trim() || n !== n.trim() || n === owner,
    ) ||
    new Set(collaborators).size !== collaborators.length
  )
    throw invalid();
  return [owner, ...collaborators];
}
export interface Records {
  metadata: Document;
  projects: Document[];
  issues: Document[];
  pictures: Document[];
}
function pictureDimensions(picture: Document) {
  const width = Number(integer(picture.width)),
    height = Number(integer(picture.height));
  if (
    !width ||
    !height ||
    width > 8192 ||
    height > 8192 ||
    width * height > 20_000_000
  )
    throw invalid();
  return { width, height };
}
export function decodePicture(picture: Document) {
  const { width, height } = pictureDimensions(picture);
  const base64 = string(picture.png_base64);
  if (base64.length > 11184812) throw invalid();
  if (
    picture.base64_sha256 !== undefined &&
    picture.base64_sha256 !== createHash("sha256").update(base64).digest("hex")
  )
    throw invalid();
  const bytes = Buffer.from(base64, "base64");
  if (
    bytes.length > 8 * 1024 * 1024 ||
    bytes.length < 24 ||
    bytes.toString("base64") !== base64 ||
    bytes.subarray(0, 8).toString("hex") !== "89504e470d0a1a0a" ||
    bytes.readUInt32BE(16) !== width ||
    bytes.readUInt32BE(20) !== height
  )
    throw invalid();
  validatePng(bytes);
  return bytes;
}
export function restore(
  id: string,
  records: Records,
  pictureContents: "full" | "metadata" = "full",
): Workspace {
  const { metadata: m } = records;
  if (
    m._id !== id ||
    m.workspace_id !== id ||
    (m.revision !== undefined && typeof m.revision !== "string")
  )
    throw invalid();
  const version = Number(integer(m.format_version));
  if (version < 1 || version > 6) throw invalid();
  const localId = integer(m.local_id);
  const ids = new Set<string>();
  const useId = (value: unknown) => {
    const n = integer(value).toString();
    if (n === "0" || ids.has(n)) throw invalid();
    ids.add(n);
    return n;
  };
  useId(localId);
  const cycleList = cycles(m.cycles, version, useId);
  const projects: Project[] = ordered(m.project_order, records.projects).map(
    (p) => {
      const pid = useId(p.id);
      if (
        pid !== p._id ||
        integer(p.teamspace_id) !== localId ||
        integer(p.next_issue) < 1n
      )
        throw invalid();
      return {
        id: pid,
        name: string(p.name),
        key: string(p.key),
        description: string(p.description),
        color: Number(integer(p.color)) % 6,
        nextIssue: integer(p.next_issue).toString(),
      };
    },
  );
  const projectsById = new Map(projects.map((p) => [p.id, p]));
  const numbers = new Set<string>();
  const pictures = new Map(records.pictures.map((p) => [p._id, p]));
  const issues: Issue[] = ordered(m.issue_order, records.issues).map((i) => {
    const iid = useId(i.id),
      projectId = integer(i.project_id).toString();
    const project = projectsById.get(projectId),
      number = integer(i.number).toString();
    const title = string(i.title),
      status = i.status === "Todo" ? "Backlog" : i.status;
    if (
      i._id !== iid ||
      !project ||
      !title.trim() ||
      number === "0" ||
      BigInt(number) >= BigInt(project.nextIssue) ||
      numbers.has(`${projectId}:${number}`) ||
      !statuses.includes(status) ||
      !priorities.includes(i.priority)
    )
      throw invalid();
    numbers.add(`${projectId}:${number}`);
    const createdAt = date(i.created_at),
      completedAt = date(i.completed_at);
    const starred = boolean(i.starred ?? false),
      estimate = Number(integer(i.estimate ?? 0)),
      cycle = string(i.cycle ?? "");
    const subtasks = i.subtasks ?? [];
    if (
      !Array.isArray(subtasks) ||
      estimate > 4294967295 ||
      (createdAt !== null && version < 3) ||
      (completedAt !== null && (version < 4 || status !== "Done"))
    )
      throw invalid();
    const tasks = subtasks.map((t) => {
      const text = string(t.text);
      if (!text.trim()) throw invalid();
      return { text, done: boolean(t.done) };
    });
    if (version < 5 && (starred || estimate || cycle || tasks.length))
      throw invalid();
    if (
      !Array.isArray(i.picture_ids) ||
      i.picture_ids.length > 8 ||
      (Array.isArray(i.pictures) && i.pictures.length)
    )
      throw invalid();
    let encodedSize = 0;
    const attached = i.picture_ids.map((key: string) => {
      const p = pictures.get(key);
      if (
        version === 1 ||
        !p ||
        p.issue_id !== iid ||
        `${iid}:${p.id}` !== key ||
        !p.id
      )
        throw invalid();
      const { width, height } = pictureDimensions(p);
      if (pictureContents === "full") {
        decodePicture(p);
        encodedSize += p.png_base64.length;
      }
      pictures.delete(key);
      return { id: string(p.id), width, height };
    });
    if (encodedSize > 32 * 1024 * 1024) throw invalid();
    return {
      id: iid,
      projectId,
      number,
      title,
      description: string(i.description),
      status,
      priority: i.priority,
      assignee: string(i.assignee),
      label: string(i.label),
      starred,
      estimate,
      cycle,
      subtasks: tasks,
      createdAt,
      completedAt,
      pictures: attached,
    };
  });
  if (pictures.size) throw invalid();
  const highest = [...ids].reduce(
    (a, b) => (BigInt(b) > a ? BigInt(b) : a),
    0n,
  );
  if (m.next_id !== undefined && integer(m.next_id) <= highest) throw invalid();
  const users = members(m);
  return {
    id,
    nextRecordId: (m.next_id === undefined
      ? highest + 1n
      : integer(m.next_id)
    ).toString(),
    name: string(m.name),
    revision: m.revision ?? null,
    owner: users[0],
    members: users,
    cycles: cycleList,
    projects,
    issues,
  };
}
export function nextId(records: Records): bigint {
  const m = records.metadata;
  const n =
    m.next_id === undefined
      ? [
          ...records.projects,
          ...records.issues,
          ...(Array.isArray(m.cycles) ? m.cycles : []),
        ].reduce(
          (v, r) => (integer(r.id) > v ? integer(r.id) : v),
          integer(m.local_id),
        ) + 1n
      : integer(m.next_id);
  if (n >= 9223372036854775807n)
    throw new AppError("No record identifiers remain.");
  return n;
}
