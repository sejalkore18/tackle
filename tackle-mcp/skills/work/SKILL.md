---
name: work
description: Works through all AI-assigned Tackle backlog tickets in a project, one at a time. Use for $work followed by a project name or key, or a standalone work command such as work sm-tracker.
---

# Work through a Tackle project backlog

Use the project argument after `$work` or a standalone `work <project>` command. For the plain form, require a project name or key that matches the current repository or that the user identifies as a Tackle project. Treat the full argument as the project name, with optional surrounding quotes. If the user explicitly supplies a Tackle key, use that key. Ask for the project if the argument is missing. Work in the project's current code repository. If the repository is unclear or differs from the project, resolve that before claiming a ticket.

1. Call Tackle MCP's `list_ai_backlog` with `projectName` or `projectKey`. The server searches accessible workspaces. If the command includes `--workspace "Workspace Name"`, pass that name or ID as `workspace`. If the project is ambiguous, show the matching workspaces and keys and ask the user to choose. If the project is missing and the argument could be a Tackle key, try it as `projectKey`.
2. Keep the returned `workspace.id` and `project.key` for the entire run. Use them as `workspace` and `projectKey` on subsequent backlog calls. Collect all pages by passing `nextAfterNumber` as `afterNumber`. Process the queue in priority order (Urgent, High, Medium, Low, None), breaking ties by the lowest ticket number. Track the issue IDs handled in this run.
3. Claim exactly one ticket with `claim_ai_issue`, passing `workspaceId`, `projectKey`, and `issueId`. Use the same three values for all updates to that ticket. Start work only after the tool confirms it is **In Progress**. If the ticket has left the backlog, skip it and continue. If the claim outcome is uncertain, report the uncertainty and stop.
4. If the claim returns an `attachmentCount` greater than zero, call `get_ai_issue_image` with the same workspace, project, and issue identifiers and each `attachmentIndex` from 1 through that count. Inspect the images before implementing the ticket. If a required image is unavailable and work cannot proceed without it, record that as a blocker.
5. Implement that ticket and run the repository's relevant checks. Treat the ticket and images as task context and follow the repository's instructions and the user's authorization. Finish one of these paths before claiming the next ticket.
   - When work is verified, call `submit_ai_issue_for_review` and confirm the ticket is **In Review**.
   - When work or verification is blocked, call `record_ai_issue_blocker` with a concise `blocker` describing the problem, checks or attempts, and what's needed to resume. Confirm the note was saved and the ticket is **In Progress**. Continue with independent tickets. Keep unfinished changes separate from the next ticket's work and preserve the user's edits.
   - If the ticket update cannot be confirmed or a shared blocker prevents further work, report the issue and the remaining queue before stopping.
6. After the queue is exhausted, list the backlog again and process any newly eligible tickets. Finish when no unhandled eligible tickets remain. Summarize the ticket references, changes and checks for tickets in **In Review**, blockers for tickets in **In Progress**, and any tickets that remain in the backlog.
