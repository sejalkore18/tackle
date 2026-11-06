# Tackle MCP server

A local TypeScript MCP server that connects Codex or another stdio MCP client to
MongoDB-backed Tackle workspaces. Look up backlog tickets by project name or key
across the workspaces linked to your Tackle account.

## Set up

Use Node.js 22.9 or newer and the MongoDB replica set, sharded cluster, or Atlas
deployment used by Tackle. In Tackle, select MongoDB storage for the workspaces
you want to use and let them finish syncing.

```sh
npm ci
npm run build
cp .env.example .env
```

Set the following values in the local `.env` file.

- `TACKLE_MONGODB_URI` is the connection string for Tackle's MongoDB deployment.
  Grant the MongoDB login read access to `tackle_users.user_workspaces` and
  `tackle_users.workspace_lifecycle` for discovery. In the accessible workspace
  databases, grant read access to `projects` and `pictures` and read and update access to
  `issues` and `workspace_metadata`.
- `TACKLE_USERNAME` is your exact Tackle sign-in username. It selects your
  workspace memberships. MongoDB authenticates the connection using the URI.
- `TACKLE_WORKSPACE_ID` is an optional restriction to one workspace. Leave it
  unset to search all your linked MongoDB workspaces. Existing setups can use
  just the workspace ID and URI for single-workspace mode. The ID matches the
  database name and the `workspace_id` in Tackle's account-local
  `workspace-links.json`.

From this directory, register the server with the Codex CLI.

```sh
codex mcp add tackle -- "$(command -v node)" --env-file="$PWD/.env" "$PWD/dist/index.js"
codex mcp list
```

Open a new Codex session in the project repository. See the
[official OpenAI documentation for MCP setup](https://learn.chatgpt.com/docs/extend/mcp?surface=cli).

## Work through a project's AI backlog

The [work skill](skills/work/SKILL.md) processes the project's AI-assigned
backlog one ticket at a time, starting with the highest priority. To use it
across projects, copy the skill folder into your personal Codex skills directory
once.

```sh
mkdir -p ~/.agents/skills
cp -R skills/work ~/.agents/skills/
```

Open Codex in the project's code repository and enter `$work sm-tracker` or
`$work "My Project"` to invoke the skill explicitly. A standalone request
such as `work sm-tracker` can also select the skill when the project is clear.
When multiple workspaces have a matching project, select one with
`$work sm-tracker --workspace "Personal"` or use the workspace ID.
Codex submits verified work to **In Review**. When a ticket is blocked, Codex
appends a blocker note to its description, leaves it **In Progress**, and
continues with independent tickets.

## MCP tools

1. Call `list_ai_backlog` with `projectName` or `projectKey`. It lists tickets
   assigned to the built-in `AI` assignee in Backlog, sorted by ticket number.
   Supply `workspace` to limit lookup to a workspace by name or ID. For
   subsequent pages, pass the returned `workspace.id` as `workspace` and
   `nextAfterNumber` as `afterNumber`.
2. Call `claim_ai_issue` with the returned `workspace.id` as `workspaceId`,
   along with `projectKey` and `issueId`. A successful claim moves the ticket
   to **In Progress** and returns its description, subtasks, and attachment count.
3. Call `get_ai_issue_image` with the same workspace, project, and issue
   identifiers and an `attachmentIndex` from 1 through the attachment count.
   Each call returns one synced PNG as an image for Codex to inspect. The
   `$work` skill opens these images before implementation.
4. Once the work is implemented and verified, call
   `submit_ai_issue_for_review` with the same workspace, project, and issue IDs.
   The ticket moves to **In Review** for a human to review and close.
5. If work or verification is blocked, call `record_ai_issue_blocker` with
   `workspaceId`, `projectKey`, `issueId`, and a `blocker` note. The tool
   appends the note to the existing description and keeps the ticket **In Progress**.

The MCP server handles the ticket workflow when called by the client. Tackle
loads updates on its next account refresh. Each update keeps the saved issue
order and writes the issue and workspace revision in the same transaction, so a
stale desktop save triggers Tackle's existing sync conflict handling.

## Verify

`npm test` builds the server and tests MCP tool discovery over stdio. Set
`TACKLE_TEST_MONGODB_URI` to a **disposable test replica set** to also exercise
the workflow against MongoDB. The integration tests create and drop randomly
named workspace databases and remove their temporary account records.
