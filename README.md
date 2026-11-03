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

To build and open the app bundle:

```sh
bash scripts/bundle-macos.sh
open dist/Tackle.app
```

The bundle targets the current Mac's architecture and is ad-hoc signed.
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

[GitHub Actions](.github/workflows/check.yml) runs checks and tests on stable Rust
and Rust 1.88 for pushes and pull requests, with a manual trigger available.
Successful runs provide a macOS app bundle artifact for 14 days.

See the [development guide](docs/DEVELOPMENT.md) for renderer snapshot commands
and scenes, icon generation, and detailed shortcuts; [AGENTS.md](AGENTS.md) for
contribution guidance; and [DESIGN.md](DESIGN.md) for the UI design system.
