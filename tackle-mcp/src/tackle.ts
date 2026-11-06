import { ObjectId, type ClientSession, type MongoClient } from "mongodb";

const collation = { locale: "simple" };
const backlog = ["Backlog", "Todo"];
export const workspaceIdPattern = /^[a-f0-9]{24}$/;
type Integer = bigint | number;
type Destination = "InProgress" | "InReview";
type ProjectSelector = { key: string } | { name: string };

interface Project {
  _id: string;
  id: Integer;
  key: string;
  name: string;
}

interface IssueSummary {
  _id: string;
  number: Integer;
  title: string;
  status: string;
  priority: string;
}

interface Issue extends IssueSummary {
  project_id: Integer;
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

  private async project(selector: ProjectSelector, session: ClientSession, workspace?: string) {
    const requestedId = workspace && workspaceIdPattern.test(workspace) ? workspace : undefined;
    const ids = await this.workspaceIds(session, requestedId);
    const matches = [];
    for (const id of ids) {
      const collections = this.workspace(id);
      const metadata = await collections.metadata.findOne(collections.filter, {
        session,
        collation,
        projection: { name: 1, username: 1, owner: 1, collaborators: 1, format_version: 1, revision: 1 },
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
      const projects = await collections.projects.find(selector, {
        session,
        collation: "name" in selector ? { locale: "en", strength: 2 } : collation,
        projection: { id: 1, key: 1, name: 1 },
      }).toArray();
      matches.push(...projects.map((project) => ({ project, collections, workspace: { id, name }, metadata })));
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
        !Number.isInteger(version) || version < 1 || version > 5 ||
        (workspaceMetadata.revision !== undefined && typeof workspaceMetadata.revision !== "string")) {
      throw new WorkflowError("The Tackle workspace has unsupported format or revision metadata.");
    }
    return match;
  }

  private issueProject(projectKey: string, session: ClientSession, workspaceId?: string) {
    if (!workspaceId && !this.scope.workspaceId) {
      throw new WorkflowError("Provide the workspace.id returned by list_ai_backlog as workspaceId.");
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
