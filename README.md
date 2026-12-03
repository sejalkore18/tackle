# Tackle

A native issue tracker for macOS, built with Rust and egui. Organize work into
teamspaces, projects, and issues. Works offline, with optional MongoDB accounts,
sync, and sharing.

![Tackle Kanban board](assets/previews/board.png)

## Features

- Kanban boards, grouped lists, project progress, and a workspace-wide Today view.
- Drag to reorder issues or move them from Backlog through Done.
- Markdown descriptions, pasted pictures, and subtasks.
- Priorities, assignees, labels, stars, estimates, and cycles.
- Search and filters, including saved filters for individual status columns.
- Copy an issue draft as a structured task for an AI agent.
- Keyboard navigation, native window controls, and local saves.

Done columns show the last seven days; use **Show all → Apply** for older issues.

## Run

Requires macOS 12+, [Rust 1.88+](https://rustup.rs), and Apple's command line tools
(`xcode-select --install`).

```sh
cargo run --locked
```

## Accounts and sync

Sign-in and MongoDB sync need a build with an embedded connection string. Copy
`config/mongodb-uri.example.txt` to `config/mongodb-uri.txt` (Git-ignored), put
the full URI on one line, and rebuild. Sign-in and sync are unavailable without it.

> Anyone with the executable can extract the embedded URI and its credentials.
> Keep such builds private.

- Edits save locally first and sync to MongoDB in the background; the header's
  reload icon refreshes manually. Conflicts are preserved for a manual merge.
- Each workspace can be Local or MongoDB. Share a MongoDB workspace in
  **Settings → Collaborators** by username.
- Deleting a MongoDB workspace (owner only, typed-name confirmation) permanently
  drops it for everyone and creates no backup.

See [docs/ACCOUNTS.md](docs/ACCOUNTS.md) for required database permissions, the
data layout, sessions, sync and conflict rules, deletion, and collaborators.

## Build a macOS app

```sh
bash scripts/bundle-macos.sh
open dist/Tackle.app
```

The bundle targets this Mac's architecture and is ad-hoc signed. To sign with an
installed identity (from `security find-identity -v -p codesigning`), set
`TACKLE_CODESIGN_IDENTITY`. Distribution needs your own signing and notarization.

## Data and backups

Data, including pictures, lives in `~/Library/Application Support/app.Tackle.Tackle/`
(override with `TACKLE_DATA_DIR`). Quit Tackle before backing up or restoring it.

- Saves are atomic. Deleting a project requires its typed name and writes a full
  backup to `backups/` first.
- Malformed or unsupported files open read-only and are never overwritten.
  Workspace formats 1–5 are supported.

## Shortcuts

Use `⌘N` for a new issue, `⌘F` to search, `⌘1`–`⌘4` to switch views, and
`⌘Return` to save a dialog. Show or hide the sidebar with `⌘B` (outside text fields).
Open Settings with `⌘,` or the full keyboard reference with `⌘/`. Inside an issue editor, `⌘1`–`⌘9` focus fields instead of switching views.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo test --locked --all-features
```

- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md): renderer snapshots, icons, detailed shortcuts
- [AGENTS.md](AGENTS.md): contribution rules · [DESIGN.md](DESIGN.md): UI design system
- [web/](web/README.md): the web app · [tackle-mcp/](tackle-mcp/README.md): MCP server and agent skills
