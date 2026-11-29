# Software-development issue standard

Scope each issue to one outcome that can be delivered and verified together, usually in one focused work session. Include the context, constraints, and verification an assignee needs from the ticket and repository. Use file names, endpoints, commands, or error messages when they are known. Flag unverified hypotheses and resolve material gaps in chat.

## Drafting limits

- Title. Use a specific imperative of at most 70 characters. Put the issue type in the label.
- Description. Use Markdown and at most 2,000 characters.
- Subtasks. Use at most five checkpoints of at most 80 characters each. Give each a concrete action and a visible result, and order them by any real dependencies. Use acceptance criteria for the finished outcome and subtasks for distinct checkpoints that help track progress. Omit subtasks when there are no useful checkpoints to track. Leave implementation planning to the assignee.

Count the final text, including Markdown, before writing a new ticket or materially revising one. Tighten wording without losing information. If the proposed work still exceeds a limit or contains independent outcomes, split it. On a narrow edit, preserve unrelated content. If adding to existing content would exceed a limit, make the addition smaller or propose a follow-up issue.

## Labels, priority, and estimates

Use one issue type label for a new ticket. Check the project's conventions with `search_issues`. When the project has no established scheme, use `feature`, `bug`, `refactor`, `chore`, or `research`. Preserve an explicit user choice and the labels of issues receiving unrelated edits.

When the user asks for a priority recommendation, use Urgent for production breakage or blocked releases, High for committed near-term work, Medium for routine work, Low for nice-to-haves, and None for unsorted ideas. Stay within the project's existing estimate scale. An estimate at the top of that scale is a reason to check for a natural split.

## Description templates

Use the headings in order and omit sections that add no information. Keep concrete verification in the ticket.

Write each acceptance checkbox (or research `Done when` checkbox) so a reviewer can tell whether it passed. Name the scenario or input and the expected behavior or artifact. Include meaningful boundary or failure cases when they are part of the scope. For example, “With a project filter active, the CSV contains only issues from that project.” In Verification, give a known test command, manual check, or artifact location when available. Leave the choice of implementation and any additional checks to the assignee.

### Feature, refactor, or chore

- `## Context` — why the work is needed and what exists today.
- `## Goal` — the single outcome to deliver.
- `## Scope` — what is in scope, with an explicit exclusion when adjacent work could be mistaken for part of the ticket.
- `## Constraints` — include only requirements the implementation must honor, such as an existing data format, an agreed interface, or a design decision. Leave the implementation approach to the assignee.
- `## Acceptance criteria` — Markdown checkboxes for observable conditions.
- `## Verification` — the test command, manual steps, or expected output.

### Bug

- `## Observed` — current behavior and the exact error when available.
- `## Expected` — intended behavior.
- `## Reproduce` — numbered steps and relevant environment or version.
- `## Suspected area` — relevant code or a clearly labeled hypothesis.
- `## Acceptance criteria` — the reproduced failure is resolved and the relevant regression check passes. Specify a new regression test when requested or when existing coverage misses the failure.

### Research spike

- `## Question` — one answerable question.
- `## Decision it unblocks` — the choice the findings will inform.
- `## Constraints` — relevant timebox, options, and evaluation criteria.
- `## Deliverable` — where the written findings should go, with a recommendation, trade-offs, and sources. Use the agreed repository location or another requested destination the available tools support.
- `## Done when` — Markdown checkboxes for evaluating options, stating a recommendation, and proposing implementation follow-ups where warranted.

Scope a spike to findings and any disposable prototype needed to support them. Put production implementation in follow-up issues.

## Split larger work

Split along independent outcomes or when acceptance criteria cannot be verified together. Common seams include schema or data preparation, backend behavior, API changes, UI changes, and research that informs implementation. Keep the project usable after each issue.

1. Show the proposed titles and a one-line outcome for each in dependency order. If the user only asked for a draft, stop after proposing the split.
2. When creating, start with blocking issues so their references are available. Use `Part of: <short theme>` in Context. For real prerequisites, add a standalone line in the description with their exact references from the same workspace, such as `Depends on: TAC-42, TAC-43`. Use it when the dependent issue needs the earlier deliverables before work can begin.
3. Report all created references in order and identify any planned issues that were not created.

Before saving, check that an assignee can start from the ticket and repository, that the ticket has one goal with observable acceptance criteria, and that its content meets the drafting limits. Check that scope boundaries are clear and that a spike specifies its deliverable and follow-up path.
