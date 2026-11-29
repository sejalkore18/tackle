# Tackle MCP server

A local TypeScript MCP server that connects Codex or another stdio MCP client to
MongoDB-backed Tackle workspaces. Find projects and issues, manage tickets,
and process the AI backlog across the workspaces linked to your account.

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
  databases, grant read access to `projects`, `pictures`, `issues`, and
  `workspace_metadata`. Issue edits and AI backlog actions also need update
  access to `issues` and `workspace_metadata`. Issue creation needs insert
  access to `issues` and update access to `projects`.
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

## Tackle Create

Install the [tackle-pm skill](skills/tackle-pm/SKILL.md) after building the
server. Run these commands from the `tackle-mcp` directory.

```sh
npm run build
mkdir -p ~/.agents/skills
cp -R skills/tackle-pm ~/.agents/skills/
```

In a new Codex session with the Tackle MCP server connected, try
`$tackle-pm find high-priority issues in Website assigned to AI` or
`$tackle-pm move WEB-42 to In Review`. The skill can also select automatically
for Tackle project and issue management requests.

- `search_projects` finds projects and returns workspace IDs and assignee options.
- `search_issues` lists a project's issues with text and field filters. Pass
  `nextAfterNumber` as `afterNumber` to continue a search.
- `get_issue` reads a ticket by its public issue number and returns its
  internal ID and an opaque issue revision token.
- `create_issue` assigns the next project issue number and appends the issue
  to the workspace's saved order in the same transaction.
- `update_issue` patches the specified fields, including status, using the
  revision from `get_issue` to merge independent field edits and reject conflicting edits.

The request/response shapes are unchanged. **Revision semantics changed:** forward
the `revision` string unchanged; it now contains scoped field fingerprints rather
than a bare workspace revision (including for legacy workspaces without a revision).
Old bare workspace revisions and `null` remain accepted with the previous strict
workspace check. Tokens work across connector instances and contain no description
or attachment contents. Subtasks remain one replacement field.

The merge rule matches desktop drafts: unchanged fields retain the latest saved
value; independent edits merge; identical edits succeed; different edits to the
same field fail atomically with `409 Conflict` and the field names. This connector
uses stdio, so conflicts are MCP `isError` tool results with `409 Conflict` text,
not HTTP responses. Refetch and review before retrying a conflict. AI claim/review
and blocker actions continue to read and guard their state within one transaction.

## Tackle Work

The [work skill](skills/work/SKILL.md) implements one AI-assigned issue or
processes a project's AI-assigned backlog one issue at a time, starting with
the highest-priority ready issue. To use it across projects, copy the skill
folder into your personal Codex skills directory once.

```sh
mkdir -p ~/.agents/skills
cp -R skills/work ~/.agents/skills/
```

Open Codex in the project's code repository. Enter `$work TAC-42` to implement
one issue or `$work "My Project"` to process its backlog. A standalone command
such as `work sm-tracker` also works when it clearly identifies the target. If
multiple workspaces match, add `--workspace "Personal"` or supply a workspace ID.
Before claiming, the worker rewrites a ticket that does not meet the issue
standard (title, template headings, acceptance criteria, size limits, and type
label), splitting it if it holds independent outcomes. It keeps the original
request, leaves tickets that need a decision in **Backlog** under
`## Open questions`, and skips this step with `--no-format`. The skill ships its
own copy of the issue standard; keep `skills/work/references/issue-standard.md`
identical to the `tackle-pm` copy.
The worker checks `Depends on: TAC-41` declarations before claiming an issue
and defers it if the prerequisite deliverable is unavailable.

With `$work --brief <path>`, the worker runs in group mode for a brief written
by the dispatch skill. It works the listed tickets in order in the brief's
worktree, opens one draft PR per ticket stacked on the previous one, adds the PR
link to each ticket before submitting it, and appends progress to the brief.
It never merges.
Codex checks off verified subtasks and submits verified tickets to **In Review**.
When a ticket is blocked, Codex
appends a blocker note to its description, leaves it **In Progress**, and
continues with independent tickets.

## Tackle Dispatch

The [tackle-dispatch skill](skills/tackle-dispatch/SKILL.md) runs a project's
AI backlog through parallel workers. It formats and readiness-checks tickets,
groups three to five similar tickets (dependency chains and shared files stay
together), and starts one worker session per group in its own worktree. Workers
open a stack of draft PRs, one per ticket. The dispatcher never merges; it marks
tickets Done after you merge and retargets the rest of the stack. It needs
Claude Code in the Claude desktop app, plus the work skill for its workers.

```sh
mkdir -p ~/.claude/skills
cp -R skills/tackle-dispatch skills/work ~/.claude/skills/
```

From the project's main checkout, enter `/loop /tackle-dispatch Tackle`. Each
run proposes groups and waits for a reply such as `dispatch`,
`dispatch, B to codex`, or `hold B`. Start with `--auto`, or reply
`dispatch auto`, to have Claude dispatch clear-cut groups itself. Auto mode can
start sessions only in a chain that follows your own command, so tickets added
later go back to a proposal. Codex and Antigravity groups get a worktree and a
prompt to paste into that agent. Group briefs, including each worker's progress
log, live in the gitignored `.tackle/batches/` folder.

The watcher keeps its own state (mode, open proposal, held groups) in
`.tackle/dispatcher.md`. On its first run it checks that it's in the main
checkout, that `.tackle/` is ignored, that the MCP tools, the work skill and
`gh` are available, and that no other dispatcher owns the project. Reply
`stop the loop` to stop; running `/loop /tackle-dispatch Tackle` again resumes
from the state file and the briefs.

## AI backlog MCP tools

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
4. To check off verified subtasks, fetch the current ticket with `get_issue`
   and pass its internal ID and revision to `update_issue`. Send the full
   current subtask list with only the verified items newly marked complete.
   Refetch after a conflict before retrying.
5. Once the work is implemented and verified, call
   `submit_ai_issue_for_review` with the same workspace, project, and issue IDs.
   The ticket moves to **In Review** for a human to review and close.
6. If work or verification is blocked, call `record_ai_issue_blocker` with
   `workspaceId`, `projectKey`, `issueId`, and a `blocker` note. The tool
   appends the note to the existing description and keeps the ticket **In Progress**.

The MCP server handles the ticket workflow when called by the client. Tackle
loads updates on its next account refresh. Edits preserve the saved issue order and write the issue and workspace
revision in the same transaction. Desktop uploads merge against their last synced
snapshot and still compare the workspace revision transactionally, so a racing
writer cannot be overwritten. Conflicting local values and remote-value previews
remain available across restarts until the user explicitly retries. Older pending
caches without a common ancestor require review rather than guessing which edits
are independent.

## Verify

`npm test` builds the server, tests field concurrency checks and MCP tool discovery
over stdio. Set
`TACKLE_TEST_MONGODB_URI` to a **disposable test replica set** to also exercise
the workflow against MongoDB. The integration tests create and drop randomly
named workspace databases and remove their temporary account records.
