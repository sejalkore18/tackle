import { McpServer, type CallToolResult } from "@modelcontextprotocol/server";
import * as z from "zod/v4";
import { WorkflowError, workspaceIdPattern, type Tackle } from "./tackle.js";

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

async function withToolErrors(run: () => Promise<CallToolResult>): Promise<CallToolResult> {
  try {
    return await run();
  } catch (error) {
    const message = error instanceof WorkflowError
      ? error.message
      : "Tackle could not confirm the database operation. Check MongoDB connectivity, workspace permissions, and transaction support. Verify the ticket status before retrying.";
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
    instructions: "List AI backlog issues for the project and claim each issue before starting work on it. Submit verified work to In Review. If work or verification is blocked, record the blocker in the description and leave the issue In Progress.",
  });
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
