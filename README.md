# Tackle

A native, offline issue tracker for macOS, built with Rust and egui. Organize work
into teamspaces, projects, and issues. Single-user, with no accounts or sync.

![Tackle Kanban board](assets/previews/board.png)

## Features

- Kanban boards, grouped lists, project progress, and a workspace-wide Today view.
- Drag to reorder issues or move them from Backlog through Done.
- Markdown descriptions, pasted pictures, and subtasks.
- Priorities, assignees, labels, stars, estimates, and cycles.
- Search and filters, including saved filters for individual status columns.
- Copy an issue draft as a structured task for an AI agent.
- Keyboard navigation, native window controls, and local saves.

Done columns show the last seven days by default; use **Show all → Apply** to see
older issues. Filtering never deletes work. A sample workspace appears on first launch.

## Run

Requires macOS 12+, [Rust 1.88+](https://rustup.rs), and Apple's command line tools
(`xcode-select --install`).

```sh
cargo run --locked
```

## Account configuration

To build Tackle with a MongoDB connection string, copy
`config/mongodb-uri.example.txt` to `config/mongodb-uri.txt` and replace its
contents with the complete URI on a single line, without quotes.
`cargo run --locked` and `bash scripts/bundle-macos.sh` both compile it into the
executable. The file is Git-ignored and is only needed at build time. The macOS
bundler checks its contents when selecting the release build, including when
the file was restored with an older modification time. Rebuild and replace the
app after changing the URI. Sign-in and sync require a build with an embedded URI.

Anyone with the executable or app zip can extract the embedded URI and any
credentials it contains. Keep builds containing private credentials private.

The database identity needs read/write and create-index access to
`tackle_users.user_auth` and `tackle_users.user_workspaces`, plus permission to
create collections and read/write each workspace database. Signup creates a unique `username` index; pre-existing
duplicate usernames must be resolved before signup can proceed.

Tackle remembers a successful sign-in in `session.json` at the data root. The
marker stores a version and username only, never a password or password hash.
Relaunching opens the window while Tackle validates the remembered account's
local cache on a worker, including while offline. Workspace edits save locally
in order on a separate worker while the interface stays responsive. Once durable,
MongoDB changes sync in the background. Pending uploads resume when connectivity
permits. A failed local save offers Reopen draft from its error toast.
Tackle checks for remote changes in the background on launch and at most once a
minute while the window is active. Switching back to the app uses the same interval.
An unchanged result leaves the current view and scroll position intact. Automatic
checks verify authorized revisions and reuse validated cached picture bytes when
their content digests match. Use the reload
icon at the far right of the workspace/project header to refresh all account data
manually. Reload waits for open dialogs, drags, and active
syncs to finish, preserves pending local edits and device-only workspaces, and
keeps the current page when it still exists. During a manual reload, the header
shows a spinner while the workspace stays interactive during network reads. A local edit supersedes an
older refresh. Cache installation waits for editing to finish. Connection failures
leave cached data available and show an error. Click reload to retry. Log out clears the saved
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

The bundle targets the current Mac's architecture and is ad-hoc signed by default.
Set `TACKLE_CODESIGN_IDENTITY` to sign with an installed code-signing identity.

```sh
security find-identity -v -p codesigning
TACKLE_CODESIGN_IDENTITY="<identity name or SHA-1 from the list>" bash scripts/bundle-macos.sh
```

The script fails if the specified identity cannot sign the bundle.
Distribution requires your own Apple Developer signing and notarization.

## Data and backups

Data, including pictures, lives in
`~/Library/Application Support/app.Tackle.Tackle/workspace.json`.
Quit Tackle before backing up or restoring it, and use one app instance per file.
Set `TACKLE_DATA_DIR=/path/to/folder` to use a different location.

Saves use atomic file replacement. Deleting a project or workspace requires typing
its name and saves a complete backup in the adjacent `backups/` folder first.
Malformed or unsupported files are preserved in a read-only error state; repair or
restore the file and restart. Workspace formats 1–5 are supported. Keep regular backups.

## Shortcuts

Use `⌘N` for a new issue, `⌘F` to search, `⌘1`–`⌘4` to switch views, and
`⌘Return` to save a dialog. Open Settings with `⌘,` or the full keyboard reference
with `⌘/`. Inside an issue editor, `⌘1`–`⌘9` focus fields instead of switching views.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo test --locked --all-features
```

See the [development guide](docs/DEVELOPMENT.md) for renderer snapshot commands
and scenes, icon generation, and detailed shortcuts; [AGENTS.md](AGENTS.md) for
contribution guidance; and [DESIGN.md](DESIGN.md) for the UI design system.
