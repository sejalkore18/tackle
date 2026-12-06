# Group brief template

The dispatcher writes one brief per group to `.tackle/batches/<group>.md` in the project's main checkout. The brief is the group's only record. Workers and the dispatcher both read it, and workers append to its progress log. Copy the template below and fill in every `<placeholder>`.

```markdown
# Group: <group>

- Workspace: <workspace name> (<workspace ID>)
- Project: <project name> (<project key>)
- Agent: <Claude Code | Codex | Antigravity>
- Model: <Sonnet | default, for Claude Code; "n/a" for other agents>
- Worker session: <Claude Code session ID, or "started by user" for other agents>
- Worktree: <absolute worktree slot path, e.g. /path/to/<repository>-worktrees/slot-1>
- Brief: <absolute path of this file>
- Dispatched: <YYYY-MM-DD HH:MM local time>, <manual | auto>

## Tickets

Work these in order:

1. <KEY-N> <title> (<label>, <priority>)
   - Revision: <opaque revision of the prepared ticket>
   - Likely files: `<path>`, `<path>`
   - Notes: <findings from preparation: the function or component involved, a related test, a pitfall; "none" if nothing beyond the ticket>
2. <KEY-N> <title> (<label>, <priority>)
   - Revision: <...>
   - Likely files: `<path>`
   - Notes: <...>

## Dispatch reasoning

<Why these tickets are grouped: shared files, dependency chain, or theme. Estimated shared files: `<path>`, `<path>`. In auto mode, note why each auto-dispatch check passed.>

## Worker instructions

Run the `tackle-work` skill in group mode with this brief: `--brief <absolute path of this file>`. Work only in the worktree above. Never merge a PR, enable auto-merge, or push to `main`; the user merges.

## Progress log

- <YYYY-MM-DD HH:MM> Dispatched to <agent>
```

Workers append to the progress log in the format the `tackle-work` skill's group mode defines, for example:

```markdown
- 2026-11-29 14:02 TAC-51 claimed (fix/tac-51-drag-ghost-flicker)
- 2026-11-29 14:40 TAC-51 PR #45 opened, submitted for review
- 2026-11-29 15:30 TAC-72 blocked: needs a drag-cancel snapshot scene (local branch fix/tac-72-cancel-feedback)
- 2026-11-29 15:31 Worker finished: 4 in review, 1 blocked, 0 skipped
```
