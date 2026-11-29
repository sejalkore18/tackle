import { ObjectId, type ClientSession, type Filter, type MongoClient, type UpdateFilter } from "mongodb";
import { issueRevision, mergeIssueChanges } from "./issue-revision.js";

const collation = { locale: "simple" };
const backlog = ["Backlog", "Todo"];
export const workspaceIdPattern = /^[a-f0-9]{24}$/;
type Integer = bigint | number;
export const statuses = ["Backlog", "InProgress", "InReview", "Done"] as const;
export const priorities = ["Urgent", "High", "Medium", "Low", "None"] as const;
type Status = typeof statuses[number];
type Priority = typeof priorities[number];
type IssueChanges = Partial<Pick<Issue, "title" | "description" | "assignee" | "label" |
  "starred" | "cycle" | "subtasks">> & { status?: Status; priority?: Priority; estimate?: number };
type IssueFilters = Pick<IssueChanges, "status" | "priority" | "assignee" | "label" |
  "cycle" | "starred" | "estimate"> & { query?: string };
type Destination = "InProgress" | "InReview";
type ProjectSelector = { key: string } | { name: string };

interface Project {
  _id: string;
  id: Integer;
  key: string;
  name: string;
  description?: string;
  next_issue?: Integer;
}

interface IssueSummary {
  _id: string;
  number: Integer;
  title: string;
  status: string;
  priority: string;
}

interface Issue extends IssueSummary {
  id: Integer;
  project_id: Integer;
  created_at?: Integer;
  completed_at?: Integer;
  starred?: boolean;
  assignee: string;
  description: string;
  label: string;
  estimate?: Integer;
  cycle?: string;
  subtasks?: { text: string; done: boolean }[];
  picture_ids?: string[];
}

interface Picture {
  _id: string;
  issue_id: string;
  png_base64: string;
}

interface WorkspaceMetadata {
  _id: string;
  workspace_id: string;
  name: string;
  username?: string;
  owner?: string;
  collaborators?: string[];
  deleting?: boolean;
  format_version: Integer;
  revision?: string;
  next_id?: string;
  local_id?: string;
  issue_order?: string[];
  project_order?: string[];
  cycles?: { id: Integer; name: string; start: string; end: string }[];
}

interface WorkspaceScope {
  username?: string;
  workspaceId?: string;
}

const summaryProjection = { number: 1, title: 1, status: 1, priority: 1 };

function summarize(project: Project, issue: IssueSummary) {
  return {
    issueId: issue._id,
    reference: `${project.key}-${issue.number}`,
    title: issue.title,
    status: issue.status === "Todo" ? "Backlog" : issue.status,
    priority: issue.priority,
  };
}

function fields(issue: Issue) {
  return {
    assignee: issue.assignee,
    label: issue.label,
    estimate: Number(issue.estimate ?? 0),
    cycle: issue.cycle ?? "",
    starred: issue.starred ?? false,
  };
}

function details(project: Project, issue: Issue) {
  return {
    ...summarize(project, issue),
    ...fields(issue),
    description: issue.description,
    subtasks: issue.subtasks ?? [],
    attachmentCount: issue.picture_ids?.length ?? 0,
    createdAt: issue.created_at === undefined ? null : Number(issue.created_at),
    completedAt: issue.completed_at === undefined ? null : Number(issue.completed_at),
  };
}

function optionalField(field: "cycle" | "starred" | "estimate",
  value: string | boolean | number, defaultValue: string | boolean | number): Filter<Issue> {
  return value === defaultValue
    ? { $or: [{ [field]: value }, { [field]: { $exists: false } }] }
    : { [field]: value };
}

function literalQuery(query: string) {
  return new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "i");
}

const maxInt64 = 9223372036854775807n;
function counter(value: unknown) {
  if ((typeof value === "bigint" ||
       (typeof value === "number" && Number.isSafeInteger(value)) ||
       (typeof value === "string" && /^[1-9][0-9]{0,18}$/.test(value))) &&
      BigInt(value) > 0n && BigInt(value) <= maxInt64) {
    return BigInt(value);
  }
  throw new WorkflowError("The workspace has invalid or exhausted record counters.");
}

// Version 6 adds teamspace cycle records to workspace metadata. Issues still
// store the cycle name, and partial metadata updates leave the cycle list intact.
const LATEST_FORMAT = 6;

function issueFormat(issue: IssueChanges) {
  return issue.starred || issue.estimate || issue.cycle || issue.subtasks?.length ? 5 : 4;
}

export class WorkflowError extends Error {}

export class Tackle {
  constructor(private readonly client: MongoClient, private readonly scope: WorkspaceScope) {}

  private workspace(workspaceId: string) {
    const db = this.client.db(workspaceId);
    return {
      projects: db.collection<Project>("projects"),
      issues: db.collection<Issue>("issues"),
      pictures: db.collection<Picture>("pictures"),
      metadata: db.collection<WorkspaceMetadata>("workspace_metadata"),
      filter: { _id: workspaceId, workspace_id: workspaceId, deleting: { $ne: true } },
    };
  }

  private async workspaceIds(session: ClientSession, requestedId?: string) {
    const { username, workspaceId } = this.scope;
    if (!username) {
      return workspaceId && (!requestedId || requestedId === workspaceId) ? [workspaceId] : [];
    }

    const accounts = this.client.db("tackle_users");
    const membership = await accounts.collection<{ workspace_ids: string[] }>("user_workspaces")
      .findOne({ username }, { session, collation, projection: { workspace_ids: 1 } });
    if (!membership) {
      return [];
    }
    const ids = membership.workspace_ids;
    if (!Array.isArray(ids) || ids.some((id) => typeof id !== "string" || !workspaceIdPattern.test(id))) {
      throw new WorkflowError("The Tackle account has invalid workspace membership data.");
    }
    const candidates = [...new Set(ids)].filter((id) =>
      (!workspaceId || id === workspaceId) && (!requestedId || id === requestedId));
    if (candidates.length === 0) {
      return [];
    }
    const deleted = await accounts.collection<{ _id: string; deleted: boolean }>("workspace_lifecycle")
      .find({ _id: { $in: candidates }, deleted: true }, { session, collation, projection: { _id: 1 } })
      .toArray();
    const deletedIds = new Set(deleted.map(({ _id }) => _id));
    return candidates.filter((id) => !deletedIds.has(id));
  }

  private async *accessibleWorkspaces(session: ClientSession, workspace?: string) {
    const requestedId = workspace && workspaceIdPattern.test(workspace) ? workspace : undefined;
    const ids = await this.workspaceIds(session, requestedId);
    for (const id of ids) {
      const collections = this.workspace(id);
      const metadata = await collections.metadata.findOne(collections.filter, {
        session,
        collation,
        projection: { issue_order: 0, project_order: 0 },
      });
      if (!metadata) {
        continue;
      }
      const { username } = this.scope;
      if (username) {
        const { username: owner, collaborators } = metadata;
        if (typeof owner !== "string" || !owner || owner !== owner.trim() ||
            (metadata.owner !== undefined && metadata.owner !== owner)) {
          continue;
        }
        if (collaborators !== undefined &&
            (!Array.isArray(collaborators) || (owner !== username && !collaborators.includes(username)))) {
          continue;
        }
      }
      const name = typeof metadata.name === "string" && metadata.name ? metadata.name : id;
      if (workspace && !requestedId && name.toLowerCase() !== workspace.toLowerCase()) {
        continue;
      }
      yield { collections, workspace: { id, name }, metadata };
    }
  }

  private async project(selector: ProjectSelector, session: ClientSession, workspace?: string) {
    const matches = [];
    for await (const match of this.accessibleWorkspaces(session, workspace)) {
      const projects = await match.collections.projects.find(selector, {
        session,
        collation: "name" in selector ? { locale: "en", strength: 2 } : collation,
        projection: { id: 1, key: 1, name: 1, next_issue: 1 },
      }).toArray();
      matches.push(...projects.map((project) => ({ ...match, project })));
    }
    const label = "name" in selector ? selector.name : selector.key;
    if (matches.length > 1) {
      const options = matches.map((match) =>
        `${match.project.key} in ${match.workspace.name} (${match.workspace.id})`).sort().join(", ");
      throw new WorkflowError(`Multiple projects match "${label}". Specify a workspace or project key to choose among ${options}.`);
    }
    const match = matches[0];
    if (!match) {
      throw new WorkflowError(`Project "${label}" was not found in the accessible MongoDB workspaces${workspace ? ` matching "${workspace}"` : ""}.`);
    }
    const { metadata: workspaceMetadata } = match;
    const format = workspaceMetadata.format_version;
    const version = Number(format);
    if ((typeof format !== "bigint" && typeof format !== "number") ||
        !Number.isInteger(version) || version < 1 || version > LATEST_FORMAT ||
        (workspaceMetadata.revision !== undefined && typeof workspaceMetadata.revision !== "string")) {
      throw new WorkflowError("The Tackle workspace has unsupported format or revision metadata.");
    }
    return match;
  }

  private issueProject(projectKey: string, session: ClientSession, workspaceId?: string) {
    if (!workspaceId && !this.scope.workspaceId) {
      throw new WorkflowError("Provide the workspace ID returned by project or issue lookup as workspaceId.");
    }
    return this.project({ key: projectKey }, session, workspaceId);
  }

  private transaction<T>(operation: (session: ClientSession) => Promise<T>) {
    return this.client.withSession((session) => session.withTransaction(operation, {
      readPreference: "primary",
      readConcern: { level: "snapshot" },
      writeConcern: { w: "majority" },
    }));
  }

  private async updateRevision(collections: ReturnType<Tackle["workspace"]>, session: ClientSession, minimumFormat?: number) {
    // Tackle compares revisions before uploading its full local snapshot.
    const metadata = await collections.metadata.updateOne(collections.filter, {
      $set: { revision: new ObjectId().toHexString() },
      ...(minimumFormat === undefined ? {} : { $max: { format_version: minimumFormat } }),
    }, { session, collation });
    if (metadata.matchedCount !== 1) {
      throw new WorkflowError("The workspace changed while you were updating the issue.");
    }
  }

  searchProjects(query?: string, workspaceSelector?: string) {
    return this.transaction(async (session) => {
      const projects = [];
      for await (const { collections, workspace, metadata } of this.accessibleWorkspaces(session, workspaceSelector)) {
        const pattern = query && literalQuery(query);
        const matches = await collections.projects.find(
          pattern ? { $or: [{ name: pattern }, { key: pattern }, { description: pattern }] } : {},
          { session, collation, projection: { key: 1, name: 1, description: 1 }, sort: { key: 1 } },
        ).toArray();
        const assignees = this.assignees(metadata);
        for (const { key, name, description } of matches) {
          projects.push({ workspace, key, name, description: description ?? "", assignees });
        }
      }
      return { projects };
    });
  }

  private assignees(metadata: WorkspaceMetadata) {
    const members = [metadata.username, ...(Array.isArray(metadata.collaborators) ? metadata.collaborators : [])];
    return [...new Set(["", "AI", ...members.filter((member): member is string =>
      typeof member === "string" && member.length > 0 && member === member.trim())
      .map((member) => member === "AI" ? "AI " : member)])];
  }

  private checkAssignee(metadata: WorkspaceMetadata, assignee?: string) {
    if (assignee !== undefined && !this.assignees(metadata).includes(assignee)) {
      throw new WorkflowError("Choose an assignee from the project's workspace, AI, or unassigned.");
    }
  }

  searchIssues(projectKey: string, workspaceId: string | undefined, filters: IssueFilters,
    limit: number, afterNumber?: bigint) {
    return this.transaction(async (session) => {
      const { project, collections, workspace } = await this.issueProject(projectKey, session, workspaceId);
      const { query, status, cycle, starred, estimate, ...exact } = filters;
      const pattern = query && literalQuery(query);
      const clauses = [
        ...(cycle === undefined ? [] : [optionalField("cycle", cycle, "")]),
        ...(starred === undefined ? [] : [optionalField("starred", starred, false)]),
        ...(estimate === undefined ? [] : [optionalField("estimate", estimate, 0)]),
      ];
      const filter: Filter<Issue> = {
        project_id: project.id,
        ...exact,
        ...(status === undefined ? {} : { status: status === "Backlog" ? { $in: backlog } : status }),
        ...(clauses.length ? { $and: clauses } : {}),
        ...(pattern ? { $or: [{ title: pattern }, { description: pattern }] } : {}),
        ...(afterNumber === undefined ? {} : { number: { $gt: afterNumber } }),
      };
      const matches = await collections.issues.find(filter, {
        session, collation, sort: { number: 1 }, limit: limit + 1,
        projection: { ...summaryProjection, assignee: 1, label: 1, estimate: 1, cycle: 1, starred: 1 },
      }).toArray();
      return {
        workspace,
        project: { key: project.key, name: project.name },
        issues: matches.slice(0, limit).map((issue) => ({ ...summarize(project, issue), ...fields(issue) })),
        nextAfterNumber: matches.length > limit ? String(matches[limit - 1].number) : null,
      };
    });
  }

  getIssue(projectKey: string, number: bigint, workspaceId?: string) {
    return this.transaction(async (session) => {
      const { project, collections, workspace, metadata } = await this.issueProject(projectKey, session, workspaceId);
      const issue = await collections.issues.findOne({ project_id: project.id, number }, { session, collation });
      if (!issue) {
        throw new WorkflowError(`Issue ${project.key}-${number} was not found in the selected project.`);
      }
      const current = details(project, issue);
      return { workspace, issue: current, revision: issueRevision(workspace.id, issue._id, metadata.revision ?? null, current) };
    });
  }

  updateIssue(projectKey: string, issueId: string, revision: string | null, changes: IssueChanges, workspaceId?: string) {
    return this.transaction(async (session) => {
      const { project, collections, workspace, metadata } = await this.issueProject(projectKey, session, workspaceId);
      const filter = { _id: issueId, project_id: project.id };
      const issue = await collections.issues.findOne(filter, { session, collation });
      if (!issue) {
        throw new WorkflowError("No issue with that ID exists in the selected project.");
      }
      this.checkAssignee(metadata, changes.assignee);
      const changed = mergeIssueChanges(workspace.id, issueId, revision, metadata.revision ?? null, details(project, issue), changes);
      const statusChanged = changed.status !== undefined && changed.status !== summarize(project, issue).status;
      if (!statusChanged) {
        delete changed.status;
      }
      const current = details(project, issue);
      for (const key of Object.keys(changed) as (keyof IssueChanges)[]) {
        if (JSON.stringify(changed[key]) === JSON.stringify(current[key])) {
          delete changed[key];
        }
      }
      if (Object.keys(changed).length === 0) {
        return { workspace, issue: current, updated: false };
      }
      const { estimate, ...patch } = changed;
      const saved = { ...patch, ...(estimate === undefined ? {} : { estimate: BigInt(estimate) }) };
      const next: Issue = { ...issue, ...saved };
      const update: UpdateFilter<Issue> = { $set: saved };
      if (statusChanged) {
        if (changed.status === "Done") {
          next.completed_at = BigInt(Math.floor(Date.now() / 1000));
          update.$set = { ...saved, completed_at: next.completed_at };
        } else {
          delete next.completed_at;
          update.$unset = { completed_at: "" };
        }
      }
      await collections.issues.updateOne(filter, update, { session, collation });
      await this.updateRevision(collections, session, issueFormat(changed) === 5 ? 5 : statusChanged ? 4 : undefined);
      return { workspace, issue: details(project, next), updated: true };
    });
  }

  createIssue(projectKey: string, changes: IssueChanges & { title: string }, workspaceId?: string) {
    return this.transaction(async (session) => {
      const { project, collections, workspace, metadata } = await this.issueProject(projectKey, session, workspaceId);
      this.checkAssignee(metadata, changes.assignee);
      const order = await collections.metadata.findOne(collections.filter, {
        session, collation, projection: { issue_order: 1, project_order: 1, local_id: 1, cycles: 1 },
      });
      if (!Array.isArray(order?.issue_order) || !Array.isArray(order.project_order) ||
          typeof order.local_id !== "string" || !order.project_order.includes(project._id) ||
          project._id !== String(counter(project.id))) {
        throw new WorkflowError("The workspace has invalid saved record order.");
      }
      let largestId = counter(order.local_id);
      const seen = new Set([String(largestId)]);
      if (order.cycles !== undefined && !Array.isArray(order.cycles)) {
        throw new WorkflowError("The workspace has invalid saved record order.");
      }
      for (const cycle of order.cycles ?? []) {
        const value = counter(cycle?.id);
        if (value > largestId) largestId = value;
      }
      for (const id of [...order.project_order, ...order.issue_order]) {
        if (typeof id !== "string" || seen.has(id)) {
          throw new WorkflowError("The workspace has invalid saved record order.");
        }
        const value = counter(id);
        seen.add(id);
        if (value > largestId) largestId = value;
      }
      if ((metadata.next_id !== undefined && typeof metadata.next_id !== "string") ||
          (typeof project.next_issue !== "bigint" && typeof project.next_issue !== "number")) {
        throw new WorkflowError("The workspace has invalid record counters.");
      }
      const id = metadata.next_id === undefined ? largestId + 1n : counter(metadata.next_id);
      const number = counter(project.next_issue);
      if (id <= largestId || id >= maxInt64 || number >= maxInt64 ||
          await collections.issues.findOne({ project_id: project.id, number: { $gte: number } }, {
            session, collation, projection: { _id: 1 },
          })) {
        throw new WorkflowError("The workspace has invalid or exhausted record counters.");
      }
      const created_at = BigInt(Math.floor(Date.now() / 1000));
      const { estimate, ...fields } = changes;
      const issue: Issue = {
        description: "", status: "Backlog", priority: "Medium", assignee: "AI", label: "",
        ...fields, ...(estimate === undefined ? {} : { estimate: BigInt(estimate) }),
        _id: String(id), id, project_id: project.id, number, created_at, picture_ids: [],
      };
      if (issue.status === "Done") issue.completed_at = created_at;
      await collections.issues.insertOne(issue, { session });
      await collections.projects.updateOne({ _id: project._id }, { $set: { next_issue: number + 1n } }, { session, collation });
      const write = await collections.metadata.updateOne(collections.filter, {
        $set: { next_id: String(id + 1n), revision: new ObjectId().toHexString() },
        $max: { format_version: issueFormat(changes) },
        $push: { issue_order: issue._id },
      }, { session, collation });
      if (write.matchedCount !== 1) {
        throw new WorkflowError("The workspace changed while you were creating the issue.");
      }
      return { workspace, issue: details(project, issue) };
    });
  }

  listBacklog(selector: ProjectSelector, limit: number, afterNumber?: bigint, workspaceSelector?: string) {
    return this.transaction(async (session) => {
      const { project, collections, workspace } = await this.project(selector, session, workspaceSelector);
      const matches = await collections.issues.find<IssueSummary>({
        project_id: project.id,
        assignee: "AI",
        status: { $in: backlog },
        ...(afterNumber === undefined ? {} : { number: { $gt: afterNumber } }),
      }, {
        session,
        collation,
        projection: summaryProjection,
        sort: { number: 1 },
        limit: limit + 1,
      }).toArray();

      const page = matches.slice(0, limit);
      return {
        workspace,
        project: { key: project.key, name: project.name },
        issues: page.map((issue) => summarize(project, issue)),
        nextAfterNumber: matches.length > limit ? String(matches[limit - 1].number) : null,
      };
    });
  }

  getIssueImage(projectKey: string, issueId: string, attachmentIndex: number, workspaceId?: string) {
    return this.transaction(async (session) => {
      const { project, collections } = await this.issueProject(projectKey, session, workspaceId);
      const issue = await collections.issues.findOne(
        { _id: issueId, project_id: project.id, assignee: "AI" },
        { session, collation, projection: { picture_ids: 1 } },
      );
      if (!issue) {
        throw new WorkflowError("No issue with that ID is assigned to AI in this project.");
      }
      const pictureId = issue.picture_ids?.[attachmentIndex - 1];
      if (typeof pictureId !== "string" || !pictureId) {
        throw new WorkflowError("No image exists at that attachment index.");
      }

      const picture = await collections.pictures.findOne(
        { _id: pictureId, issue_id: issueId },
        { session, collation, projection: { png_base64: 1 } },
      );
      if (typeof picture?.png_base64 !== "string" || !picture.png_base64.startsWith("iVBORw0KGgo")) {
        throw new WorkflowError("The attached PNG is missing or invalid in MongoDB.");
      }
      return picture.png_base64;
    });
  }

  moveIssue(projectKey: string, issueId: string, destination: Destination, workspaceId?: string) {
    return this.transaction(async (session) => {
      const { project, collections } = await this.issueProject(projectKey, session, workspaceId);
      const filter = { _id: issueId, project_id: project.id, assignee: "AI" };
      const issue = await collections.issues.findOne(filter, { session, collation });
      if (!issue) {
        throw new WorkflowError("No issue with that ID is assigned to AI in this project.");
      }
      if (destination === "InReview" && issue.status === "InReview") {
        return { issue: summarize(project, issue), moved: false };
      }

      const allowed = destination === "InProgress"
        ? backlog.includes(issue.status)
        : issue.status === "InProgress";
      if (!allowed) {
        throw new WorkflowError(destination === "InProgress"
          ? "Only backlog issues can be claimed. Select a ticket still in the AI backlog."
          : "Only issues in progress can be submitted for review.");
      }

      const change = await collections.issues.updateOne(
        { ...filter, status: issue.status },
        { $set: { status: destination }, $unset: { completed_at: "" } },
        { session, collation },
      );
      if (change.matchedCount !== 1) {
        throw new WorkflowError("The issue changed while you were moving it.");
      }

      await this.updateRevision(collections, session, 4);

      const summary = summarize(project, { ...issue, status: destination });
      if (destination === "InReview") {
        return { issue: summary, moved: true };
      }
      return {
        issue: {
          ...summary,
          description: issue.description,
          assignee: issue.assignee,
          label: issue.label,
          estimate: Number(issue.estimate ?? 0),
          cycle: issue.cycle ?? "",
          subtasks: issue.subtasks ?? [],
          attachmentCount: issue.picture_ids?.length ?? 0,
        },
        moved: true,
      };
    });
  }

  recordBlocker(projectKey: string, issueId: string, blocker: string, workspaceId?: string) {
    return this.transaction(async (session) => {
      const { project, collections } = await this.issueProject(projectKey, session, workspaceId);
      const filter = { _id: issueId, project_id: project.id, assignee: "AI", status: "InProgress" };
      const issue = await collections.issues.findOne(filter, { session, collation });
      if (!issue) {
        throw new WorkflowError("Blockers can only be recorded on issues assigned to AI and In Progress in this project.");
      }
      if (typeof issue.description !== "string") {
        throw new WorkflowError("The issue has an invalid description.");
      }
      const note = `## Codex blocker\n\n${blocker}`;
      const summary = summarize(project, issue);
      if (issue.description === note || issue.description.endsWith(`\n\n${note}`)) {
        return { issue: summary, recorded: false };
      }

      const description = issue.description ? `${issue.description}\n\n${note}` : note;
      const change = await collections.issues.updateOne(
        filter,
        { $set: { description } },
        { session, collation },
      );
      if (change.matchedCount !== 1) {
        throw new WorkflowError("The issue changed while you were recording the blocker.");
      }
      await this.updateRevision(collections, session);
      return { issue: summary, recorded: true };
    });
  }
}
