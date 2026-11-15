---
name: tackle-pm
description: Manage projects and issues in Tackle through Tackle MCP. Use to find projects, search or filter issues, draft and create tickets, edit issue fields, or move issues between statuses.
---

# Manage Tackle projects and issues

Use the connected Tackle MCP tools. If the PM tools are missing, surface that the connector needs the updated Tackle MCP build. Use the separate `work` skill when asked to implement a project's AI backlog.

## Find projects and issues

- Call `search_projects` with a project key, name fragment, or workspace. Omit the query to list projects. Prefer exact key or name matches and use the returned workspace ID and project key for subsequent calls. If multiple projects could be the target of a write, ask the user to pick from the matching projects and workspaces.
- For a reference such as WEB-42, resolve WEB and call `get_issue` with `number: "42"`. Keep issue IDs and numbers as decimal strings. For a filtered list, call `search_issues` with the user's filters. Text searches match literal text in titles or descriptions. To search across projects, run the same search in each project in scope and keep workspace and project attribution.
- Follow `nextAfterNumber` with the same project and filters until the requested result count is reached or all relevant pages have been checked. When a search is partial, state the scope covered. Use issue references, titles, and the fields relevant to the request in the results.

## Create and edit issues

- If asked to draft or refine a ticket, use the user's context to propose a concise title and Markdown description. Include concrete acceptance criteria when the request supports them. Distinguish decisions that still need input from fields the user has supplied.
- For a requested creation, resolve the project and call `create_issue` with the agreed title and any specified fields. Set `fields.assignee` to `"AI"` unless the user explicitly requests another assignee or Unassigned. Defaults are Backlog, Medium priority, and AI assignee. A request to draft a ticket alone calls for a proposal in chat.
- Fetch the current issue with `get_issue` before editing. Pass its internal `issueId` and `revision` to `update_issue` with only the fields being changed. A status move is an update to `status`. Preserve existing Markdown and subtask completion when extending them. Sending `subtasks` replaces the entire list.
- Status values are Backlog, InProgress, InReview, and Done. Priority values are Urgent, High, Medium, Low, and None. Other editable fields are title, description, assignee, label, estimate, cycle, starred, and subtasks. Use exact assignee values returned by `search_projects`. An empty string clears the assignee. `AI` is the built-in assignee and `AI ` represents a workspace member named AI. Use an empty string to clear a label or cycle, zero to clear an estimate, and an empty list to clear subtasks.
- For a bulk edit, establish the target set from the requested filters before changing any issues. Use each issue's current revision and report which updates succeeded. If a write reports a stale revision, fetch the issue again and check whether the intended change is still appropriate. If a create outcome is uncertain, search for the proposed issue before retrying to avoid duplicates.
- Report the workspace or project when it disambiguates the result, along with the issue reference and the saved fields or status confirmed by MCP.
