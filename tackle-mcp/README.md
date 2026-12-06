# Tackle MCP server

A local stdio MCP server that connects Codex, Claude Code, and Antigravity to
MongoDB-backed Tackle workspaces, plus skills for managing tickets and working
the AI backlog.

## Set up

Requires Node.js 22.9+ and the MongoDB deployment Tackle syncs to (replica set,
sharded cluster, or Atlas). In Tackle, switch the workspaces to MongoDB storage
and let them finish syncing.

```sh
npm ci
npm run build
cp .env.example .env
```

Set these in `.env`:

| Variable | Purpose |
|---|---|
| `TACKLE_MONGODB_URI` | Connection string. Needs read access to `tackle_users.user_workspaces` and `tackle_users.workspace_lifecycle`, and read on `projects`, `pictures`, `issues`, `workspace_metadata` in each workspace database. Edits and AI backlog actions need update on `issues` and `workspace_metadata`; issue creation needs insert on `issues` and update on `projects`. |
| `TACKLE_USERNAME` | Your exact Tackle sign-in username; selects your workspace memberships. |
| `TACKLE_WORKSPACE_ID` | Optional. Restricts the server to one workspace (its database name). |

### Register the server

Run from this directory for each agent you use. Re-register if the repository moves.

```sh
codex mcp add tackle -- "$(command -v node)" --env-file="$PWD/.env" "$PWD/dist/index.js"
claude mcp add --scope user tackle -- "$(command -v node)" --env-file="$PWD/.env" "$PWD/dist/index.js"
agy mcp add tackle -- "$(command -v node)" --env-file="$PWD/.env" "$PWD/dist/index.js"
```

Check with `codex mcp list`, `claude mcp list`, or `agy mcp list`, then start a
new session.

### Install the skills

| Agent | Skills directory | Skills |
|---|---|---|
| Codex | `~/.agents/skills` or `~/.codex/skills` | `tackle-pm`, `tackle-work` |
| Claude Code | `~/.claude/skills` | `tackle-pm`, `tackle-work`, `tackle-dispatch` |
| Antigravity | `~/.gemini/config/skills` | `tackle-pm`, `tackle-work` |

```sh
cp -R skills/tackle-pm skills/tackle-work ~/.agents/skills/
cp -R skills/tackle-pm skills/tackle-work skills/tackle-dispatch ~/.claude/skills/
cp -R skills/tackle-pm skills/tackle-work ~/.gemini/config/skills/
```

Create the directories first if they don't exist, and re-copy after pulling
skill changes. Codex invokes skills as `$tackle-work`; Claude Code and
Antigravity as `/tackle-work`.

## Skills

**[tackle-pm](skills/tackle-pm/SKILL.md)** finds projects and issues, drafts
tickets to the [issue standard](skills/tackle-pm/references/issue-standard.md),
and creates, edits, or moves them. Try `$tackle-pm move WEB-42 to In Review`.

**[tackle-work](skills/tackle-work/SKILL.md)** implements AI-assigned tickets:
`$tackle-work TAC-42` for one issue, `$tackle-work "My Project"` for the backlog
in priority order. It first rewrites tickets that miss the issue standard (skip
with `--no-format`), checks `Depends on:` lines, then claims, implements,
checks off verified subtasks, and submits to **In Review** or records a blocker.
With `--brief <path>` it works a dispatched group as a stack of draft PRs. It
keeps its own copy of the issue standard; keep it identical to the `tackle-pm` copy.

**[tackle-dispatch](skills/tackle-dispatch/SKILL.md)** (Claude Code only) runs
the backlog through parallel workers. Start it from the main checkout with
`/loop /tackle-dispatch Tackle`. It groups three to five related tickets, proposes
them, and on `dispatch` (or automatically with `--auto`) starts one worker
session per group in its own worktree, seeded with copy-on-write clones of the
main checkout's build caches and removed once the group's tickets are Done. Reply `dispatch, B to codex` to route a
group elsewhere, `B on opus` to override the worker model, `hold B` to wait, or `stop the loop` to stop. It never merges:
after you merge, it marks tickets Done and retargets the stack. Briefs live in
`.tackle/batches/` and watcher state in `.tackle/dispatcher.md` (both gitignored).

## Tools

| Tool | Does |
|---|---|
| `search_projects` | Finds projects; returns workspace IDs and assignee options. |
| `search_issues` | Lists a project's issues with filters; page with `afterNumber`. |
| `get_issue` | Reads a ticket by number; returns its internal ID and revision. |
| `create_issue` | Creates a ticket with the next project number. |
| `update_issue` | Patches fields, including status, against a `revision`. |
| `list_ai_backlog` | Lists Backlog tickets assigned to the built-in `AI`. |
| `claim_ai_issue` | Moves an AI ticket to **In Progress** and returns its details. |
| `get_ai_issue_image` | Returns one attached PNG by `attachmentIndex`. |
| `submit_ai_issue_for_review` | Moves a claimed ticket to **In Review**. |
| `record_ai_issue_blocker` | Appends a blocker note; the ticket stays **In Progress**. |

Pass `revision` from `get_issue` unchanged. Independent field edits merge;
conflicting edits to the same field fail atomically with a `409 Conflict` tool
error naming the fields, so refetch before retrying. `subtasks` replaces the
whole list. Older bare workspace revisions and `null` still use the strict
workspace check. Tackle picks up changes on its next account refresh.

## Verify

`npm test` builds the server and tests concurrency checks and stdio tool
discovery. `npm run test:mongodb` also runs the MongoDB workflow tests against a
throwaway in-memory replica set (`scripts/mongodb-suite.mjs`), so use it before
changing MongoDB behavior. To use your own **disposable** replica set instead,
set `TACKLE_TEST_MONGODB_URI` and run `npm test`; the tests create and drop
their own databases.

Don't write ad-hoc runners that start mongod and then call `spawnSync` or
`execSync`. A blocked event loop stops draining mongod's log pipes, mongod
stalls, and later tests time out. Keep the test process asynchronous, as the
script does.
