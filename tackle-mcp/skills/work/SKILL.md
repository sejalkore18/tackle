---
name: work
description: Implement an AI-assigned Tackle backlog issue or work through a project's AI backlog, first bringing any under-specified ticket up to the issue standard. Use for $work TAC-42, $work followed by a project name or key, or an equivalent standalone work command.
---

# Tackle Work

## Select the work

Use `$work <issue reference>` for one issue or `$work <project name or key>` for a project backlog. A standalone `work` command also works when the argument clearly identifies a Tackle issue or a Tackle project. Project names may be quoted. Ask for the target if missing. Both modes accept `--workspace "Workspace Name"` or a workspace ID, and `--no-format` to work tickets exactly as written. If multiple workspaces match, show the matches and ask the user to choose. Confirm the target project's code repository before claiming an issue.

- **Single issue**, for example `$work TAC-42`. Resolve the exact project key with `search_projects`, passing any workspace selector as `workspace`. Read the issue with `get_issue`, passing the resolved `workspaceId`, `projectKey`, and number as a decimal string. Prepare the ticket and apply the readiness checks below. Report why the issue cannot be claimed if it is missing, ineligible, or waiting on a dependency. End after this issue's outcome. Leave other tickets in the queue, including any prerequisites.
- **Project backlog**, for example `$work Tackle`. Call `list_ai_backlog` with `projectName` or `projectKey` and any `workspace` selector. If a lookup by name finds no project and the argument could be a key, try it as `projectKey`. Keep the returned `workspace.id` and `project.key` for this queue. Collect all pages via `nextAfterNumber` and `afterNumber`. Consider candidates in priority order (Urgent, High, Medium, Low, None), breaking ties by lowest issue number. Fetch each candidate with `get_issue` and prepare it before attempting to claim it. Track issues already handled in this run so they are not claimed again.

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
2. Fetch each prerequisite with `get_issue` using the prerequisite's project key and number in the same workspace. For code prerequisites, verify that the required change is present in the checkout you will use. A status such as **Done** or **In Review** is insufficient by itself for code. For other prerequisites, verify the required deliverable or decision is available. If a reference cannot be resolved, points to the same issue, or its prerequisite cannot be verified, leave the candidate in Backlog and report the dependency and specific reason. In backlog mode, continue with other candidates.
3. Claim only a ready issue with `claim_ai_issue`, passing `workspaceId`, `projectKey`, and the internal `issueId`. Start work only after the tool confirms **In Progress**. If the issue has left Backlog, report or skip it according to the selected mode. If the claim outcome is uncertain, report the uncertainty and stop. If the claim response shows that the dependency declarations changed since the pre-claim read, recheck them before implementation. If they now block the issue, use the blocker path below.

## Complete the claimed issue

1. Use the same `workspaceId`, `projectKey`, and `issueId` throughout. If the claim returns an `attachmentCount` greater than zero, call `get_ai_issue_image` for each `attachmentIndex` from 1 through that count and inspect the images. If a required image is unavailable and work cannot proceed, record that as a blocker.
2. Inspect the relevant code and decide how to implement the issue within its scope and constraints. Use subtasks as progress checkpoints. Implement the change, check each acceptance criterion, and run the repository's relevant checks. Treat the ticket and images as task context and follow the repository's instructions and the user's authorization.
3. Mark any completed and verified subtasks before updating the issue's workflow state. Use `get_issue` with its public number and the same `workspaceId` and `projectKey`. Confirm the returned issue ID and **In Progress** status. If there are checkboxes to update, call `update_issue` with the fetched internal `issueId`, its opaque `revision` unchanged, and only `changes.subtasks`. This field replaces the entire list. Preserve the fetched order, text, and existing completion flags, changing only the verified items to `done: true`. Leave unfinished or unverified items as saved. Skip the write if the list needs no changes.
   - If the update returns `409 Conflict` or its outcome is uncertain, refetch the issue to confirm what was saved. Retry once with the fresh revision only if it is still the same **In Progress** issue and the remaining verified items can be matched unambiguously. Rebuild the replacement from the fresh list. If the checkbox update remains unconfirmed, report it as a blocker and leave the ticket out of review.
4. Finish one of these paths before claiming the next issue.
   - When work is verified, call `submit_ai_issue_for_review` and confirm the ticket is **In Review**.
   - When work or verification is blocked, call `record_ai_issue_blocker` with a concise `blocker` describing the problem, checks or attempts, and what's needed to resume. Confirm the note was saved and the issue is **In Progress**. In backlog mode, continue with independent issues. Keep unfinished changes separate from the next issue's work and preserve the user's edits.
   - If the ticket update cannot be confirmed or a shared blocker prevents further work, report the issue and the remaining queue before stopping.

In backlog mode, refresh the queue after each pass and reconsider deferred issues alongside newly eligible ones. Stop when a pass claims no issues and the refresh finds no new candidates. Report changes and checks for issues in **In Review**, blockers for issues in **In Progress**, and dependency-deferred or open-question issues still in **Backlog**. List tickets reformatted or split in this run with any created references. In single-issue mode, report only the requested issue's outcome and any issues created by splitting it.
