# Tackle

A native Rust issue tracker for macOS, inspired by Linear. Teamspaces contain projects; projects contain issues. A focused charcoal interface keeps the work in view.

![Tackle Kanban board](assets/previews/board.png)

## Features

- Create and switch between teamspaces, each with multiple projects.
- In Settings → Projects, delete an individual project after typing its name. Its issues and pictures are removed together, with a complete backup saved first.
- Open Settings with the gear beside Personal workspace or `⌘,`. Delete the selected workspace after typing its name; its projects and issues are removed together. A complete backup is saved first in the `backups/` folder beside `workspace.json`.
- Create, edit, and delete issues with stable project identifiers (PLT-1, PLT-2…).
- Track Backlog → In progress → In review → Done.
- Open Today for a workspace-wide board with In progress, In review, and issues completed today. Dragging updates the same issues on their project boards. The date follows your Mac’s timezone and rolls over at local midnight. Older Done issues without recorded completion times remain on their project boards.
- Drag cards between columns or reorder them within a column. Full-card previews, insertion markers, and edge scrolling help place cards precisely; ordering is saved locally.
- Switch between the Kanban board and a grouped issue list.
- Add descriptions, priorities, free-form assignees, and labels.
- See when an issue was created in its properties. Dates display in your Mac’s local timezone; older issues without a recorded date show “Not recorded”.
- Paste pictures into an issue description with `⌘V` or **Paste image**. Pictures stay in the draft until you save, and can be removed before saving. Use the copy icon on a thumbnail, **Copy image** in its preview, or `⌘C` while viewing a picture to copy the full-resolution image.
- Search titles, IDs, descriptions, labels, and assignees; filter by priority or “assigned to me”.
- View project progress and all issues within the selected teamspace.
- Save every change locally, using atomic file replacement. Failed saves do not change the in-memory workspace.

This version is single-user and offline. Teamspaces organize local data; they do not invite people or synchronize across computers. Assignee names are labels, not user accounts. A small editable sample workspace appears on first launch.

## Run

Install Rust 1.88 or newer with [rustup](https://rustup.rs), plus Apple's command line tools (`xcode-select --install`). Then:

```sh
cargo run --locked
```

## Build a macOS app

```sh
bash scripts/bundle-macos.sh
open dist/Tackle.app
```

The bundle builds for the current Mac's architecture (Apple Silicon or Intel). It is locally ad-hoc signed. Distribution to other Macs requires your own Apple Developer signing and notarization. macOS 12+ is the supported target; the current architecture and OS are verified during development, other combinations require testing.

## Data and backup

On macOS the data file is `~/Library/Application Support/app.Tackle.Tackle/workspace.json`. Quit Tackle before backing up or restoring this file. Use only one running instance against a given file. To start with isolated data, set `TACKLE_DATA_DIR=/path/to/folder` before launching the binary.

Pictures are embedded as PNG data in the same workspace file, so a backup includes the images. New issues and status changes use workspace format 4, which records completion timestamps for Today. Formats 1–3 still load, with missing creation and completion dates left unknown. Older Tackle builds reject newer formats to preserve the file.

Malformed or unsupported files are preserved and put the app into a read-only error state; repair or restore the file and restart. Keep regular backups of important work.

## Shortcuts

- `N` or `⌘N`: new issue (`N` only outside text fields)
- `⌘,`: settings
- `⌘K`: search
- `⌘1` / `⌘2`: board / list
- `⌘Return`: save a dialog
- `Escape`: cancel a drag or close a dialog without saving

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

Typography uses [Inter](https://github.com/rsms/inter) under the SIL Open Font License (bundled in `assets/fonts/OFL.txt` and the app resources). Icons are drawn as vectors.

The Tackle app icon is embedded in the executable for the Dock and included as an `.icns` resource for Finder. Regenerate both from the same artwork on macOS with:

```sh
swift scripts/make-icon.swift /tmp/Tackle.iconset assets/Tackle.png
iconutil -c icns /tmp/Tackle.iconset -o assets/Tackle.icns
```

The UI uses [eframe/egui](https://docs.rs/eframe/0.33.3/eframe/). Domain logic and file storage are independent of the UI in `src/model.rs` and `src/storage.rs`.

## Renderer snapshots

The optional `snapshots` feature captures only Tackle's framebuffer and is excluded from the normal app build. Point it at a disposable data folder and an absolute output path:

```sh
TACKLE_DATA_DIR=/tmp/tackle-preview \
TACKLE_SNAPSHOT_SCENE=board \
TACKLE_SNAPSHOT_TO="$PWD/board.png" \
cargo run --locked --features snapshots
```

Scenes: `today`, `settings`, `delete-project`, `delete-workspace`, `board`, `image`, `workspace`, `drag`, `list`, `projects`, `issue`, `new-issue`, `project`, and `teamspace`. The snapshot build exits after saving a settled frame. Checked examples are in `assets/previews/`.
