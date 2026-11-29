# Group brief template

The dispatcher writes one brief per group to `.tackle/batches/<group>.md` in the project's main checkout. The brief is the group's only record. Workers and the dispatcher both read it, and workers append to its progress log. Copy the template below and fill in every `<placeholder>`.

```markdown
# Group: <group>

- Workspace: <workspace name> (<workspace ID>)
- Project: <project name> (<project key>)
- Agent: <Claude Code | Codex | Antigravity>
- Worker session: <Claude Code session ID, or "started by user" for other agents>
- Worktree: <absolute worktree path>
- Brief: <absolute path of this file>
- Dispatched: <YYYY-MM-DD HH:MM local time>, <manual | auto>

## Tickets

Work these in order:

1. <KEY-N> <title> (<label>, <priority>)
2. <KEY-N> <title> (<label>, <priority>)

## Dispatch reasoning

<Why these tickets are grouped: shared files, dependency chain, or theme. Estimated shared files: `<path>`, `<path>`. In auto mode, note why each auto-dispatch check passed.>

## Worker instructions

You are the only worker for this group. Work in the worktree above and follow the repository's AGENTS.md.

1. For each ticket in order, use the `work` skill in single-issue mode with this workspace and project. It confirms readiness, claims the ticket, and implements and verifies it. If a ticket isn't ready or was claimed elsewhere, log why and continue with the next ticket.
2. Branches: create `<type>/<key>-<short-description>` from the label (`feature` → `feat`, `bug` → `fix`, `refactor`, `chore`, `research` → `docs`). Base the first ticket's branch on `origin/main` and each later ticket's branch on the previous ticket's branch, so the PRs form a stack.
3. After the ticket's checks pass and before `submit_ai_issue_for_review`:
   - Commit with a Conventional Commit message from the ticket title, and push the branch.
   - Open a draft PR with `gh pr create --draft`, based on `main` for the first ticket and on the previous ticket's branch after that. Use the ticket title in commit format as the PR title. Reference the ticket, and put `Depends on: #<previous PR>` in the body for stacked PRs.
   - Fetch the ticket, then call `update_issue` with its `revision` unchanged to append `PR: <url>` to the description.
4. Then submit the ticket for review or record a blocker as the `work` skill describes. A blocked ticket doesn't stop the group. Base the next ticket on the last branch that passed.
5. Never merge a PR, enable auto-merge, or push to `main`. The user merges.
6. Append to the progress log after every claim, PR, submission, and blocker. When the dispatcher sends CI failures or review comments, fix them on that ticket's branch, push, rebase the branches stacked on it, and log the fix.
7. When all tickets are handled, append `Worker finished` with a one-line summary.

## Progress log

- <YYYY-MM-DD HH:MM> Dispatched to <agent>
```

Use one log line per event in the form `- <YYYY-MM-DD HH:MM> <KEY-N> <event>`, for example:

```markdown
- 2026-11-29 14:02 TAC-51 claimed
- 2026-11-29 14:40 TAC-51 PR #45 opened (fix/tac-51-drag-ghost-flicker)
- 2026-11-29 14:41 TAC-51 submitted for review
- 2026-11-29 15:30 TAC-72 blocked: needs a drag-cancel snapshot scene
- 2026-11-29 15:31 Worker finished: 4 in review, 1 blocked
```
