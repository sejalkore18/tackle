# Working on Tackle

Tackle is a native, single-user, offline Rust/macOS issue tracker built with
`eframe`/`egui`. Preserve existing behavior and saved data before pursuing cleanup
or optimization. Rust 1.88 is the minimum supported version (edition 2024).

## UI consistency

Before adding or modifying UI, read [DESIGN.md](DESIGN.md). Reuse its palette,
typography, spacing, component treatments, semantic colors, and interaction rules.
Check the referenced implementation for exact behavior. Update DESIGN.md alongside
intentional shared design changes; preserve the existing style for other work.

## Architecture and ownership

- `src/model.rs`: workspace records, identifiers, validation, migrations, issue
  ordering, and timestamps. Keep domain rules independent of the UI and filesystem.
- `src/storage.rs`: data location, validated loading, atomic saves, and backups.
- `src/pictures.rs`: serialized PNG data, image limits, encoding, and decoding.
- `src/main.rs`: application state, navigation, keyboard handling, and coordination
  between UI actions and persistence. Avoid adding unrelated feature code here.
- `src/board.rs` and `src/issue_list.rs`: render saved issues and return actions.
  Borrow issues while painting; clone a complete issue only when creating a draft.
- `src/project_overview.rs`: borrowed project rendering and navigation actions.
  Project/issue summaries belong in `model.rs` and should use one pass over issues.
- `src/*_editor.rs`, `src/settings.rs`, and `src/workspace_switcher.rs`: focused UI
  components. Draft changes remain local until the user saves.
- `src/description_images.rs` and `src/markdown_preview.rs`: clipboard/picture
  editing and offline Markdown rendering, respectively. Parsed Markdown is shared
  through `Arc`; avoid adding deep clones of the parsed document.
- `src/design.rs` and `src/motion.rs`: shared visual primitives and animation.
  Reuse these to keep spacing, colors, icons, dropdowns, and motion consistent.
- `src/window_chrome.rs`: macOS AppKit integration. Keep native code behind target
  guards and document each unsafe operation's lifetime/threading assumptions.
- `tests/workspace.rs`: public model/storage integration tests.
  `src/app_tests.rs`: application interaction tests using headless egui frames;
  component-specific unit tests live beside their implementation.

Prefer small functions and cohesive modules. Use names from the domain (workspace,
teamspace, project, issue, draft). Keep APIs private unless a caller outside the
module needs them. Introduce abstractions when they remove real duplication or
clarify ownership; avoid speculative frameworks and unrelated rewrites.

## Data safety is part of the feature

- Route UI mutations through the app's commit helpers. Apply a change to a cloned
  workspace, validate and save it, then replace live state only after success.
  Preserve the no-op handling for drag moves and the backup path for project deletions.
- Never modify or silently reset malformed/unsupported saved data. Keep storage
  errors visible and preserve the read-only failure state.
- Keep record IDs, project issue numbers, and saved order stable. Preserve loading
  of supported workspace versions (currently 1–5), serde defaults, and unknown
  legacy creation/completion dates. Schema changes require deliberate versioning
  and round-trip/migration tests; cleanup must not change the persisted format.
- Workspace deletion is owner-only and permanent: retain typed-name confirmation,
  drop the MongoDB database, revoke all memberships, purge linked local caches and
  managed backup contents, and create no backup. Preserve content-free deletion
  receipts and resumable cleanup so stale clients cannot recreate deleted data.
  Project deletion still requires a durable complete backup and typed-name confirmation.
- Keep pictures draft-only until save, enforce existing size/count/dimension limits,
  and preserve full-resolution RGBA data when copying. Keep Markdown source intact.
- Use `TACKLE_DATA_DIR` with a disposable directory for manual runs and snapshots.
  Never exercise tests against the user's real application data or backup folder.

## Rust and performance conventions

- Use `Result` for fallible input, clipboard, image, and filesystem operations;
  propagate useful errors to the existing UI. Avoid new production `unwrap()` or
  `expect()` calls except for documented bundled-asset/internal invariants.
- Keep rendering separate from mutations: return actions, end read borrows, then
  apply actions through the app. Do not clone descriptions or embedded base64
  pictures every frame merely to satisfy the borrow checker.
- Preserve keyboard shortcuts, widget IDs, focus, scrolling, drag cancellation,
  settle animations, local timezone behavior, and minimum-window-size layouts.
- Cache expensive parsing/texture creation where ownership and invalidation are
  clear. Measure suspected hot paths before introducing persistent caches.
- Audit dependency features before adding a crate. Keep the lockfile checked in,
  use `--locked`, and avoid unrelated version updates. Retain Unicode font fallback
  and native clipboard image support when reducing build size.
- Keep renderer capture/synthetic input behind the `snapshots` feature. The normal
  release must not depend on snapshot environment variables or capture code.
- Measure release size using the same toolchain, architecture, and feature set.
  Release linking uses full LTO and one codegen unit; do not trade away behavior
  (for example panic unwinding or text coverage) merely for a smaller executable.
- Remove assets only after checking source references, scripts, bundle resources,
  documentation, and license obligations. Keep editable branding source assets.
  After regenerating icons, run `scripts/optimize-icons.py` as documented in the
  README. Optimization must preserve pixel data, color metadata, and every ICNS
  representation; never reduce resolution or change colors to shrink the bundle.

## Verification and delivery

Work on a dedicated branch unless the user requests another name. Never commit or
push directly to `main` (or another long-lived branch); push/merge only when the
user asks for it.

- Name branches `type/kebab-case-description`, using the Conventional Commit types
  (`feat`, `fix`, `refactor`, `chore`, `docs`, `test`, `perf`, `ci`, `build`), e.g.
  `feat/ultraviolet-ink-redesign` or `fix/mongo-lease-recovery`.
- Use lowercase and hyphens only; keep names short and descriptive.
- Name a branch by the kind of change, never by the tool that made it (no `codex/`
  or `claude/` prefixes). Use `ci/` for CI/CD work.
- Add an environment suffix (`-dev`, `-prod`) only for a hotfix to that environment.
- Existing `codex/` branches keep their names; use the new format for new work.

Before completing a code change, run the checks for every area it touches. For the
native app (`src/`, `tests/`, `assets/`, `scripts/`, `build.rs`, `Cargo.toml`,
`Cargo.lock`):

```sh
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo test --locked --all-features
bash scripts/bundle-macos.sh
```

In a stack of dependent draft PRs, the full-LTO release bundle may run once, on the
top branch of the stack (which contains every earlier change), before any PR in the
stack leaves draft.
Run it on the earlier branch itself when that branch changes `Cargo.toml`,
`Cargo.lock`, `build.rs`, `assets/`, `scripts/bundle-macos.sh`, or
`src/window_chrome.rs`. A bundle failure on the top branch is fixed on the branch
that caused it, and later branches are rebased onto the fix.

For `web/`, run `npm run typecheck`, `npm run format:check`, and `npm test`. For
`tackle-mcp/`, run `npm run build` and `npm test`, plus `npm run test:mongodb` when
the change touches MongoDB access.

Use meaningful regression tests for behavior changed by a refactor: persistence
failure must leave memory and disk intact, legacy data must round-trip, and UI
actions must continue to operate on the original issue. Do not add tests that only
repeat implementation details. Preserve existing tests when moving code.

For rendering/layout changes, use the renderer snapshot commands and scenes in
`README.md`, inspect the results, and exercise relevant interactions. Native window
changes also need `TACKLE_NATIVE_CONTROLS_VERIFY=1`. Do not regenerate checked-in
previews for a behavior-preserving cleanup unless the visuals intentionally change.

Report what changed, which checks ran, measured optimization results, and any
verification limits. If a check cannot run, explain the actual blocker rather than
claiming the feature is regression-free.
