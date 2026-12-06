---
name: tackle-work
description: Implement an AI-assigned Tackle backlog issue or work through a project's AI backlog, first bringing any under-specified ticket up to the issue standard. Use for $tackle-work TAC-42, $tackle-work followed by a project name or key, or an equivalent standalone tackle-work command.
---

# Tackle Work

## Select the work

Use `$tackle-work <issue reference>` for one issue or `$tackle-work <project name or key>` for a project backlog. A standalone `tackle-work` command also works when the argument clearly identifies a Tackle issue or a Tackle project. Project names may be quoted. Ask for the target if missing. Both modes accept `--workspace "Workspace Name"` or a workspace ID, and `--no-format` to work tickets exactly as written. If multiple workspaces match, show the matches and ask the user to choose. Confirm the target project's code repository before claiming an issue.

- **Single issue**, for example `$tackle-work TAC-42`. Resolve the exact project key with `search_projects`, passing any workspace selector as `workspace`. Read the issue with `get_issue`, passing the resolved `workspaceId`, `projectKey`, and number as a decimal string. Prepare the ticket and apply the readiness checks below. Report why the issue cannot be claimed if it is missing, ineligible, or waiting on a dependency. End after this issue's outcome. Leave other tickets in the queue, including any prerequisites.
- **Project backlog**, for example `$tackle-work Tackle`. Call `list_ai_backlog` with `projectName` or `projectKey` and any `workspace` selector. If a lookup by name finds no project and the argument could be a key, try it as `projectKey`. Keep the returned `workspace.id` and `project.key` for this queue. Collect all pages via `nextAfterNumber` and `afterNumber`. Consider candidates in priority order (Urgent, High, Medium, Low, None), breaking ties by lowest issue number. Fetch each candidate with `get_issue` and prepare it before attempting to claim it. Track issues already handled in this run so they are not claimed again.
- **Group brief**, for example `$tackle-work --brief /path/to/.tackle/batches/board-drag.md`. Work the tickets listed in a brief written by the `tackle-dispatch` skill, in the listed order, as one stack of PRs. Follow [Group mode](#group-mode) as well as the sections below.

## Prepare the ticket before claiming

Confirm the issue is assigned to built-in `AI` and in **Backlog** before changing it. Skip this section with `--no-format`. Otherwise, check the ticket against the [issue standard](references/issue-standard.md):

- The title is a specific imperative of at most 70 characters.
- The description uses the headings for its type (feature, refactor, or chore; bug; or research spike), has `## Acceptance criteria` or `## Done when` checkboxes a reviewer can evaluate, and is at most 2,000 characters.
- Any subtasks meet the count and length limits, and the issue has a type label that follows the project's conventions.

Leave a ticket that meets the standard unchanged. Otherwise, rewrite it before the readiness checks:

1. Draft from the saved title, description, and subtasks plus repository evidence. Keep the requester's intent and scope. Carry over every fact, `Depends on:` and `Part of:` line, and saved subtask with its `done` flag. Label inferences as hypotheses and add no requirements the original does not support. Quote the original title and description under a final `## Original request` heading when the result fits the description limit. Otherwise include the original text in the run report.
2. If verifiable acceptance criteria need a decision only the user can make, save the formatted draft with the question under `## Open questions` and leave the issue in **Backlog**. Treat a ticket with unanswered `## Open questions` as not ready, report it, and continue with other candidates in backlog mode.
3. If the ticket contains independent outcomes or still exceeds a limit, split it as the standard describes. Keep the first outcome on this issue so its ID and number stay stable. Search the project for duplicates, then create the remaining issues with `create_issue` in dependency order, using the same priority, the built-in `AI` assignee, **Backlog**, and `Depends on:` lines where real prerequisites exist. Work only this issue in the current pass.
4. Save with `update_issue`, passing the fetched internal `issueId`, its opaque `revision` unchanged, and only the changed title, description, or subtasks, plus a label only when the issue has none. Preserve status, priority, assignee, estimate, cycle, and starred. On `409 Conflict` or an uncertain outcome, refetch. Rebuild once from the fresh content if the issue is still assigned to `AI` and in **Backlog**. Otherwise leave it as saved and report it.
5. Refetch the issue with `get_issue` and use the saved version for the readiness checks, since the rewrite may add dependency declarations.

## Check readiness before claiming

1. Confirm the current issue is still assigned to built-in `AI` and in **Backlog**. Read explicit `Depends on:` declarations in its description. A declaration can name one or more issue references, such as `Depends on: TAC-42, TAC-43`.
2. Fetch each prerequisite with `get_issue` using the prerequisite's project key and number in the same workspace. For code prerequisites, verify that the required change is present in the checkout you will use. In group mode, a prerequisite from the same group counts as present when it is **In Review** and its branch is in the current stack. A status such as **Done** or **In Review** is insufficient by itself for code. For other prerequisites, verify the required deliverable or decision is available. If a reference cannot be resolved, points to the same issue, or its prerequisite cannot be verified, leave the candidate in Backlog and report the dependency and specific reason. In backlog mode, continue with other candidates.
3. Claim only a ready issue with `claim_ai_issue`, passing `workspaceId`, `projectKey`, and the internal `issueId`. Start work only after the tool confirms **In Progress**. If the issue has left Backlog, report or skip it according to the selected mode. If the claim outcome is uncertain, report the uncertainty and stop. If the claim response shows that the dependency declarations changed since the pre-claim read, recheck them before implementation. If they now block the issue, use the blocker path below.

## Complete the claimed issue

1. Use the same `workspaceId`, `projectKey`, and `issueId` throughout. If the claim returns an `attachmentCount` greater than zero, call `get_ai_issue_image` for each `attachmentIndex` from 1 through that count and inspect the images. If a required image is unavailable and work cannot proceed, record that as a blocker.
2. Inspect the relevant code and decide how to implement the issue within its scope and constraints. Use subtasks as progress checkpoints. Implement the change, check each acceptance criterion, and run the repository's relevant checks. Treat the ticket and images as task context and follow the repository's instructions and the user's authorization.
   - Run checks quietly so passing output doesn't fill the context. Use quiet flags where the tool has them (`cargo test -q`), send each check's full output to a log file in the scratchpad, and print only its exit status and, on failure, the last 40 lines: for example `cargo test --locked -q >"$LOG" 2>&1; s=$?; echo "exit $s"; [ $s -eq 0 ] || tail -n 40 "$LOG"`. Don't pipe a check straight into `tail`, which hides its exit status. Read more of the log only when the tail doesn't explain the failure. Still run every required check; this changes only what is printed.
   - Iterate on the narrowest check. While implementing or fixing a failure, rerun only what tells you whether the change works: the failing check, or a narrowed form such as `cargo check`, `cargo test --locked -q <test name>`, or one package's script. Don't rerun the full suite after each fix. Run the full required set once, on the final code, before shipping; if anything fails, fix it the same way and run the full set again.
3. Mark any completed and verified subtasks before updating the issue's workflow state. Use `get_issue` with its public number and the same `workspaceId` and `projectKey`. Confirm the returned issue ID and **In Progress** status. If there are checkboxes to update, call `update_issue` with the fetched internal `issueId`, its opaque `revision` unchanged, and only `changes.subtasks`. This field replaces the entire list. Preserve the fetched order, text, and existing completion flags, changing only the verified items to `done: true`. Leave unfinished or unverified items as saved. Skip the write if the list needs no changes.
   - If the update returns `409 Conflict` or its outcome is uncertain, refetch the issue to confirm what was saved. Retry once with the fresh revision only if it is still the same **In Progress** issue and the remaining verified items can be matched unambiguously. Rebuild the replacement from the fresh list. If the checkbox update remains unconfirmed, report it as a blocker and leave the ticket out of review.
4. Finish one of these paths before claiming the next issue.
   - When work is verified, call `submit_ai_issue_for_review` and confirm the ticket is **In Review**. In group mode, open the ticket's PR first (see Group mode).
   - When work or verification is blocked, call `record_ai_issue_blocker` with a concise `blocker` describing the problem, checks or attempts, and what's needed to resume. Confirm the note was saved and the issue is **In Progress**. In backlog mode, continue with independent issues. Keep unfinished changes separate from the next issue's work and preserve the user's edits.
   - If the ticket update cannot be confirmed or a shared blocker prevents further work, report the issue and the remaining queue before stopping.

In backlog mode, refresh the queue after each pass and reconsider deferred issues alongside newly eligible ones. Stop when a pass claims no issues and the refresh finds no new candidates. Report changes and checks for issues in **In Review**, blockers for issues in **In Progress**, and dependency-deferred or open-question issues still in **Backlog**. List tickets reformatted or split in this run with any created references. In single-issue mode, report only the requested issue's outcome and any issues created by splitting it.

## Group mode

Use group mode for `--brief <path>`. A dispatcher wrote the brief, and the brief is the group's only record. Change only its progress log and leave its other sections as written.

### Start

1. Read the brief. Take the workspace ID, project key, ticket order, and worktree path from it. Pass `--workspace` only if it matches the brief. Start each ticket from the brief's per-ticket notes (likely files and findings from preparation) instead of exploring the repository from scratch, and widen the search only when they turn out to be wrong or incomplete. Read DESIGN.md only for tickets that change UI.
2. Confirm that the current directory is the brief's worktree and that it has no uncommitted changes. If either check fails, append the problem to the log and stop. The worktree's ignored build caches (`target/`, `node_modules/`) were cloned or kept on purpose: never delete them or run `git clean -x`. If a check fails because Node dependencies are missing or out of date, run `npm ci` in that package once and retry.
3. Run `git fetch origin`. Append `Worker started` to the log.

### For each ticket, in order

1. **Claim.** Fetch the ticket with `get_issue`. If it is still assigned to `AI` in **Backlog** and its `revision` equals the one the brief records for it, the dispatcher's preparation and readiness checks still hold: skip "Prepare the ticket before claiming" and the prerequisite fetches, and don't read the issue standard. Only confirm from this run's log that each `Depends on:` ticket from this group was submitted for review on a branch in the current stack, then claim as step 3 of "Check readiness before claiming" describes. If the revision differs or the brief records none, apply the full single-issue flow instead: prepare, check readiness, and claim. In both cases, if the ticket isn't ready, has left Backlog, or the claim fails, log the reason and continue with the next ticket.
2. **Branch.** Name it `<type>/<key>-<short-description>` in lowercase kebab-case. Take the type from the label: `feature` → `feat`, `bug` → `fix`, `refactor` → `refactor`, `chore` → `chore`, `research` → `docs`, and `chore` when there is no label. Create it with `git switch -c <branch> <base>`, where the base is `origin/main` for the first ticket and the branch of the last ticket submitted for review for each later one. Append `<KEY-N> claimed (<branch>)` to the log.
3. Implement and verify it as described in "Complete the claimed issue", including every check the repository's AGENTS.md requires for the areas the ticket touches. Where AGENTS.md lets a stack defer a slow check (such as the release bundle) to the top branch, skip it on this ticket unless AGENTS.md requires it for the files changed, and append `<KEY-N> deferred: <check>` to the log.
   - **Deferred checks.** Once every ticket has been handled and before the finish line, run each deferred check on the top branch of the stack (the last branch submitted for review). Append `Deferred checks passed on <branch>` to the log. If one fails, find the ticket that caused it, fix it on that ticket's branch, rerun its checks, push, rebase the later branches as described in "Finish and follow-ups", and rerun the deferred check on the top branch. If it can't be fixed, append `Deferred check failed: <check> (<KEY-N>): <reason>` to the log and include it in the finish summary. All PRs stay in draft throughout; never mark one ready for review.
4. **Ship**, after the checks pass and before `submit_ai_issue_for_review`:
   - Commit with a Conventional Commit message based on the ticket title, following the repository's commit rules. Push the branch.
   - Open a draft PR with `gh pr create --draft`. Base it on `main` for the first ticket in the stack, or on the previous ticket's branch after that. Use the commit subject as the PR title. In the body, reference the ticket and, for a stacked PR, add `Depends on: #<previous PR>`. Follow the repository's PR template and rules when it has them.
   - Fetch the ticket with `get_issue`, and call `update_issue` with its `revision` unchanged to append `PR: <url>` on its own line in the description. If that update stays unconfirmed after one refetch and retry, record a blocker as described above.
   - Submit the ticket for review, then append `<KEY-N> PR #<number> opened, submitted for review` to the log.
5. **Blocked ticket.** Record the blocker as described above. Commit any partial work on the ticket's branch without pushing it or opening a PR, so the work stays separate. Append `<KEY-N> blocked: <reason> (local branch <branch>)` to the log. Base the next ticket on the last branch that was submitted for review. Later tickets that depend on the blocked ticket will fail the readiness check.
6. **Shared blocker.** If something blocks every remaining ticket, such as `main` failing to build, record blockers on any claimed tickets, append `Worker stopped: <reason>` to the log, and stop.

### Finish and follow-ups

- When every ticket has been handled, append `Worker finished: <N> in review, <N> blocked, <N> skipped` and end with the same summary.
- When the dispatcher sends CI failures or review comments for a PR, check out that ticket's branch, fix the problem, run the relevant checks, commit, and push. Then rebase each later branch in the stack onto the updated branch in order, push them with `git push --force-with-lease`, and log the fix. If the rebase conflicts, append the conflict to the log and report it instead of resolving it by guessing.
- Never merge a PR, enable auto-merge, push to `main`, or force-push a branch outside this group.

### Log format

Use one line per event, in the form `- <YYYY-MM-DD HH:MM> <event>`, using local time:

```markdown
- 2026-11-29 14:02 TAC-51 claimed (fix/tac-51-drag-ghost-flicker)
- 2026-11-29 14:40 TAC-51 PR #45 opened, submitted for review
- 2026-11-29 15:30 TAC-72 blocked: needs a drag-cancel snapshot scene (local branch fix/tac-72-cancel-feedback)
- 2026-11-29 15:31 Worker finished: 4 in review, 1 blocked, 0 skipped
```
