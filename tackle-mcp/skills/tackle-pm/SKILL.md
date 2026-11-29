---
name: tackle-pm
description: Manage projects and issues in Tackle through Tackle MCP. Use to find projects, search or filter issues, scope and draft software-development tickets, create tickets, edit issue fields or subtasks, or move issues between statuses.
---

# Tackle Create

Use the connected Tackle MCP tools. If the PM tools are missing, surface that the connector needs the updated Tackle MCP build. Use the separate `tackle-work` skill to implement one AI-assigned issue or work through a project's AI backlog.

## Find projects and issues

- Call `search_projects` with a project key, name fragment, or workspace. Omit the query to list projects. Prefer exact key or name matches and use the returned workspace ID and project key for subsequent calls. If multiple projects could be the target of a write, ask the user to pick from the matching projects and workspaces.
- For a reference such as WEB-42, resolve WEB and call `get_issue` with `number: "42"`. Keep issue IDs and numbers as decimal strings. For a filtered list, call `search_issues` with the user's filters. Text searches match literal text in titles or descriptions. To search across projects, run the same search in each project in scope and keep workspace and project attribution.
- Follow `nextAfterNumber` with the same project and filters until the requested result count is reached or all relevant pages have been checked. When a search is partial, state the scope covered. Use issue references, titles, and the fields relevant to the request in the results.

## Draft and create issues

- Read the [issue standard](references/issue-standard.md) when drafting, creating, splitting, or materially revising ticket content. Give each issue one independently verifiable outcome and enough context for an assignee to work from the ticket and repository. Use the appropriate template and check the size limits before writing ticket content.
- Use the user's context and any relevant repository evidence. Surface unresolved decisions and missing facts in chat. Ask a focused question when an answer is necessary to scope or verify the work. Treat a draft or refinement request as a proposal in chat unless the user asks to save it.
- Before creating, search the target project for likely duplicates using distinctive terms. If a close match exists, show the reference and ask whether to update it or create a separate issue. When splitting, show the proposed set in dependency order. An explicit creation request covers a split that stays within the requested scope.
- Call `create_issue` with the resolved project and requested fields. Defaults are Backlog, Medium priority, and the built-in AI assignee. Honor explicit choices, including Unassigned. If the outcome is uncertain, search for the proposed issue before retrying to avoid duplicates.

## Edit issues

- Fetch the current issue with `get_issue` before editing. Pass its internal `issueId` and opaque `revision` unchanged to `update_issue`, with only the fields being changed. A status move is an update to `status`. Apply the issue standard to content you add or materially revise. Keep a targeted edit narrow, including when existing content exceeds a drafting limit.
- Sending `changes.subtasks` replaces the entire list. For a checkbox edit, start with the fetched list, change only the requested `done` flags, and preserve text, order, and other flags. New subtasks start with `done: false` unless the user identifies them as complete. Preserve existing Markdown when appending to the description.
- Status values are Backlog, InProgress, InReview, and Done. Priority values are Urgent, High, Medium, Low, and None. Other editable fields are title, description, assignee, label, estimate, cycle, starred, and subtasks. Use exact assignee values returned by `search_projects`. An empty string clears the assignee. `AI` is the built-in assignee and `AI ` represents a workspace member named AI. Use an empty string to clear a label or cycle, zero to clear an estimate, and an empty list to clear subtasks.
- Preserve the saved priority unless the user requests a change. Use the project's existing estimate scale. Check recent issues if unsure.
- Independent field edits merge. For a `409 Conflict` or an uncertain write, refetch and check whether the requested change is already saved. Rebuild the edit with the fresh revision only if the intended change still applies and preserves concurrent edits. If the same field changed incompatibly, surface the conflict for the user to resolve.
- For a bulk edit, establish the target set from the requested filters before changing any issues. Use each issue's current revision and report which updates succeeded, failed, or could not be confirmed.
- Report the workspace or project when it disambiguates the result, along with the issue reference and the saved fields or status confirmed by MCP.
