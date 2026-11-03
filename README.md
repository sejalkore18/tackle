# Tackle

A native Rust issue tracker for macOS, inspired by Linear. Teamspaces contain projects; projects contain issues. A focused charcoal interface keeps the work in view.

![Tackle Kanban board](assets/previews/board.png)

## Features

- Create and switch between teamspaces, each with multiple projects. Choose **Local** (the default) or **MongoDB** for each workspace when creating it or in Settings → Workspace storage. Local workspaces stay on this computer and are never uploaded. MongoDB workspaces keep a local copy and sync saved changes.
- In Settings → Projects, delete an individual project after typing its name. Its issues and pictures are removed together, with a complete backup saved first.
- Open Settings with the gear beside Personal workspace or `⌘,`. Only the owner can permanently delete a workspace after typing its name. Its MongoDB database, memberships, linked local caches, and related managed backup contents are removed. No backup is created.
- Settings → Log out opens the welcome screen. Sign in verifies your MongoDB account; Create new user checks username availability and stores a salted Argon2id password hash in `tackle_users.user_auth`. Usernames are case-sensitive with surrounding spaces trimmed. Passwords are never stored in plaintext; verification runs locally.
- Create, edit, and delete issues with stable project identifiers (PLT-1, PLT-2…).
- Track Backlog → In progress → In review → Done.
- Open Today for a workspace-wide board with In progress, In review, and issues completed today. Dragging updates the same issues on their project boards. The date follows your Mac’s timezone and rolls over at local midnight. Older Done issues, including those without recorded completion times, are available by clearing the Done column filter on Board or List.
- Drag cards between columns or reorder them within a column. Full-card previews, insertion markers, and edge scrolling help place cards precisely; ordering is saved locally. Cards use the prototype’s 180 ms lift and settle, a faded tilted source, and a soft destination glow. Cancelled or unsaved moves return to their saved slot.
- Switch between the Kanban board and a grouped issue list.
- Write Markdown descriptions and switch between **Write** and **Preview** without changing the source. Preview supports headings, emphasis, lists, task lists, quotes, code blocks, links, and tables offline.
- Add descriptions, priorities, assignees, and labels. Star issues, assign estimates and cycles, and track subtasks in a grouped checklist with completion progress. Press Enter in the inline add field to add a step. Use a subtask’s pencil to edit its title, then press Enter or click elsewhere to finish; edits stay in the issue draft until Save. New issues default to “You”; choose Unassigned to leave an issue without an assignee.
- The windowed header integrates native macOS window controls beside the app identity; full screen restores the compact header. Sidebar and content headers share a common baseline. Drag empty header space to move the window.
- Flat violet action buttons and consistent charcoal dropdowns have solid hover and selected states.
- A prototype-matched obsidian interface uses recessed board columns, semantic label colors, a grouped list, project roadmaps, and a split-pane issue editor.
- Select an existing cycle or leave No cycle. Estimate options are No estimate, 1 pt, 2 pts, 3 pts, 5 pts, 8 pts, and 13 pts. Assignee, label, cycle, and estimate menus use selection only. Choices stay in the draft until the issue is saved.
- See when an issue was created in its properties. New issues display “On creation” until their creation time is recorded. Dates display in your Mac’s local timezone; older issues without a recorded date show “Not recorded”.
- Paste pictures into an issue description with `⌘V` or **Paste image**. Pictures stay in the draft until you save, and can be removed before saving. Use the copy icon on a thumbnail, **Copy image** in its preview, or `⌘C` while viewing a picture to copy the full-resolution image.
- Use **Copy agent prompt** in an issue to copy the current draft as a structured task for your AI agent, including its description, subtask completion, priority, estimate, and issue context. Copying does not save the draft. Image attachments are listed and should be attached separately.
- Search titles, IDs, descriptions, labels, and assignees. **Filters** combines statuses, priorities, assignee (including Unassigned), custom labels, cycles, projects, stars, estimate bounds, creation/completion dates, pictures, and subtask progress. Select multiple statuses/priorities to match any of those values; different fields must all match. Apply commits filter changes; Cancel or Escape discards them. Page filters reset when navigating to a different project/workspace.
- The active-filter row beneath the toolbar shows page and column rules as badges. Click a badge to edit its filter, or × to remove only that rule. Badges scroll horizontally when needed. Page and column editors share grouped controls, semantic selection chips, paired property fields, and a fixed action footer.
- Each Board column and List status group has its own filters, applied after page filters. **Done defaults to Last 7 days**, including today and the previous six local calendar dates. Choose This week (Monday through today), Today, Last 30 days, an inclusive date range (blank endpoints are unbounded), Unknown date, or All time. Dated windows exclude unknown legacy dates; they never invent completion dates. **Show all → Apply** removes a column's restrictions and reveals its history. Hidden counts describe issues excluded by column filters after page filters/search.
- Column filters are remembered per project and per workspace-wide view, shared between Board and List. Today retains its existing workspace-wide, completed-today semantics and ignores column filters. View preferences are stored separately in `view-filters.json`; issue records, IDs, ordering, and workspace format are unchanged. Filtering never archives or deletes an issue.
- View project progress and all issues within the selected teamspace. On the Projects page, choose **Edit** on a project card to change its name and description. Tab between fields, then **Save changes** or `⌘Return` to save; Cancel or Escape discards the draft. Project keys and issue numbers stay stable.
- Save every change locally, using atomic file replacement. Failed saves do not change the in-memory workspace.

Workspace data is always saved locally. Only workspaces set to MongoDB upload data and support collaborators; Local workspaces remain on this computer, including after logout or explicit sign-in. Account creation and sign-in still require MongoDB. Assignee names are labels, not user accounts. New accounts start without any workspaces.

## Run

Install Rust 1.88 or newer with [rustup](https://rustup.rs), plus Apple's command line tools (`xcode-select --install`). Then:

```sh
cargo run --locked
```

## Account configuration

Set `MONGODB_URI` in the process environment or the `.env` file in the working
directory. The development bundle also looks beside the app and in its parent
folder, so `dist/Tackle.app` can find the project's `.env` when opened by Finder.
For an installed app, set `TACKLE_ENV_FILE` to an absolute `.env` path in its
launch environment. Secrets are read at runtime and are never bundled.
The database identity needs read/write and create-index access to
`tackle_users.user_auth` and `tackle_users.user_workspaces`, plus permission to
create collections and read/write each workspace database. Signup creates a unique `username` index; pre-existing
duplicate usernames must be resolved before signup can proceed.

Tackle remembers a successful sign-in in `session.json` at the data root. The
marker stores a version and username only, never a password or password hash.
Relaunching opens that account's validated local cache without showing Sign In,
including while offline. Pending local uploads resume when connectivity permits;
remote changes are downloaded on explicit sign-in. Log out clears the saved
session, so the next launch asks for credentials. If the session or cache is
invalid, Tackle preserves the files and shows Sign In with an error. If the saved
session cannot be cleared, logout reports the failure and leaves the account open.

Explicit sign-in and account switching clear visible data, retain that account's Local workspaces on this computer, and load only remote workspace IDs listed for that username
in `tackle_users.user_workspaces`, then downloads their metadata, projects, issues,
and pictures. New accounts open Settings with no workspaces and a Create workspace
action. Failed or invalid loads remain on the welcome screen; there is no fallback
to another account's data. This desktop build connects directly to MongoDB, so its
configured database credentials are available to whoever operates the app.

New MongoDB workspaces are linked to the signed-in username in
`tackle_users.user_workspaces` as `{ username, workspace_ids: ["<global id>"] }`.
MongoDB enforces one membership document per username; a workspace ID can appear
in multiple users' lists for collaboration. Each workspace database keeps its
original owner in metadata. Existing database record IDs and workspace formats
are preserved; account-local ID mappings resolve collisions when shared workspaces
are loaded. Global IDs and pending updates are saved atomically in
`workspace-links.json` beside the account's `workspace.json`. Each account uses a
separate `accounts/<SHA-256-of-username>/` cache directory containing workspace data,
view preferences, links, and deletion backups. Keep the complete directory with
backups. Existing shared local files are preserved; only explicitly owned legacy
workspace links are imported on first sign-in.
A failed database update leaves the workspace local and its sync pending;
sign out and sign in again (or restart and sign in) to retry the same ID. Existing
workspaces and the bundled sample are not automatically registered.

Every MongoDB workspace has a database named exactly by its global ID,
with four collections:

- `projects`: saved projects for that workspace, keyed by stable local IDs.
- `issues`: saved issue fields and picture references, keyed by stable local IDs.
- `pictures`: one document per issue attachment, including lossless PNG data,
  dimensions, original picture ID, and the owning issue ID.
- `workspace_metadata`: workspace ID, name, owner, collaborator usernames, local format version, and
  project/issue ordering.

For MongoDB workspaces, successful local saves queue a remote mirror, including edits, issue moves, and
project/issue/attachment deletions. Work runs outside the UI thread. Each mirror
uses a MongoDB transaction across the four collections; a failed upload preserves
the previous remote contents. Before a local change is saved, its account links are durably marked pending.
Sign-in downloads saved remote workspaces, restores picture references and issue
order, and retains pending local changes belonging to that same account so a
restart or interrupted upload cannot discard edits. Transactions require a
replica set or sharded deployment (including MongoDB Atlas). Shared uploads check the remote revision inside the transaction. If another user
saved a newer version, the upload stops and preserves both the newer remote data
and pending local edits. Conflicts need a manual merge; live updates and automatic
conflict merging are not implemented. Deleting an entire workspace permanently
drops its MongoDB database and removes its ID from every account's membership list.
This action requires the owner, connectivity, and typed-name confirmation. No new
backup is created. This Mac's linked account caches, workspace-specific view
preferences, and managed backups are purged of that workspace, preserving unrelated
workspaces. Offline/exported copies on other devices cannot be remotely erased;
updated Tackle clients purge linked cached copies when they reconnect, including
pending local edits to a permanently deleted workspace.

Changing a Local workspace to MongoDB queues its complete contents, including
pictures, for upload. Existing MongoDB links keep their current mode. Storage
choices are saved in account-local `workspace-links.json`; workspace formats 1–5
and all record IDs stay unchanged.

Changing MongoDB to Local requires the owner, connectivity, and typed-name
confirmation. It permanently deletes the cloud workspace for everyone using the
same deletion receipts and cleanup as workspace deletion. Only this computer's
current workspace and view preferences are retained as a Local workspace; its
managed backups and other linked caches are purged. No backup is created. A
persisted move intent keeps the current data safe if deletion or cleanup is
interrupted; retry Local or reconnect to finish. Later enabling MongoDB uses a new
global ID, so stale clients cannot recreate the deleted database.

Content-free deletion receipts remain in `tackle_users.workspace_lifecycle` and
local `deleted-workspaces.json`. They contain workspace IDs and deletion status
(plus a hashed owner identifier remotely), not projects, issues, pictures, or
workspace names. They prevent stale uploads from recreating a dropped database
and allow interrupted deletion to resume. Database creation and deletion are
serialized through these receipts. If access revocation succeeds but dropping the
database or purging local files fails, Tackle reports pending cleanup; retry or
reconnect as the owner to finish. Project deletion still saves its existing backup.

## Workspace collaborators

In Settings → Collaborators, enter an existing, case-sensitive Tackle username
and choose **Add collaborator** (or Return). Unknown usernames show an inline
error. Existing members may grant access to another existing user. Repeated
additions do not duplicate the workspace ID. The collaborator can log out and
sign in again to download the workspace; reopening a remembered local session
keeps using its cached workspace list.

The first shared update migrates Tackle's legacy unique `workspace_ids_1` index
to a non-unique workspace lookup index. The unique username index remains.
New-workspace IDs and their original owner are reserved in workspace metadata.
Adding a collaborator grants membership without copying the database or changing
its owner. Collaborators cannot permanently delete the owner's workspace.
Metadata keeps an explicit `owner` username and a `collaborators` array, while the
legacy `username` owner field remains compatible. Existing workspaces populate
these fields from their original owner and account memberships when first shared,
synced, or viewed in Settings. Content sync preserves the access fields.

The Workspace access list loads automatically and shows the owner and collaborators.
Only the owner can remove collaborators; the owner cannot be removed. Additions and
removals update metadata and account membership together in a MongoDB transaction.
Removed users cannot download or sync the workspace. Their open/offline local cache
is retained until explicit sign-in; a synced cache is backed up before removing the
workspace from that account. If it has pending local edits, sign-in reports the
revocation and preserves the local files instead of discarding those edits.

## Build a macOS app

```sh
bash scripts/bundle-macos.sh
open dist/Tackle.app
```

The bundle builds for the current Mac's architecture (Apple Silicon or Intel). It is locally ad-hoc signed. Distribution to other Macs requires your own Apple Developer signing and notarization. macOS 12+ is the supported target; the current architecture and OS are verified during development, other combinations require testing.

## Data and backup

On macOS the data root is `~/Library/Application Support/app.Tackle.Tackle/`.
Account workspace files are under `accounts/<SHA-256-of-username>/workspace.json`;
the legacy root `workspace.json` is preserved. Quit Tackle before backing up or restoring this file. Use only one running instance against a given file. To start with isolated data, set `TACKLE_DATA_DIR=/path/to/folder` before launching the binary.

Pictures are embedded as PNG data in the same workspace file, so a backup includes the images. Workspace format 5 adds stars, estimates, cycles, and sub-issues. Formats 1–4 still load, with missing creation and completion dates left unknown and new issue details left empty. Older Tackle builds reject newer formats to preserve the file.

Malformed or unsupported files are preserved and put the app into a read-only error state; repair or restore the file and restart. Keep regular backups of important work.

## Shortcuts

Open **Keyboard shortcuts** from Settings or press `⌘/` for the in-app reference.
The reference groups shortcuts into Workspace, Issue editor, and Controls.
Switch sections with `⌘1` / `⌘2` / `⌘3` or Tab then Return. Scroll with `↑` / `↓`,
`Page Up` / `Page Down`, or `Home` / `End`.
Global shortcuts apply outside dialogs and menus. Inside an issue editor, `⌘1`–`⌘9`
focus fields instead of switching views. New issue and project dialogs focus their
first input. Closing a dialog returns focus to the control that opened it.

| Shortcut | Action |
| --- | --- |
| `N` / `⌘N` | Create issue (`N` only outside text fields) |
| `⌘⇧N` / `⌘⌥N` | Create project / workspace |
| `⌘F` | Focus search |
| `↓` / `Return` in search | Focus / open the first matching issue |
| `⌘1` / `⌘2` | Board / List |
| `⌘3` / `⌘4` | Today / Projects |
| `⌘,` / `⌘/` | Settings / keyboard reference |
| `Tab` / `⇧Tab` | Next / previous control; stays in the active modal |
| `Return` / `Space` | Activate a focused button, issue, or menu choice |
| Arrow keys | Move focus spatially; `↑` / `↓` traverse property menu choices |
| `⌘⌥↑` / `⌘⌥↓` on an issue | Reorder within its status group |
| `⌘⌥←` / `⌘⌥→` on an issue | Move to the previous / next status |
| `⌘Return` | Save a dialog (close property menus first) |
| `⌘⇧↑` / `⌘⇧↓` in an existing issue | Save and open previous / next visible issue |
| `Escape` | Close the active menu or image preview, cancel a dialog, or cancel a drag |

Issue editor field shortcuts: `⌘1` title, `⌘2` description (switches to Write),
`⌘3` status, `⌘4` priority, `⌘5` assignee, `⌘6` label, `⌘7` project (new issues),
`⌘8` cycle, `⌘9` estimate. Press `Return` or `Space` to open a focused property
menu, use `↑` / `↓` or `Tab` / `⇧Tab` to choose, then `Return` / `Space` to apply.
`Escape` dismisses the menu and restores its trigger without closing the editor.

Tab order starts at the title, continues through the description controls,
attachments and subtasks, then properties and footer actions, and wraps through
header actions. `⇧Tab` reverses the order. Description and project multiline inputs
use Tab for navigation; Return inserts a newline. Subtask inputs use Return to add
or finish editing. Standard text selection, copy/paste, and undo shortcuts remain
available. Creation dates are automatic; existing issue project/number identifiers
remain read-only. All edits stay in the draft until saved.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo test --locked --all-features
```

See [AGENTS.md](AGENTS.md) for architecture, data-safety rules, and contribution guidance.
See [DESIGN.md](DESIGN.md) for the UI design system, exact palette, typography, component patterns, and visual review guidance.
Release builds use full LTO and a single codegen unit to reduce executable size;
this trades some build time for cross-crate optimization while preserving panic unwinding.

Typography uses the supplied Plus Jakarta Sans (regular, medium, and semibold) for the interface and JetBrains Mono for identifiers, dates, metrics, and shortcut badges. Both are bundled for offline use under the SIL Open Font License; their licenses are in `assets/fonts/` and the app resources. Icons are drawn as vectors.

The Tackle app icon is embedded in the executable for the Dock and included as an `.icns` resource for Finder. The full desktop artwork is preserved in `assets/Tackle.svg`. The transparent lightweight mark in `assets/Tackle-mark.svg` is used by the sidebar and brief launch splash. Regenerate the PNG assets and all macOS icon sizes with:

```sh
swift scripts/render-svg.swift assets/Tackle.svg assets/Tackle.png 1024
swift scripts/render-svg.swift assets/Tackle-mark.svg assets/Tackle-mark.png 512
swift scripts/make-icon.swift /tmp/Tackle.iconset assets/Tackle.png
iconutil -c icns /tmp/Tackle.iconset -o assets/Tackle.icns
python3 scripts/optimize-icons.py assets/Tackle.png assets/Tackle-mark.png assets/Tackle.icns
```

The optional optimization step uses Python 3’s standard library to losslessly
recompress the PNG streams, including those inside the macOS icon. It preserves
all pixel data, metadata, and icon sizes; Python is not needed to build or run Tackle.

The UI uses [eframe/egui](https://docs.rs/eframe/0.33.3/eframe/). Domain logic and file storage are independent of the UI in `src/model.rs` and `src/storage.rs`.

## Appearance

Open Settings (`⌘,`) and choose **Dark** or **Light** under **Appearance**.
Light stays close to Dark with slightly lighter blacks and brighter metadata.
The theme applies immediately and is remembered on this Mac across restarts and
account/workspace changes. Dark is the default; workspace data and project color
indexes are unchanged.

## Renderer snapshots

The optional `snapshots` feature captures only Tackle's framebuffer and is excluded from the normal app build. Point it at a disposable data folder and an absolute output path:

```sh
TACKLE_DATA_DIR=/tmp/tackle-preview \
TACKLE_SNAPSHOT_SCENE=board \
TACKLE_SNAPSHOT_TO="$PWD/board.png" \
cargo run --locked --features snapshots
```

To capture Light, create `appearance.json` in that disposable data folder with
`{"version":1,"theme":"sejal"}` before running the same commands (`sejal` is the
stable saved identifier for Light). Remove the file
or use `"dark"` for the default appearance. No theme-specific snapshot environment
variable is required.

Scenes: `keyboard` (keyboard-opened status menu and focus outline), `shortcuts`, `shortcuts-editor`, `shortcuts-controls`, `filter-badges`, `filter-dropdown-checked`, `filter-dropdown`, `column-filter`, `filtered-history`, `today`, `settings`, `storage-mongo`, `storage-local-confirm`, `collaborators`, `collaborators-error`, `empty-account`, `sign-in`, `create-user`, `delete-project`, `delete-workspace`, `delete-project-after-issue`, `delete-workspace-after-issue`, `board`, `image`, `workspace`, `drag`, `list`, `projects`, `issue`, `subtasks`, `cycle-dropdown`, `estimate-dropdown`, `splash`, `icons`, `label-dropdown`, `markdown`, `modal-long`, `new-issue`, `project`, `project-edit`, `project-edit-long`, and `teamspace`. Add `TACKLE_SNAPSHOT_SMALL=1` to capture at the minimum 1000 × 600 window size. The snapshot build exits after saving a settled frame. Checked examples are in `assets/previews/`.


To record a deterministic drag-and-drop animation for visual review, the snapshot build can capture 75 frames at a simulated 60 fps into a directory:

```sh
TACKLE_DATA_DIR=/tmp/tackle-motion-data \
TACKLE_SNAPSHOT_SCENE=drop \
TACKLE_SNAPSHOT_SEQUENCE=1 \
TACKLE_SNAPSHOT_TO=/tmp/tackle-motion-frames \
cargo run --release --locked --features snapshots
```

Use `drag-return` to review an outside drop returning to its source. The capture code is excluded from the regular app build.

On macOS, add `TACKLE_NATIVE_CONTROLS_VERIFY=1` to a renderer snapshot command to check the inset AppKit buttons and the application header click regions. This verification runs only in snapshot builds.
