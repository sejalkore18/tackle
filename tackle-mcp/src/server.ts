import { McpServer, type CallToolResult } from "@modelcontextprotocol/server";
import * as z from "zod/v4";
import { priorities, statuses, WorkflowError, workspaceIdPattern, type Tackle } from "./tackle.js";
import { EditConflict } from "./issue-revision.js";

const projectKey = z.string().trim().regex(/^[a-zA-Z0-9]{1,8}$/).toUpperCase()
  .describe("Tackle project key, for example WEB.");
const decimalId = z.string().regex(/^[1-9][0-9]{0,18}$/, { abort: true })
  .refine((value) => BigInt(value) <= 9223372036854775807n, "Value exceeds BSON Int64 range.");
const issueInput = z.object({
  projectKey,
  workspaceId: z.string().regex(workspaceIdPattern)
    .describe("The workspace.id returned by list_ai_backlog. Required when working across workspaces.").optional(),
  issueId: decimalId.describe("The issueId returned by list_ai_backlog."),
}).strict();

const workspaceId = z.string().regex(workspaceIdPattern)
  .describe("Workspace ID from search_projects. Required outside single-workspace mode.").optional();
const targetProject = z.object({ projectKey, workspaceId }).strict();
const query = z.string().trim().min(1).max(256).optional();
const title = z.string().trim().min(1);
const issueFields = z.object({
  title,
  description: z.string().describe("Markdown description."),
  status: z.enum(statuses),
  priority: z.enum(priorities),
  assignee: z.string().describe('Exact assignee value from search_projects. "" clears it.'),
  label: z.string(),
  estimate: z.number().int().min(0).max(4294967295),
  cycle: z.string(),
  starred: z.boolean(),
  subtasks: z.array(z.object({ text: title, done: z.boolean() }).strict())
    .describe("Complete replacement subtask list. An empty list clears it."),
}).strict();
const filters = issueFields.pick({
  status: true, priority: true, assignee: true, label: true, estimate: true, cycle: true, starred: true,
}).partial().extend({ query });
const readOnly = { readOnlyHint: true, openWorldHint: false };
const write = { destructiveHint: false, openWorldHint: false };

async function withToolErrors(run: () => Promise<CallToolResult>): Promise<CallToolResult> {
  try {
    return await run();
  } catch (error) {
    const message = error instanceof WorkflowError || error instanceof EditConflict
      ? error.message
      : "Tackle could not confirm the database operation. Check MongoDB connectivity, workspace permissions, and transaction support. Check the saved state before retrying a write.";
    return { isError: true, content: [{ type: "text" as const, text: message }] };
  }
}

function result(run: () => Promise<Record<string, unknown>>) {
  return withToolErrors(async () => {
    const data = await run();
    return { content: [{ type: "text", text: JSON.stringify(data) }], structuredContent: data };
  });
}

export function createServer(tackle: Tackle) {
  const server = new McpServer({ name: "tackle-mcp", version: "0.1.0" }, {
    instructions: "Use project and issue management tools for Tackle PM requests. The AI backlog tools support implementing AI-assigned tickets and submitting verified work for review.",
  });
  server.registerTool("search_projects", {
    description: "Find accessible Tackle projects by case-insensitive text in the key, name, or description. Returns workspace IDs and valid assignee values.",
    inputSchema: z.object({ query, workspace: z.string().trim().min(1).optional() }).strict(),
    annotations: readOnly,
  }, ({ query, workspace }) => result(() => tackle.searchProjects(query, workspace)));

  server.registerTool("search_issues", {
    description: "List or search issues in one Tackle project. Filters combine with AND. Text matches the title or description. Results are sorted by issue number.",
    inputSchema: targetProject.extend({
      filters: filters.default({}),
      limit: z.number().int().min(1).max(50).default(20),
      afterNumber: decimalId.describe("Pass nextAfterNumber from the preceding page with the same filters.").optional(),
    }),
    annotations: readOnly,
  }, ({ projectKey, workspaceId, filters, limit, afterNumber }) => result(() =>
    tackle.searchIssues(projectKey, workspaceId, filters, limit, afterNumber ? BigInt(afterNumber) : undefined)));

  server.registerTool("get_issue", {
    description: "Fetch a Tackle issue by its public project key and issue number. Returns the internal issue ID and opaque revision token needed for edits.",
    inputSchema: targetProject.extend({ number: decimalId.describe("Number in the public reference. For WEB-12, pass 12 as a string.") }),
    annotations: readOnly,
  }, ({ projectKey, workspaceId, number }) => result(() => tackle.getIssue(projectKey, BigInt(number), workspaceId)));

  server.registerTool("create_issue", {
    description: "Create an issue in a Tackle project. Defaults to Backlog, Medium priority, and AI assignee. The server allocates its reference.",
    inputSchema: targetProject.extend({ fields: issueFields.partial().required({ title: true }) }),
    annotations: write,
  }, ({ projectKey, workspaceId, fields }) => result(() => tackle.createIssue(projectKey, fields, workspaceId)));

  server.registerTool("update_issue", {
    description: "Edit selected fields on an existing issue, including moving it to another status. Omitted fields stay as saved.",
    inputSchema: targetProject.extend({
      issueId: decimalId.describe("Internal issue ID returned by get_issue."),
      revision: z.string().nullable().describe("Opaque revision from get_issue. Forward unchanged; independent field edits merge, conflicting edits return 409 Conflict."),
      changes: issueFields.partial().refine((changes) => Object.keys(changes).length > 0, "Provide at least one field to update."),
    }),
    annotations: write,
  }, ({ projectKey, workspaceId, issueId, revision, changes }) => result(() =>
    tackle.updateIssue(projectKey, issueId, revision, changes, workspaceId)));

  server.registerTool("list_ai_backlog", {
    description: "Find a project by key or name across accessible Tackle workspaces and list its AI backlog. Use the returned workspace.id and project.key for subsequent calls.",
    inputSchema: z.object({
      projectKey: projectKey.optional(),
      projectName: z.string().trim().min(1)
        .describe("Exact Tackle project name, matched without regard to case.").optional(),
      workspace: z.string().trim().min(1)
        .describe("Optional workspace name or ID. Use the returned workspace.id for subsequent pages.").optional(),
      limit: z.number().int().min(1).max(50).default(20),
      afterNumber: decimalId.describe("Pass nextAfterNumber from the previous page.").optional(),
    }).strict().refine(
      ({ projectKey, projectName }) => (projectKey === undefined) !== (projectName === undefined),
      "Provide exactly one of projectKey or projectName.",
    ),
    annotations: { readOnlyHint: true, openWorldHint: false },
  }, ({ projectKey, projectName, workspace, limit, afterNumber }) => result(() => {
    const selector = projectName === undefined ? { key: projectKey! } : { name: projectName };
    return tackle.listBacklog(selector, limit, afterNumber ? BigInt(afterNumber) : undefined, workspace);
  }));

  server.registerTool("claim_ai_issue", {
    description: "Claim an AI-assigned backlog ticket and return its description, subtasks, and attachment count. Use get_ai_issue_image to view attached images.",
    inputSchema: issueInput,
    annotations: { destructiveHint: false, openWorldHint: false },
  }, ({ projectKey, issueId, workspaceId }) => result(() => tackle.moveIssue(projectKey, issueId, "InProgress", workspaceId)));

  server.registerTool("get_ai_issue_image", {
    description: "View one image attached to an AI-assigned issue's description. Call once per image, using indices 1 through attachmentCount from claim_ai_issue.",
    inputSchema: issueInput.extend({
      attachmentIndex: z.number().int().min(1).describe("The 1-based image position on the issue."),
    }),
    annotations: { readOnlyHint: true, openWorldHint: false },
  }, ({ projectKey, issueId, workspaceId, attachmentIndex }) => withToolErrors(async () => {
    const data = await tackle.getIssueImage(projectKey, issueId, attachmentIndex, workspaceId);
    return { content: [{ type: "image", data, mimeType: "image/png" }] };
  }));

  server.registerTool("submit_ai_issue_for_review", {
    description: "After verifying your work on the claimed issue, move it from In Progress to In Review for a human reviewer.",
    inputSchema: issueInput,
    annotations: { destructiveHint: false, idempotentHint: true, openWorldHint: false },
  }, ({ projectKey, issueId, workspaceId }) => result(() => tackle.moveIssue(projectKey, issueId, "InReview", workspaceId)));

  server.registerTool("record_ai_issue_blocker", {
    description: "Append a blocker note to an AI-assigned In Progress issue's description. The issue stays In Progress.",
    inputSchema: issueInput.extend({
      blocker: z.string().trim().min(1).max(4000)
        .describe("What is blocked, what you tried, and what is needed to resume."),
    }),
    annotations: { destructiveHint: false, openWorldHint: false },
  }, ({ projectKey, issueId, blocker, workspaceId }) => result(() => tackle.recordBlocker(projectKey, issueId, blocker, workspaceId)));
  return server;
}
