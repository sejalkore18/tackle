---
name: work
description: Implement an AI-assigned Tackle backlog issue or work through a project's AI backlog. Use for $work TAC-42, $work followed by a project name or key, or an equivalent standalone work command.
---

# Tackle Work

## Select the work

Use `$work <issue reference>` for one issue or `$work <project name or key>` for a project backlog. A standalone `work` command also works when the argument clearly identifies a Tackle issue or a Tackle project. Project names may be quoted. Ask for the target if missing. Both modes accept `--workspace "Workspace Name"` or a workspace ID. If multiple workspaces match, show the matches and ask the user to choose. Confirm the target project's code repository before claiming an issue.

- **Single issue**, for example `$work TAC-42`. Resolve the exact project key with `search_projects`, passing any workspace selector as `workspace`. Read the issue with `get_issue`, passing the resolved `workspaceId`, `projectKey`, and number as a decimal string. Apply the readiness checks below. Report why the issue cannot be claimed if it is missing, ineligible, or waiting on a dependency. End after this issue's outcome. Leave other tickets in the queue, including any prerequisites.
- **Project backlog**, for example `$work Tackle`. Call `list_ai_backlog` with `projectName` or `projectKey` and any `workspace` selector. If a lookup by name finds no project and the argument could be a key, try it as `projectKey`. Keep the returned `workspace.id` and `project.key` for this queue. Collect all pages via `nextAfterNumber` and `afterNumber`. Consider candidates in priority order (Urgent, High, Medium, Low, None), breaking ties by lowest issue number. Fetch each candidate with `get_issue` before attempting to claim it. Track issues already handled in this run so they are not claimed again.

## Check readiness before claiming

1. Confirm the current issue is assigned to built-in `AI` and in **Backlog**. Read explicit `Depends on:` declarations in its description. A declaration can name one or more issue references, such as `Depends on: TAC-42, TAC-43`.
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

In backlog mode, refresh the queue after each pass and reconsider deferred issues alongside newly eligible ones. Stop when a pass claims no issues and the refresh finds no new candidates. Report changes and checks for issues in **In Review**, blockers for issues in **In Progress**, and dependency-deferred issues still in **Backlog**. In single-issue mode, report only the requested issue's outcome.
