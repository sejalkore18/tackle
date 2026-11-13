# Development

Run these commands from the repository root.

```sh
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo test --locked --all-features
```

[GitHub Actions](../.github/workflows/check.yml) runs on every push and pull request,
and can also be started manually from the Actions tab. Separate macOS jobs check
formatting and Clippy, and run the default- and all-feature test suites on stable
Rust and the minimum supported Rust 1.88. After those checks pass, a bundle job
builds the ad-hoc signed app and uploads `Tackle-macOS` as a downloadable artifact
for 14 days. Tests use a disposable `TACKLE_DATA_DIR` in the runner's temporary
directory. New runs cancel older runs for the same event and branch or pull request.

See [AGENTS.md](../AGENTS.md) for architecture, data-safety rules, and contribution guidance.
See [DESIGN.md](../DESIGN.md) for the UI design system, exact palette, typography, component patterns, and visual review guidance.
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

## Renderer snapshots

The optional `snapshots` feature captures only Tackle's framebuffer and is excluded from the normal app build. Point it at a disposable data folder and an absolute output path:

```sh
TACKLE_DATA_DIR=/tmp/tackle-preview \
TACKLE_SNAPSHOT_SCENE=board \
TACKLE_SNAPSHOT_TO="$PWD/board.png" \
cargo run --locked --features snapshots
```

Scenes: `keyboard` (keyboard-opened status menu and focus outline), `shortcuts`, `shortcuts-editor`, `shortcuts-controls`, `filter-badges`, `filter-dropdown-checked`, `filter-dropdown`, `filter-assignee`, `column-filter`, `filtered-history`, `today`, `settings`, `delete-project`, `delete-workspace`, `delete-project-after-issue`, `delete-workspace-after-issue`, `board`, `image`, `workspace`, `drag`, `list`, `projects`, `issue`, `subtasks`, `cycle-dropdown`, `estimate-dropdown`, `splash`, `icons`, `label-dropdown`, `markdown`, `modal-long`, `new-issue`, `project`, `project-edit`, `project-edit-long`, `project-copy`, `project-order`, and `teamspace`. Add `TACKLE_SNAPSHOT_SMALL=1` to capture at the minimum 1000 × 600 window size. The snapshot build exits after saving a settled frame. Checked examples are in `assets/previews/`.


Collaborator settings scenes are `collaborators`, `collaborators-error`, and
`collaborators-empty` (no Workspace access block).

Error scenes are `conflict` (saved local/remote conflict banner), `conflict-details`
(open diagnostic popup), `issue-conflict`, `project-conflict`, `storage-error`,
`sync-error`, `unexpected-error`, `sign-in-error`, `project-error`,
`workspace-error`, and `image-error`.
Check representative banners, forms, and Details at normal and minimum window
sizes in both appearances. Error notices must keep recovery actions reachable and
retain the full diagnostic text for Copy details. To verify behavior manually with
disposable account data, open an issue/project draft, change a different field
through another client, then save: both edits should remain. Repeat with the same
field: the local edit must remain available with a conflict message and no silent
remote overwrite. Resolve the shown fields and retry without signing out.

To record a deterministic drag-and-drop animation for visual review, the snapshot build can capture 75 frames at a simulated 60 fps into a directory:

```sh
TACKLE_DATA_DIR=/tmp/tackle-motion-data \
TACKLE_SNAPSHOT_SCENE=drop \
TACKLE_SNAPSHOT_SEQUENCE=1 \
TACKLE_SNAPSHOT_TO=/tmp/tackle-motion-frames \
cargo run --release --locked --features snapshots
```

Use `drag-return` to review an issue card returning to its source. For the sidebar, use `project-order` to record a successful reorder and `project-order-return` to record an outside drop. The capture code is excluded from the regular app build.

On macOS, add `TACKLE_NATIVE_CONTROLS_VERIFY=1` to a renderer snapshot command to check the inset AppKit buttons and the application header click regions. This verification runs only in snapshot builds.

## Keyboard shortcuts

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
