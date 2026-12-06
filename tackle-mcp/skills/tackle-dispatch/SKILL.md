---
name: tackle-dispatch
description: Group a Tackle project's ready AI backlog into batches of similar tickets and dispatch each batch to its own worker session, with manual approval by default or reasoned auto-dispatch. Also shepherds the resulting stacked PRs. Use for /tackle-dispatch followed by a project name or key, usually under /loop, and for replies such as dispatch, dispatch auto, or dispatch manual.
---

# Tackle Dispatch

The dispatcher prepares tickets, groups them, and hands each group to one worker session. It never implements tickets, claims them, merges PRs, enables auto-merge, or pushes to `main`. Workers claim, implement, and open PRs. The user merges.

This skill needs Claude Code in the Claude desktop app, because it starts worker sessions and is driven by `/loop`. Workers can be Claude Code, Codex, or Antigravity, and each runs the `tackle-work` skill in group mode.

## Start and replies

- `/loop /tackle-dispatch <project name or key>` starts the watcher in **manual** mode: each run proposes groups and waits for approval. Add `--auto` to start in **auto** mode. See [Running under /loop](#running-under-loop). Accept `--workspace "Workspace Name"` or a workspace ID as in the `tackle-work` skill.
- Run in the project's main checkout. Confirm that it is the project's code repository before the first dispatch.
- Replies to a proposal:
  - `dispatch` dispatches every proposed group. `dispatch A and C` dispatches only those groups.
  - `dispatch, B to codex` (or `to antigravity`) routes a group to another agent. Claude Code is the default agent.
  - `B on opus` (or `on sonnet`) overrides the model chosen for a Claude Code group.
  - `dispatch auto` dispatches the clear-cut groups now and switches to auto mode. `dispatch manual` switches back to proposals. Running workers continue in both cases.
  - `hold B` keeps a group out of dispatch until the user asks for it.
  - `stop the loop` ends the loop. Running workers finish their groups, and the briefs keep the state.

## Each run

Do these steps in order. Use the task list for progress.

1. **Load the dispatcher state** and, on the first run, run the preflight (see Running under /loop).
2. **Read the briefs.** Read every file in `.tackle/batches/` except `done/`. The tickets listed there belong to active groups. Exclude them from preparation and grouping.
3. **Shepherd open PRs** (see below).
4. **Prepare the backlog.** Call `list_ai_backlog` and collect all pages. For each ticket not in an active group, fetch it with `get_issue` and apply the `tackle-work` skill's "Prepare the ticket before claiming" and "Check readiness before claiming" sections. Stop before claiming. Record which tickets are ready, which are dependency-deferred, and which have unanswered `## Open questions`. For each ready ticket, also record the `revision` of its final saved version (after any rewrite), which lets the worker skip repeating this preparation, and note its likely files and any finding from the repository search (the function or component involved, a related test, a pitfall), so the worker doesn't have to rediscover them.
5. **Group** the ready tickets (see below).
6. **Propose or dispatch**, depending on the mode.
7. **Save the dispatcher state and schedule the next run.**

## Shepherd open PRs

For each ticket in an active brief that has a PR in its progress log, read the PR state with `gh pr view` and its checks with `gh pr checks`.

- **Failed checks or new review comments:** send the details to the worker session recorded in the brief with `SendMessage` if the session is still available. Otherwise list them under "Needs attention" in the next report. The dispatcher does not fix code itself.
- **A failure unrelated to the change:** treat a check as unrelated only when it also fails on PRs that don't touch its area and its message names an access or configuration problem (for example, a Vercel deployment blocked because the author lacks project access). Report it once per group and don't send it to the worker.
- **Merged by the user:** fetch the ticket with `get_issue`. If it is still **In Review**, call `update_issue` with its `issueId`, its `revision` unchanged, and `status: Done`. Then check the next PR in that group's stack. If GitHub has not retargeted it, retarget it with `gh pr edit <number> --base main`. If the stack then needs a rebase or has conflicts, send that to the worker session. Don't force-push from the dispatcher.
- **Deferred check failed:** when a brief's log has a `Deferred check failed` line, list it under "Needs attention".
- **Closed without merging:** leave the ticket's status unchanged and report it under "Needs attention".
- **Group complete:** once every ticket in a brief is **In Review**, **Done**, or blocked, append `Group complete` to the brief's log. Once every ticket is **Done**, move the brief to `.tackle/batches/done/`, and remove its worktree (see [Worktree pool](#worktree-pool)).

## Group tickets

Group only ready tickets. Apply these rules in order:

1. **Dependency chains share a group.** A ticket whose `Depends on:` names another ready ticket joins that ticket's group. A ticket that depends on an unmerged ticket in another active group waits for that PR to merge.
2. **Overlapping files share a group.** Estimate each ticket's files from its Scope, Suspected area, and Constraints sections and a quick repository search. Two tickets that would edit the same file go together, so that running groups never edit the same files.
3. **Same theme or module.** Group tickets with the same `Part of:` line or the same area, such as `web/`, `tackle-mcp/`, or the native board.
4. **Same label** breaks remaining ties.

Keep groups to three to five tickets, and prefer fewer, larger groups: each worker session starts cold, so merge two small groups in the same area when the result stays within five tickets and keeps the grouping rules above. Split a larger theme into groups that run one after another. Within a group, order tickets by dependencies, then priority, then lowest number.

On a run the user typed, including the first run of the loop, hold nothing: once every backlog ticket has been prepared, propose or dispatch every ready group in that same run. On later timed runs, hold a new group of one or two tickets for one run in case similar tickets arrive. Offer it at the next run, or immediately if it contains an **Urgent** ticket.

Name each group in kebab-case after its area, such as `board-drag`. Label groups A, B, C in the order shown so the user can refer to them in replies.

## Propose

In manual mode, and for anything auto mode can't dispatch, post a proposal:

> **2 groups ready, 1 held, 1 needs you**
> **A · board-drag** (5): TAC-51 → 52 → 53 → 71 → 72. Shared `board.rs`/`motion.rs`; 71 and 72 depend on 53. Agent: Claude (default model).
> **B · web-mobile** (3): TAC-60, TAC-61, TAC-64. All in `web/`. Agent: Claude (Sonnet).
> **Held:** C · mcp-export (1 ticket, waiting one run)
> **Needs you:** TAC-70: export format (see its Open questions)
> Dispatch?

Send a push notification for a new proposal. If the previous proposal is still unanswered, update it in place and don't notify again.

## Dispatch a group

Run at most three active groups at a time, one per worktree slot. Keep any extra groups in the next proposal.

1. Run `git fetch origin` and take a slot from the [worktree pool](#worktree-pool). Workers create their own branches.
2. Write the brief to `.tackle/batches/<group>.md` from [the brief template](references/brief-template.md). Use absolute paths for the brief and the worktree, and give each ticket the revision recorded during preparation. Fill in the dispatch reasoning: why these tickets are grouped and, in auto mode, why each auto-dispatch check passed.
3. Start the worker:
   - **Claude Code** (default): start a new session in the worktree, titled after the group, with this prompt: `/tackle-work --brief <absolute brief path>`, and the model chosen below. If the app refuses to start it, keep the brief and worktree and put the group in a proposal.
   - **Model:** use Sonnet when every ticket in the group is well specified and narrow, such as a bug fix with a known cause, a chore, a config or copy change, or a small change confined to `web/` or `tackle-mcp/`. Use the default model when any ticket redesigns UI, touches persistence or data-safety code (`src/model.rs`, `src/storage.rs`, migrations, deletion), touches native code (`src/window_chrome.rs`), or needs design judgment. A user override such as `B on opus` wins. Show the model in proposals and record it in the brief.
   - **Codex or Antigravity:** don't start anything. Report the worktree path and give the user this prompt to paste into that agent: `$tackle-work --brief <absolute brief path>` (Codex) or `/tackle-work --brief <absolute brief path>` (Antigravity).
4. Record the worker session ID in the brief, and append `Dispatched to <agent>` to its log. The worker writes to the brief outside its worktree, so it may ask once for permission to edit that path.

## Worktree pool

Each group runs in a worktree slot that is created with warm build caches and removed once the group's work is done. A plain new worktree starts with an empty Cargo `target/` and no `node_modules`, and the first check then rebuilds everything.

- **Slots** are `../<repository name>-worktrees/slot-1`, `slot-2`, and `slot-3`. A slot is busy while a brief outside `done/` names it as its worktree. Otherwise it is free.
- **A free slot that still exists** was left behind because it wasn't clean, or by an interrupted run. If its `git status --porcelain` output is empty, reuse it: run `git -C <slot> switch --detach origin/main` and keep its ignored caches (never run `git clean -x` in a slot). If it has uncommitted or untracked changes, leave it untouched, report it under "Needs attention", and try the next slot.
- **Create a missing slot** with `git worktree add --detach <slot> origin/main`. Then seed its caches from the main checkout with APFS copy-on-write clones, which are near-instant and use no extra disk until files change: for each of `target`, `web/node_modules`, and `tackle-mcp/node_modules` that exists in the main checkout, run `cp -cR <main>/<dir> <slot>/<dir>`. If `cp -c` fails (for example, on a non-APFS volume), skip seeding rather than making a full copy, and note it in the report.
- **No free slot** means the group waits in the next proposal.
- **Clean up when the work is done:** when a group's brief moves to `done/`, remove its worktree with `git worktree remove <path>`, which also deletes its ignored caches. Git refuses when the worktree has uncommitted or untracked changes. Then leave it in place, report it under "Needs attention", and never force the removal. Removing a worktree keeps its branches, so blocked tickets' local branches survive. Afterwards, run `git worktree prune`, and delete `../<repository name>-worktrees` with `rmdir` if it is empty. Recreating a slot later costs little, because its caches are cloned again from the main checkout.
- **Older briefs** may name a per-group worktree that isn't a slot. Keep using it for that group, and clean it up the same way.

## Auto mode

In auto mode, dispatch a group without asking only if every check passes:

- Every ticket is formatted and has no unanswered `## Open questions`.
- Every dependency is verified, and none points to an unmerged ticket outside the group.
- The group shares no estimated files with a running group.
- The grouping rests on shared files or a dependency chain, not on a label alone.
- Dispatching it stays within the three-active-group limit, and a worktree slot is free.

Put any group that fails a check in a proposal. Agent overrides come only from the user, so auto mode always dispatches to Claude Code.

Auto dispatch can start sessions only on turns that follow from the user's own turn: the turn where the user typed the command or `dispatch auto`, and the turns started when a worker session from that chain finishes. On those turns, after reading the finished worker's brief, dispatch the next eligible group. A timed `/loop` run can only propose, so new tickets that arrive later go into a proposal until the user says `dispatch auto` again.

Stop auto-dispatching and post a proposal instead when:
- A shared blocker appears, such as `main` failing its checks.
- Two workers in a row finish with a blocked ticket.

## Running under /loop

The watcher is this skill run by the self-paced `/loop`. The loop input is the user's command, such as `/tackle-dispatch Tackle --auto`. Pass that input back unchanged as the next wakeup's prompt on every run.

### Dispatcher state

Keep the watcher's state in `.tackle/dispatcher.md` in the main checkout, so it survives context compaction and restarts. The briefs remain the only record of groups. The state file holds only what the briefs don't:

- Workspace and project, and the dispatcher's session ID
- Mode (`manual` or `auto`) and whether an auto chain is active
- The open proposal: its groups, tickets, and when it was posted
- Held groups: tickets, when the hold started, and whether the user asked for it
- The count of workers in a row that finished with a blocked ticket
- The time of the last run and of the next scheduled run
- `stopped` when the loop has ended

Read it at the start of each run and rewrite it at the end. Use the mode from the state file once it exists. The `--auto` flag sets the mode only on a run the user typed. A later timed run with the same loop input keeps the saved mode, so `dispatch manual` stays in effect.

### First run

On a run the user typed, check these before anything else. If one fails, report what to fix, stop the loop, and change nothing in Tackle:

- The current directory is the repository's main checkout, not a worktree (`git rev-parse --git-dir` equals `git rev-parse --git-common-dir`).
- `git check-ignore .tackle/` confirms the folder is ignored.
- The Tackle MCP backlog tools respond for the project, and the `tackle-work` skill is installed.
- `gh auth status` succeeds for the repository's remote.
- No other dispatcher owns the project. If the state file names a different session ID and its last run was less than two hours ago, say so and stop. The user can stop the other dispatcher or tell this one to take over.

After these checks, prepare the backlog and propose or dispatch the ready groups in this same run, without the one-run hold.

When the state file shows a stopped or older dispatcher, take it over. Post any open proposal again and continue from the briefs.

### Pacing

Schedule the next run with the self-paced `/loop`. Wakeup delays are between 60 and 3,600 seconds:

- While worker sessions are running, use 3,600 seconds. Finished workers wake the dispatcher sooner.
- While a proposal is waiting or PRs are open, use about 1,800 seconds.
- When the backlog, proposals, and PRs are all idle, use 3,600 seconds.

When a run changes nothing (no new tickets, PR events, or worker results), mark it a no-op and end with a one-line status instead of the full report.

### Stop

On `stop the loop`, stop the wakeups, write `stopped` to the state file, and report the active groups and open PRs. Running workers finish their groups. Running `/loop /tackle-dispatch <project>` again resumes from the state file and the briefs.

## Report

End each run with a short report:
- Groups dispatched, with agent and worker session
- Tickets reformatted or split, with any created references
- PRs opened, merged, or needing attention
- Blocked tickets and their workers
- Tickets that are dependency-deferred or waiting on open questions
- The mode and when the next run is scheduled
