import type { Document } from "mongodb";
import { AppError } from "../lib/errors";
import type { Mutation } from "../lib/model";
import { maxEncodedTotal, maxPictures, tooMany } from "../lib/pictures";
import { integer, nextId, restore, type Records } from "./records";

// Mutate an isolated snapshot. The caller persists it transactionally before
// exposing the returned state. Unknown fields and native picture records survive.
// `uploads` maps staged upload IDs to validated picture fields for saveIssue.
export function applyMutation(
  workspaceId: string,
  source: Records,
  operation: Mutation,
  now: number,
  uploads: ReadonlyMap<string, Document> = new Map(),
): Records {
  const r: Records = {
    metadata: { ...source.metadata },
    projects: source.projects.map((p) => ({ ...p })),
    issues: source.issues.map((i) => ({ ...i })),
    pictures: source.pictures,
  };
  const m = r.metadata;
  const find = (items: Document[], id: string) => {
    const record = items.find((i) => i._id === id);
    if (!record)
      throw new AppError(
        "This record no longer exists. Reload and try again.",
        409,
      );
    return record;
  };
  const allocate = () => {
    const id = nextId(r);
    m.next_id = (id + 1n).toString();
    return id;
  };
  const completion = (i: Document, status: string) => {
    if (status !== "Done") delete i.completed_at;
    else if (i.status !== "Done") i.completed_at = BigInt(now);
    i.status = status;
  };
  const reorder = (field: string, id: string, before: string | null) => {
    const order = [...m[field]] as string[];
    if (!order.includes(id) || (before !== null && !order.includes(before)))
      throw new AppError("The saved order changed. Reload and try again.", 409);
    if (before === id) return;
    const remaining = order.filter((v) => v !== id);
    remaining.splice(
      before === null ? remaining.length : remaining.indexOf(before),
      0,
      id,
    );
    m[field] = remaining;
  };
  switch (operation.type) {
    case "saveIssue": {
      const input = operation.issue,
        project = find(r.projects, input.projectId);
      let i: Document;
      if (input.id) {
        i = find(r.issues, input.id);
        completion(i, input.status);
      } else {
        const id = allocate();
        const number = integer(project.next_issue);
        if (number >= 9223372036854775807n)
          throw new AppError("No issue numbers remain.");
        i = {
          _id: id.toString(),
          id,
          project_id: integer(project.id),
          number,
          created_at: BigInt(now),
          picture_ids: [],
        };
        completion(i, input.status);
        project.next_issue = number + 1n;
        r.issues.push(i);
        m.issue_order = [...m.issue_order, i._id];
      }
      if (integer(i.project_id).toString() !== input.projectId)
        throw new AppError(
          "An issue cannot be moved to another project while editing.",
        );
      Object.assign(i, {
        title: input.title,
        description: input.description,
        status: input.status,
        priority: input.priority,
        assignee: input.assignee,
        label: input.label,
        estimate: BigInt(input.estimate),
        starred: input.starred,
        cycle: input.cycle,
        subtasks: input.subtasks,
      });
      if (operation.pictures) {
        const { keep, add } = operation.pictures,
          iid = i._id as string,
          saved = new Map(
            r.pictures
              .filter((p) => p.issue_id === iid)
              .map((p) => [p.id as string, p]),
          );
        if (keep.some((id) => !saved.has(id)))
          throw new AppError(
            "A picture on this issue changed. Reload and try again.",
            409,
          );
        const kept = (i.picture_ids as string[]).filter((key) =>
          keep.includes(key.slice(iid.length + 1)),
        );
        const added = add.map(({ upload, id }) => {
          const picture = uploads.get(upload);
          if (!picture || saved.has(id))
            throw new AppError(
              "A new picture did not finish uploading. Try saving again.",
              409,
            );
          const added: Document = {
            ...picture,
            _id: `${iid}:${id}`,
            id,
            issue_id: iid,
          };
          return added;
        });
        const pictures = [
          ...kept.map((key) => saved.get(key.slice(iid.length + 1))!),
          ...added,
        ];
        if (
          pictures.length > maxPictures ||
          new Set(pictures.map((p) => p.id)).size !== pictures.length ||
          pictures.reduce((n, p) => n + p.png_base64.length, 0) >
            maxEncodedTotal
        )
          throw new AppError(tooMany);
        const removed = new Set(
          [...saved.values()].filter((p) => !pictures.includes(p)),
        );
        r.pictures = [...r.pictures.filter((p) => !removed.has(p)), ...added];
        i.picture_ids = [...kept, ...added.map((p) => p._id)];
      }
      // Never downgrade a newer format, such as version 6 with cycles.
      m.format_version = Math.max(Number(integer(m.format_version)), 5);
      break;
    }
    case "deleteIssue": {
      find(r.issues, operation.id);
      r.issues = r.issues.filter((i) => i._id !== operation.id);
      r.pictures = r.pictures.filter((p) => p.issue_id !== operation.id);
      m.issue_order = m.issue_order.filter((id: string) => id !== operation.id);
      break;
    }
    case "saveProject": {
      const p = operation.project;
      if (
        r.projects.some(
          (other) =>
            other._id !== p.id &&
            other.key.toLowerCase() === p.key.toLowerCase(),
        )
      )
        throw new AppError("This project key is already in use.");
      const fields = {
        name: p.name,
        key: p.key,
        description: p.description.trim(),
        color: BigInt(p.color),
      };
      if (p.id) Object.assign(find(r.projects, p.id), fields);
      else {
        const id = allocate();
        r.projects.push({
          _id: id.toString(),
          id,
          teamspace_id: integer(m.local_id),
          next_issue: 1n,
          ...fields,
        });
        m.project_order = [...m.project_order, id.toString()];
      }
      break;
    }
    case "moveIssue": {
      const i = find(r.issues, operation.id);
      const changedStatus =
        (i.status === "Todo" ? "Backlog" : i.status) !== operation.status;
      if (operation.before === operation.id) break;
      const statusOf = (id: string) => {
        const value = find(r.issues, id).status;
        return value === "Todo" ? "Backlog" : value;
      };
      if (operation.before && statusOf(operation.before) !== operation.status)
        throw new AppError(
          "The destination changed. Reload and try again.",
          409,
        );
      const order: string[] = [...m.issue_order];
      const index = order.indexOf(operation.id);
      const next =
        order
          .slice(index + 1)
          .find((id) => statusOf(id) === operation.status) ?? null;
      if (!changedStatus && next === operation.before) break;
      if (changedStatus) completion(i, operation.status);
      const remaining = order.filter((id) => id !== operation.id);
      const destination =
        operation.before === null
          ? (() => {
              const last = remaining.findLastIndex(
                (id) => statusOf(id) === operation.status,
              );
              return last < 0 ? remaining.length : last + 1;
            })()
          : remaining.indexOf(operation.before);
      remaining.splice(destination, 0, operation.id);
      m.issue_order = remaining;
      if (changedStatus)
        m.format_version = Math.max(Number(integer(m.format_version)), 4);
      break;
    }
    case "moveProject":
      find(r.projects, operation.id);
      reorder("project_order", operation.id, operation.before);
      break;
    case "deleteProject": {
      // Native semantics: the trimmed confirmation must equal the saved name.
      const project = find(r.projects, operation.id);
      if (operation.confirmation.trim() !== project.name)
        throw new AppError(
          "Type the project name exactly to confirm deletion.",
        );
      const removed = new Set(
        r.issues
          .filter((i) => integer(i.project_id).toString() === operation.id)
          .map((i) => i._id),
      );
      r.projects = r.projects.filter((p) => p._id !== operation.id);
      r.issues = r.issues.filter((i) => !removed.has(i._id));
      r.pictures = r.pictures.filter((p) => !removed.has(p.issue_id));
      m.project_order = m.project_order.filter(
        (id: string) => id !== operation.id,
      );
      m.issue_order = m.issue_order.filter((id: string) => !removed.has(id));
      break;
    }
    case "renameWorkspace":
      m.name = operation.name;
      break;
    case "addMember":
    case "removeMember":
      throw new AppError(
        "Membership changes must use the authorized account transaction.",
      );
  }
  restore(workspaceId, r, "metadata"); // Mutations only retain or remove existing, validated pictures.
  return r;
}
export function equalRecords(a: Records, b: Records) {
  const encode = (r: Records) =>
    JSON.stringify(r, (_, v) => (typeof v === "bigint" ? v.toString() : v));
  return encode(a) === encode(b);
}
/**
 * Native `copy_project`: append a copy of a project and its issues, in saved
 * order, to another workspace with fresh record IDs. Issue numbers, statuses,
 * dates, subtasks, unknown fields, and full-resolution pictures carry over;
 * the source records are never modified.
 */
export function copyProjectRecords(
  source: Records,
  projectId: string,
  targetId: string,
  target: Records,
  key: string,
): { records: Records; projectId: string } {
  const project = source.projects.find((p) => p._id === projectId);
  if (!project)
    throw new AppError(
      "This project no longer exists. Reload and try again.",
      409,
    );
  const copyKey = key.trim().toUpperCase();
  if (!/^[A-Z0-9]{1,8}$/.test(copyKey))
    throw new AppError("Use 1–8 letters or numbers for the project key.");
  if (
    target.projects.some((p) => p.key.toLowerCase() === copyKey.toLowerCase())
  )
    throw new AppError(
      "This project key is already used in the destination workspace.",
    );
  const byId = new Map(source.issues.map((i) => [i._id, i]));
  const issues = (source.metadata.issue_order as string[])
    .map((id) => byId.get(id)!)
    .filter((i) => integer(i.project_id) === integer(project.id));
  const first = nextId(target),
    end = first + BigInt(issues.length) + 1n;
  if (end >= 9223372036854775807n)
    throw new AppError(
      "There are no record identifiers available for this copy.",
    );
  const m = { ...target.metadata };
  const copy = structuredClone(project);
  Object.assign(copy, {
    _id: first.toString(),
    id: first,
    teamspace_id: integer(m.local_id),
    key: copyKey,
  });
  const pictures = new Map(source.pictures.map((p) => [p._id, p]));
  const copiedPictures: Document[] = [];
  const copiedIssues = issues.map((issue, index) => {
    const id = first + 1n + BigInt(index),
      issueId = id.toString();
    const pictureIds = (issue.picture_ids as string[]).map((key) => {
      const picture = structuredClone(pictures.get(key)!);
      const pictureKey = `${issueId}:${picture.id}`;
      Object.assign(picture, { _id: pictureKey, issue_id: issueId });
      copiedPictures.push(picture);
      return pictureKey;
    });
    return Object.assign(structuredClone(issue), {
      _id: issueId,
      id,
      project_id: first,
      picture_ids: pictureIds,
    });
  });
  m.next_id = end.toString();
  m.project_order = [...m.project_order, copy._id];
  m.issue_order = [...m.issue_order, ...copiedIssues.map((i) => i._id)];
  // Copied records need the source's features (up to version 5); a target
  // never drops to an older format.
  m.format_version = Math.max(
    Number(integer(m.format_version)),
    Math.min(Number(integer(source.metadata.format_version)), 5),
  );
  const records: Records = {
    metadata: m,
    projects: [...target.projects, copy],
    issues: [...target.issues, ...copiedIssues],
    pictures: [...target.pictures, ...copiedPictures],
  };
  restore(targetId, records); // Validate every copied record and picture.
  return { records, projectId: copy._id };
}
