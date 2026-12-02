# Tackle UI design guide

This document describes the existing Tackle interface and the rules for extending
it. Read it before adding or modifying UI. Preserve the current visual identity,
interaction behavior, and information hierarchy unless a redesign is explicitly
requested. Pair this guide with [AGENTS.md](AGENTS.md) for code and data-safety rules.

Measurements below are **egui logical points**. Native renders at a zoom factor of
1.0, so one point equals one CSS pixel in the [web application](web/) and both
clients show the same sizes on the same display. Display scale affects only the
final rasterization.

## 1. Design direction

Tackle is a focused desktop workspace for organizing issues. Its aesthetic,
“ultraviolet ink”, is a dense, quiet interface with Dark and Bluelight appearance
options. Dark uses violet-tinted blacks and lilac-grey neutrals. Bluelight uses
blue-slate surfaces and brighter metadata. Both use fine borders, raised
surfaces lit along their top edge, IBM Plex typography, and one ultraviolet action
color. Native macOS window behavior and the offline-first workflow are unchanged.

Tackle's signature is the **identifier tag**: issue and project keys are drawn as
small pointed tags with a punched hole in the project's color (`design::id_tag`).
Use it wherever an issue reference or project key is shown as identity. Keep other
decoration quiet so the tag stays recognizable.

Use these principles when deciding how a new feature should look:

- **Content leads.** Issue titles, descriptions, and work state have priority over
  decoration. Use subdued metadata and compact supporting controls.
- **Depth comes from small differences.** Separate the sidebar, canvas, wells,
  cards, and overlays with related dark surfaces, hairlines, and measured shadows.
- **Violet communicates action and selection.** Reserve the strongest filled
  violet treatment for a screen or dialog's primary action.
- **Color has a role.** Status, priority, labels, and project identity use stable
  mappings. Pair color with text or a recognizable symbol.
- **Compact does not mean crowded.** Keep metadata small and aligned, but give
  titles, prose, dialogs, and grouped content room to breathe.
- **Interaction feels continuous.** Preserve short hover transitions, full-card
  drag previews, and motion back to the saved position when a move is cancelled.
- **Desktop conventions remain familiar.** Retain native window controls,
  Command-key shortcuts, predictable focus, and clear Save/Cancel behavior.

New screens should reuse this language. Large decorative gradients, frosted-glass
panels, oversized promotional headings, arbitrary bright surfaces, and a second
icon/font family would change the established aesthetic. The existing subtle
avatar gradient and drag glows are localized effects, not general panel styles.

## 2. Source of truth and UI design patterns

The implementation uses immediate-mode `eframe`/`egui`, with reusable painted
primitives and feature-specific components. It is not a CSS theme or a retained
widget hierarchy. Names in the tables refer to Rust functions and palette roles;
additional surface descriptions are documentation labels, not new code tokens.

| Concern | Authoritative implementation |
| --- | --- |
| Theme palettes and appearance persistence | [src/theme.rs](src/theme.rs), especially `Theme::palette`, `apply`, `Appearance` |
| Global style, fonts, app shell, status/label mapping | [src/main.rs](src/main.rs), especially `configure`, `status_color`, `priority_color`, `label_color` |
| Icons, text weights, buttons, chips, tabs, dropdown styling | [src/design.rs](src/design.rs) |
| Error notices, diagnostic details and recovery actions | [src/feedback.rs](src/feedback.rs) |
| Timing, easing, hover and drag poses | [src/motion.rs](src/motion.rs) |
| Board wells, placement feedback, scrolling and drag state | [src/board.rs](src/board.rs) |
| Grouped issue rows | [src/issue_list.rs](src/issue_list.rs) |
| Project roadmap and metrics | [src/project_overview.rs](src/project_overview.rs) |
| Issue modal, properties and subtasks | [src/issue_editor.rs](src/issue_editor.rs) |
| Description formatting, attachments and Markdown | [src/description_toolbar.rs](src/description_toolbar.rs), [src/description_images.rs](src/description_images.rs), [src/markdown_preview.rs](src/markdown_preview.rs) |
| Workspace navigation and creation | [src/workspace_switcher.rs](src/workspace_switcher.rs), [src/teamspace_editor.rs](src/teamspace_editor.rs), [src/project_editor.rs](src/project_editor.rs) |
| Settings and destructive confirmations | [src/settings.rs](src/settings.rs) |
| Local welcome and sign-in form | [src/sign_in.rs](src/sign_in.rs) |
| Native titlebar integration | [src/window_chrome.rs](src/window_chrome.rs) |

### Component and state patterns

1. **Shared primitives, local composition.** Extend `design.rs` when a visual
   primitive is shared. Compose feature-specific layout in its existing module.
   Reuse the nearest existing component before introducing a variant.
2. **Paint, then apply actions.** Render saved records through borrows, return
   actions, and apply them in the application coordinator after rendering. Do not
   write storage from a painter or clone large records on every frame.
3. **Draft-based dialogs.** Controls edit a draft. Save commits it; Cancel/Escape
   discards it. Copying an identifier, image, or agent prompt does not save a draft.
4. **Explicit navigation state.** Navigation belongs to the app's `View`, selected
   teamspace/project, and dialog state. Avoid a parallel navigation system.
5. **Stable identity.** Retain widget IDs and scroll-area IDs across frames. IDs
   govern focus, popup anchoring, interaction tests, and animations.
6. **Layout and hit regions stay coherent.** Custom painting must have a matching
   `Response` and interaction rectangle. Animate card paint without moving its
   underlying layout/click target.

If this guide and implementation diverge, inspect the implementation and current
renderer output before changing either. Correct documentation drift explicitly;
do not use an old screenshot as justification for silently redesigning the UI.

## 3. Color palette

### Theme selection

Settings → Appearance provides Dark and Bluelight buttons in one row.
Reserve 156 points for the 148-point picker and its gap so both choices fit
beside the caption at the minimum window size. A selected button has a violet
outline; all options support Tab and Return/Space with the shared focus
indicator. Selection applies immediately after a successful atomic save to the
installation's `appearance.json`, alongside the base repository. Dark remains the
default. The choice survives restarts, workspace/account switching, and logout;
it is not synced or stored in workspace records. Invalid/unsupported appearance
files remain preserved and block preference writes until resolved. Previously
saved retired theme names load as Dark without rewriting the file; selecting
Bluelight saves through the normal preference commit path. The palette keeps
its `sejal` preference identifier and widget IDs, preserving existing selections
and distinguishing it from the retired pale theme's `light` identifier.

Rendering obtains its `Palette` from the current egui context using
`theme::palette`; helpers without a UI receive the palette explicitly. Keep
palette state per context and preserve IDs, geometry, typography, and motion
across appearances. Use theme tokens for custom painting, dropdowns, editors,
Markdown, errors, and native app content. White primary-action text and image
pixels retain their original colors.

### Core tokens

The historical uppercase token names below describe Dark's palette fields
(`BG` → `Palette::bg`, etc.). Values are defined in `theme.rs`.

| Rust token | Hex | RGB | Existing role |
| --- | --- | --- | --- |
| `BG` | `#0B0A10` | 11, 10, 16 | Main canvas and recessed input areas |
| `SIDEBAR` | `#08070C` | 8, 7, 12 | Sidebar; global window surface |
| `CARD` | `#14121C` | 20, 18, 28 | Cards, controls, dropdowns, subtle row hover |
| `BORDER` | `#221F2D` | 34, 31, 45 | Hairlines, outlines and low-emphasis separators |
| `TEXT` | `#EEEBF6` | 238, 235, 246 | Primary content and selected labels |
| `MUTED` | `#A39FB7` | 163, 159, 183 | Secondary text, metadata, inactive icons |
| `SUBTLE` | `#827D9A` | 130, 125, 154 | Tertiary metadata, quiet captions and hints |
| `ACCENT` | `#A796FF` | 167, 150, 255 | Selection markers, review state, emphasis |
| `PRIMARY` | `#6D4EF5` | 109, 78, 245 | Filled primary action (ultraviolet) |

Use `TEXT` for information the user must read to complete a task. `SUBTLE` is not
a substitute for primary labels or actionable error text. This palette documents
existing values; it is not a claim that every combination has a verified contrast
rating. Check contrast and legibility when adding new pairings.

### Bluelight palette

Bluelight uses the blue-slate palette from [DESIGN-LIGHT.md](DESIGN-LIGHT.md).
Use `bg #11131A`, `sidebar #0F1117`, `card #1B1F2B`, `border #2E3443`,
`text #F1F5F9`, `muted #BAC6D8`, `subtle #9EADC4`, and `accent #98A1FF`.
Board wells use `#151822`, modals `#181B25`, recessed controls `#101219`, and
progress tracks `#0F1118`. Hover and active fills are `#232837` and `#2B2F43`.
Card hover uses `#202534`. Native text selection uses `#3B3658`. Primary actions
use white text on `#635FD8`, with `#6C67E0` on hover and `#5753C7` when pressed.
Filled accent checkboxes and the Done status check use `#11131A` ink on native.

Bluelight applies its own status, priority, and project hues in the existing
components. Saved project color indexes remain stable.
The shared contrast tests require at least 4.5:1 for text, semantic chips, and
primary-action states, and at least 3:1 for filled checkbox checkmarks. Verify
that Bluelight's canvas, sidebar, wells, and cards remain lighter than Dark.

### Shared categorical/project palette

`Palette::categories` is ordered and project colors are selected with
`categories[color % 6]`.
Preserve its ordering: existing saved projects store the color index.

| Index | Hex | RGB | Existing association |
| --- | --- | --- | --- |
| 0 | `#A796FF` | 167, 150, 255 | Violet; accent, Feature label, review |
| 1 | `#3DD9A0` | 61, 217, 160 | Green; completed work and positive feedback |
| 2 | `#F5BD4A` | 245, 189, 74 | Amber; in-progress work, Docs, filled stars |
| 3 | `#4BC8EE` | 75, 200, 238 | Cyan; Improvement label |
| 4 | `#FF7097` | 255, 112, 151 | Rose; Design and Bug labels |
| 5 | `#CAC6D8` | 202, 198, 216 | Neutral project identity option |

A project's chosen color is its identity, not its issue status or priority. Do not
reinterpret saved project color indexes when introducing a new feature.

### Semantic mappings

| Meaning | Color | Additional cue |
| --- | --- | --- |
| Backlog | `MUTED` | Ring of ten beads (not yet started) |
| In progress | Category 2 amber | Ring with a quarter sector |
| In review | `ACCENT` | Ring with a three-quarter sector |
| Done | Category 1 green | Solid disc with an ink check |
| Urgent priority | `#F2737B` / RGB 242, 115, 123 | Priority bars and priority label/tooltip |
| High priority | `#F5A33B` / RGB 245, 163, 59 | Priority bars and priority label/tooltip |
| Medium / Low / None priority | `MUTED` | Two / one / zero active bars respectively |
| Design / Bug labels | `#FB7185` | Visible label text |
| Feature label | `ACCENT` | Visible label text |
| Improvement label | `#22D3EE` | Visible label text |
| Docs label | `#FBBF24` | Visible label text |
| Other labels | `MUTED` | Visible label text |

Urgent and High both use three active priority bars; preserve the color and text
cues rather than inventing a new bar count. Reuse `draw_status`, `status_dot`,
`design::priority`, `label_color`, and `badge` so mapping stays consistent.

### Additional surfaces and interaction colors

These are existing component-specific values, not replacements for core tokens.

| Surface/state | Value | Where it belongs |
| --- | --- | --- |
| Board well / roadmap project frame | `#0E0D14` | Board lanes, list groups and roadmap cards |
| Modal body | `#100F16` | Shared editor modal frame and welcome card |
| Board/List segmented-control housing | `#07060A` | Toolbar view switch |
| Roadmap progress track | `#060509` | Behind project completion fill |
| Global hovered widget | `#1B1925` | Default egui widget fill |
| Global hover outline | `#4D4472` | Hovered widgets and hovered issue cards |
| Global active widget | `#241F33` | Default egui active-widget fill |
| Text selection background | `#3A2F66` | Text selection with `ACCENT` outline |
| Primary action hover/focus | `#7254F6` | `primary()` button |
| Primary action pressed | `#5D3FE0` | `primary()` button |
| Primary action text | `#FFFFFF` | Filled primary action only |
| Modal scrim | RGBA 3, 4, 8, 180 | Shared modal backdrop; keeps the board faintly visible; alpha is on a 0–255 scale |
| Error surface tint | `#44252A` | Mixed into `CARD` at 16% for error notices |
| Settings destructive emphasis | `#E17382` | Deletion labels and destructive accents |
| Settings delete action fill | `#A63E4E` | Confirmed destructive action |
| Issue delete action fill | `#AA414D` | Issue-editor destructive action |

Errors use the shared notice treatment in `feedback.rs`, rather than bare red
paragraphs or large solid red banners. Keep destructive confirmations separate:
their existing danger colors still communicate permanent actions.

Notices use an 8-point radius, 12-point inset, a 20-point alert icon, a subtle tinted
surface, and a 1-point border. Error borders mix `BORDER` with `danger` at 22%;
concurrent-edit notices use `high` amber with a 3.5% tint in `CARD`. Titles use
12-point semibold `TEXT`; guidance uses 11.5-point `MUTED`. Compact inline
validation omits a redundant title and keeps the actionable message beside the
form. App-wide toasts stack in the bottom-right corner with a 20-point inset,
8-point spacing, and a maximum width of 400 points. They overlay the current page
without moving its content and sit below open dialogs.

Long messages and diagnostic codes belong in a Details popup, with the existing
dropdown surface, a scroll area capped at 35% of the viewport (100–260 points),
and a keyboard-accessible Copy details action. Keep complete diagnostics available;
do not truncate saved errors or infer that unknown failures left data unchanged.
Details/Retry/Dismiss actions have 28-point minimum hit height and visible focus.
Critical storage failures remain visible and read-only; unresolved conflicts cannot
be dismissed. Retry only when the underlying operation supports it.

Concurrent edits use “Changes need review” and explain whether a draft or a saved
local change is preserved. Latest remote values appear in Details. “Keep local and
sync” explicitly acknowledges saved conflicts. Drafts remain open and rebase for
review; a second explicit Save checks any further intervening edit. Sign-out is
not required to retry synchronization.

### Derived colors

`design::mix(a, b, weight)` linearly blends RGB channels and truncates them to
integers. It returns an opaque color; it is not alpha compositing. Reuse the
formula where the current UI uses a derived fill instead of approximating its hex.

| Treatment | Existing formula |
| --- | --- |
| Selected sidebar row | `mix(SIDEBAR, ACCENT, 0.10)`, accent icon, medium label |
| Selected filter / hovered filter | `mix(BG, TEXT, 0.09)` / `mix(BG, TEXT, 0.04)` |
| Selected dropdown item | `mix(CARD, ACCENT, 0.18)` |
| Hovered/active dropdown item | `mix(CARD, TEXT, 0.08)` |
| Label-chip background | `mix(CARD, label_color, 0.11)` |
| Label-chip text | `mix(label_color, TEXT, 0.20)` |
| Shortcut keycap face | `mix(CARD, TEXT, 0.05)` over a darker 1.5-point lip |

Do not treat alpha glows, selection fills, category chips, and primary-action
fills as interchangeable accent treatments.

## 4. Typography

### Families and weights

All fonts are bundled and work offline. Keep their SIL Open Font License files in
`assets/fonts/` and the application resources.

| Role | Family / bundled file | Rust entry point |
| --- | --- | --- |
| Interface text, regular | IBM Plex Sans / `IBMPlexSans-Regular.ttf` | `FontId::proportional(size)` or `RichText::size` |
| Emphasized content, medium | IBM Plex Sans / `IBMPlexSans-Medium.ttf` | `design::medium(size)` |
| Headings and stronger labels, semibold | IBM Plex Sans / `IBMPlexSans-SemiBold.ttf` | `design::semibold(size)` |
| Identifiers, dates, counts, shortcuts, code | IBM Plex Mono / `IBMPlexMono-Regular.ttf` | `FontId::monospace(size)` or `RichText::monospace()` |
| Symbol fallback (for example ⌥) | JetBrains Mono / `JetBrainsMono-Regular.ttf` | Second font in every family chain |

`configure()` registers named `medium` and `semibold` families. Use those helpers
for interface weights rather than assuming `.strong()` selects the bundled
semibold family. Markdown bold is handled by its existing renderer. Keep egui's
fallback font data and proportional/monospace fallback chains for glyph coverage;
do not trim them merely because the bundled Latin UI fonts look sufficient.

### Existing type hierarchy

These are representative component roles, not a universal scale to apply blindly.

| Role | Size | Family/weight |
| --- | --- | --- |
| Roadmap page title | 26 | Semibold |
| Settings page title / welcome heading | 24 | Semibold |
| Issue editor title | 24 | Semibold, 30-point line height |
| Project-creation heading | 18 | Semibold |
| Roadmap project name | 15 | Semibold |
| App identity / roadmap metric values | 14 | Semibold |
| Grouped list issue title | 13.5 | Regular |
| Default body / sidebar navigation | 13 | Regular |
| Board issue title | 13.5 | Medium |
| Board lane / grouped-list status heading | 13.5 | Semibold |
| Primary button / modal Cancel label | 12.5 | Regular |
| Default button / dropdown body and rows | 12 | Regular |
| Property captions / description heading | 11.5 | Regular |
| Label-chip text | 11 | Regular |
| Board issue identifier / list count | 11 | Monospace |
| Shortcut badges / compact metadata | 10.5 | Monospace |
| Dropdown section headings | 10 | Monospace |
| Markdown paragraph | 13.5 | Regular with inline style handling |
| Markdown code block | 12.5 | Monospace |

Markdown headings use 21, 18, 16, 15, 14, and 13.5 points for levels 1–6. Keep the
preview's heading/list/code/table hierarchy in its renderer instead of styling
Markdown blocks like application chrome.

Use sentence case for actions, property names, and section headings. Group
headings use `design::section_label` (11.5-point semibold `MUTED`); dropdown
sections use `design::dropdown_heading`. Do not add tracked all-caps eyebrows,
monospace captions for prose metadata, or labels above content that already
explains itself. Monospace is for identifiers, counts, dates, and code. Truncate compact metadata deliberately; wrap issue titles
and description content where their existing components do.

## 5. Layout, spacing and density

### Application shell

- Initial native viewport: 1280 × 800; minimum: 1060 × 660. The minimum keeps
  four board lanes at their 180-point minimum beside the sidebar. Board cards
  shrink their subtask track and truncate long label chips rather than widen.
- Sidebar width: 244. Keep workspace switching and creation actions at the top,
  navigation/projects in the middle, and account identity/settings at the bottom
  under one hairline. As on the web there is no shortcut hint strip; `N` and `⌘F`
  live in the keyboard reference.
  Show the signed-in username on one line, vertically centered beside its avatar,
  with its uppercase initial in the avatar and no subtitle. Truncate
  long usernames with a full-name tooltip, reserving room for the Settings button.
  Leave 16 points between the workspace selector and the New issue/search row.
- Workspace selector: one full-width 48-point button (radius 10) with a 30-point
  monogram in the workspace's category colour (category order by list position),
  the left-aligned name truncated on one line, its project count beneath, and
  up/down chevrons at the right. It opens a menu headed “Your workspaces” with
  26-point monograms, the current workspace highlighted with an accent check,
  and Create workspace last, after a separator. There is no separate create button.
- Shared header height: 48. Sidebar and main-content header baselines/borders align.
  The main-content header shows workspace/project breadcrumbs. Like the web
  header, Board, List and Today lead with a primary “+ New issue” action and the
  Projects view with “+ New project”; Settings has none. A shared 25-point reload icon button sits
  at the far right of this header, after New project in the Projects view. It uses
  the shared muted icon treatment and “Reload data” tooltip. A 15-point spinner
  replaces it during manual reload. Leave the header stable during automatic
  checks and keep controls available during network reads.
- Toolbar height: 56, with 20-point horizontal inset. It holds view tabs, the
  issue count, label tabs (11-point text, 2-point gaps, including Bug), and at the
  right the All priorities and All assignees dropdowns, the advanced-filter icon
  button (with its active-rule count), and search. Those right-hand controls share
  a 30-point height; dropdowns grow with their value up to 124 points, and search
  follows the web width, `clamp(144, window − 1178, 230)`. The quick dropdowns
  edit the same page filter as the advanced panel.
- Sidebar navigation rows: 32 high, 5-point radius, 3 × 20 accent selection marker.
  Drag a project row above or below another project in the same workspace to
  change its saved order. The lifted row follows the pointer within the sidebar
  and neighboring rows slide aside using the shared 180 ms easing. The lifted
  row outline and insertion line use the accent color. On release, rows settle
  into the saved order. Escape, focus loss, an outside drop, or a failed save
  returns them to their original slots.
- Board content inset: 20 × 20. List content inset: 24 × 16. Roadmap page inset:
  70 horizontally and 28 vertically. Match the destination view's existing density.

Native macOS traffic lights retain their AppKit behavior. Their intended center
is 23 native points from the top; `window_chrome.rs` handles coordinate conversion.
Use the existing header-inset and drag-region helpers. Do not replace native
controls with drawn circles or put new actions inside their hit regions. Fullscreen
uses the existing compact header behavior.

### Spacing and shape vocabulary

The app does not enforce a strict 4- or 8-point grid. Common small gaps are 4, 6,
7, 8, 10, and 12; larger content padding commonly uses 14, 16, 18, 20, and 24.
Choose the value used by the closest existing component rather than normalizing
the whole UI to a new spacing system.

| Element | Current geometry |
| --- | --- |
| Global item spacing | 7 horizontally, 5 vertically |
| Global button padding | 10 horizontally, 6 vertically |
| Default interaction height | 25 |
| Default widget radius | 7 |
| Icon-button hit rectangle | 25 × 25; glyph drawn inside a 5-point inset |
| Toolbar tabs | 28 high; 7-point radius; selected tab lit along its top edge |
| Secondary sidebar action | 32 high; 8-point radius |
| Primary action | Text size plus 30 horizontal / 16 vertical padding; 8-point radius, ultraviolet under-glow and light top lip |
| Chips | Fully rounded (radius = half height); typically 7 extra vertical points |
| Shortcut keycaps | 4-point radius with a darker lower lip (`design::keycap`) |
| Identifier tag | Pointed left end, 3-point corners, project-colored hole (`design::id_tag`) |
| Dropdown | 10-point radius; 6-point inner margin; 26-point interaction height |
| Board lane | 14-point radius; 12-point inner margin; 14-point column gap |
| Board issue card | 10-point radius; 14 horizontal / 12 vertical margin |
| Grouped list | 14-point outer radius; 44-point status heading; 46-point issue rows with a 14-point inset |
| Roadmap project card | 14-point radius; 20 horizontal / 18 vertical padding |
| Shared editor modal | 14-point radius; 1-point inner margin |
| Issue property row | 44 high with a 68-point caption and 32-point control |

Hairlines are usually 1 point using `BORDER`. Chip outlines are typically 0.6
points; some compact controls use 0.5–0.7. Keep those differences local. Borders
should define surfaces quietly rather than making every item look selected.
Each board lane is lit only by its status: a 28 × 2 point status-colored stroke
on the lane's top edge, aligned with the status symbol. Lanes have no glow.

### Responsiveness

Board columns have a minimum width of 180 and horizontal scrolling when needed;
columns retain their own vertical scrolling. Preserve edge scrolling during a drag.
List rows hide some trailing metadata at narrower widths (the existing threshold
is 800 points). Do not shrink issue titles to preserve every secondary field.

The issue modal follows the [web issue editor](web/src/components/issue-editor.tsx).
It is at most 1060 points wide with 48 points of viewport clearance and uses up
to 90% of the viewport height, capped at 860 points. Focus expands the dialog
to 96% of the viewport. The 56-point header and 64-point footer stay visible.
The document and Properties panel scroll independently. The inspector uses up
to 36% of the dialog width, capped at 320 points, with 20-point padding. The
document has 32-point padding. Validation notices sit above the footer.
Project creation uses 660-point content width; project detail editing uses 560 with
a bounded description area and a compact Save/Cancel footer. Teamspace and
destructive-confirmation modals use 480. Reuse the existing small-window behavior and long-label clipping.
Any new dialog must be checked at the minimum window size and with long names.

## 6. Component treatments

### Navigation, tabs and filters

Selected navigation combines an accent marker, a slightly raised dark fill, and
primary text. Inactive navigation uses muted text/icons. A hover is lighter than
resting chrome but does not look like a primary action. Reuse `nav`, `design::tab`,
and `design::filter_tab`; retain their padding, icon alignment, and selected states.

Issue filters use a panel laid out at 520 points and drawn at 0.9 (468 points)
with an 11-point radius, the shared charcoal
dropdown surface, a framed identity header, and a fixed action footer. The body
uses 16-point insets, compact semantic status/priority chips, and paired fields
with captions above recessed, outlined controls. Group fields into Workflow,
Dates, People & organization, and Details; keep date windows easy to reach in
column filters. Secondary sections scroll, with no scrollbar drawn as on the web,
while Apply, Cancel, and Clear/Show all remain visible on one 29-point footer line:
Clear is muted text at the left, Cancel a borderless text button with a hover fill,
and Apply the scaled primary action. Estimate bounds use optional numeric inputs; invalid input keeps
the draft open. Use shared status symbols, priority bars, and a vector filter icon.
Column panels identify the affected status in their header. Fields form a draft
until Apply; close/Cancel/Escape/outside click discards the draft.

A 48-point row beneath the toolbar, with 10-point vertical padding, shows every
active page and column rule as a compact badge. Page values use violet; column
values use the status color, with an
explicit column-name prefix. Clicking a badge opens its filter editor; its separate
× action removes only that rule. Column removals save through the app's preference
commit helper. Long values truncate with full-text tooltips; additional badges
scroll horizontally without wrapping or changing the row height. With no rules,
show a quiet “No additional filters” caption.

Board column controls occupy a compact row below the status heading so minimum-width
columns retain their heading, count, and add action. List groups place the same
control in their heading. The control is the web's quiet pill: 24 points high,
fully rounded, a `mix(well, text, 0.04)` fill with no border, a 12-point filter
glyph and 11-point muted text. Active rules turn it accent with a faint accent
outline. It shows its active window/count and, in subtle text, the number hidden
after page filters; long summaries end in an ellipsis. Keep filtered-empty groups reachable for recovery.
Done defaults to the last seven local calendar dates; Show all then Apply reveals
history. Date filters use local dates, Monday-based calendar weeks, inclusive
custom endpoints, and explicit unknown-date handling. Column preferences are scoped
to the current project or workspace-wide view and shared by Board and List.

### Buttons and menus

Use `primary()` for the shared flat violet primary action, `icon_button()`
for compact icon actions, and `design::action_button()` for sidebar actions with
shortcut badges. Destructive actions use the existing red confirmation treatment.
Keep labels short and specific: “Create project”, “Save”, “Cancel”, “Paste image”.

Every property menu should use both `design::dropdown_frame()` and
`design::dropdown_style()`. The menu has a charcoal fill, solid hover/selected
states, no bright gradient, and compact rows. Common property popups use 200–240
points of width. Anchor them to the full clickable control, including its label,
so clicking the middle of a badge reliably opens the picker.

The issue Assignee menu offers Unassigned, the signed-in account, other members
of the issue's workspace, and AI. The menu grows when members load and scrolls
when the list exceeds 260 points.
New issues default to AI. An existing assignment remains
visible even after the assignee loses workspace access.
Page and column Assignee filters include the same workspace members, AI, and
Unassigned. They also retain historical assignees on issues in that workspace.

### Cards, lists and roadmap

A board card has an identifier-tag/star/priority row, title, supporting description
or subtask progress, and a label/estimate/assignee footer without a divider. The
lane already shows status, so cards do not repeat the status symbol. Each lane
ends with a quiet 32-point "New issue" row (plus glyph, subtle 12-point text,
lit on hover or focus) that opens a draft in that lane's status; it is hidden
while a card is being dragged. Narrow cards
drop the estimate before it can collide with the assignee. Keep identifier/priority
metadata subordinate to the title. Hover moves the fill toward `CARD_HOVER`, tints
the outline toward the hover outline, and increases elevation; every card keeps a
one-point top-edge highlight.

Grouped lists preserve the same issue identity and semantic colors in a denser
row presentation. Each group heading holds its status symbol, name, count,
column filter and add action, and stays pinned to the top of the list while its
rows scroll beneath it. On phones the heading is 48 pixels with a 15-pixel name,
meets the toolbar edge when pinned, and the group shows its status stroke. Rows
match the web: a lead column holds the identifier tag, star and priority, then
a 14-point gap, the title, and a trailing label chip, estimate ("1 pt", otherwise
"N pts") and avatar. The lead is at least 100 points and grows to the widest identifier
in the list, so the star slot, priority bars and titles align across rows whatever
the key or number length. Below 800 points the estimate is hidden before the title
shrinks. Cards and rows share the same estimate wording.
A group emptied by its filters shows its recovery message as a 40-point row under
a hairline, inset like row content, rather than flush against the group edge.

The roadmap opens with a 26-point title and a one-sentence workspace summary
(projects, issues and completion) instead of a metric strip. Roadmap cards show
the project identity, the project-colored completion percentage, the project key
as an identifier tag, short description, completion track,
completed/total count, and active/done metrics. Each card has an explicit Edit
action for the name, description, issue prefix, and color. Clicking the rest of
the card opens its issues. Long names and descriptions truncate with full-text
hover hints. Edit opens a local draft, with the name focused and Tab moving to
the description. Saving a new prefix updates displayed issue references while
preserving record IDs and issue numbers. Use project color for completion fill
and project identity. Retain amber active and green done indicators.

Copy opens a draft with a destination workspace picker and the source issue
prefix. The destination must differ from the source, and the prefix must be
available there. A successful copy opens the new project in its workspace and
preserves the original issue numbers, order, and content.

### Editors, Markdown and attachments

The issue header shows the project, the copyable reference for saved issues,
and the title when it has scrolled out of the document. The document contains
the wrapping title, description, pictures, and Sub-issues. Description has a
Focus control, Write/Preview buttons, and a Markdown card with live word and
character counts. The dialog opens in Preview with no field focused. Write
shows the formatting toolbar. Formatting returns focus to the description and
supports undo.

Sub-issues share a bordered card with dividers, a completed/total count, and a
progress bar. Each row has a checkbox, a wrapping title, and edit and remove
actions. Add inserts a blank row and focuses its title. Properties lists Project,
Status, Priority, Assignee, Label, Estimate, Cycle, and Starred in that order,
with Created at the bottom for saved issues. Label supports custom text and
suggestions. Estimate is an editable field. Cycle is a property menu listing
No cycle, then the workspace's cycles by start date with an Upcoming (muted),
Active (amber) or Completed (green) caption. A saved value that matches no
cycle stays selected and unchanged until another choice is made. The footer has Cancel,
Save or Create issue, and on the left the web's icon-only actions: a 32-point
danger-colored Delete issue trash button and a 32-point Copy agent prompt button.
Both name themselves in tooltips and accessibility labels; the copy result shows
as short status text beside its icon ("Prompt copied" for three seconds, or
"Retry copy"). Delete issue opens a confirmation below the document and
requires the exact issue reference.

Use the existing offline Markdown renderer. Preserve source text, inline style,
code, task-list and table behavior. Images retain aspect ratio, wrap into available
space, and open a larger preview. Copy exports the full-resolution image; the
thumbnail's display dimensions must not affect saved or copied data.

### Account welcome

Launch opens the remembered account's validated local cache when a saved session
exists. Otherwise, launch and Settings → Log out open the standalone welcome page
without the sidebar.
The page follows the web sign-in: a faint violet glow and masked 24-point dot
grid behind the content, the mark in a 44-point accent-tinted tile beside a
24-point “Tackle” wordmark, and a centered 420-point modal-colored card with a
16-point radius, accent-tinted border, and a violet light along its top edge.
Headings read “Welcome back” / “Create your account” with a one-line explanation.
Username and password fields are 48 points high with leading person/lock icons,
recessed fills, and an accent outline on focus; the password field has an inline
Show/Hide toggle. Errors appear above the full-width gradient Sign in action, which
carries an arrow and enables for nonblank fields. Create new user / Back to sign in
is a full-width accent text link that switches forms and clears the fields. Below
640 points of height, the wordmark moves inside the card and fields shrink to 44
points so every control remains visible at the minimum window size. Focus Username on entry and support Tab, Shift-Tab, and Return. Workspace
shortcuts are inactive here.

Authentication runs on a worker thread. Disable submission and form switching while
connecting; show Connecting… and inline errors without leaving the page. Only a
successful MongoDB signup or password verification plus workspace loading opens the app. Duplicate
usernames, invalid credentials, and database failures keep the form open. Passwords
are cleared on submission; only salted hashes are saved remotely. Logout clears
form state and preserves local workspace data. A successful sign-in atomically
stores only its username in the local session marker. Open the window while a
worker validates the remembered account's local cache. Show Opening saved
workspaces… until the cache is ready. The title bar remains available during this
step. No password or hash is stored in the marker.
Launch queues a background account check. While focused, check at most once a
minute, including when returning to the app. Keep the board, scroll position, and
current navigation when the cache is unchanged. Apply changed data after dialogs,
drags, menus, uploads, membership requests, and deletion checks finish. Keep
cached data and show feedback when refreshing fails.
Queue workspace edits in order on a local save worker. Publish saved state after
the local write succeeds and keep navigation and editing available while the
queue runs. Use the header spinner to distinguish local saving from MongoDB
sync. Keep failed editor drafts accessible through the Reopen draft toast.
Retry sync in a reload error toast queues a full account reload. Keep the error
visible until reload finishes, and resume pending uploads after a successful reload.
Explicit sign-in also refreshes remote data. Logout must durably clear the marker before
closing the account; a clear failure remains visible and leaves the account open.
Invalid session or cache files remain preserved and cannot open an account.
Each account loads only its linked workspaces; new accounts start empty
on Settings with the existing Create workspace action. Logout immediately clears
the visible workspace, drafts, navigation, and filters. A failed remote load keeps
the welcome screen open without exposing a previous account's data. Local caches
and saved view preferences are isolated by account.

### Workspace storage

The create-workspace dialog has a draft Storage choice below the name: Local
(default) and MongoDB. Reuse the appearance picker's compact outlined buttons,
shared keyboard focus ring, and selected violet border, with 76-point minimum
button widths and a 6-point gap. A muted description explains the selected mode.
Cancel discards the choice; Create workspace persists it with the new workspace.

Settings places Workspace storage and the right-aligned Local/MongoDB picker in a
bordered card after Appearance. MongoDB uses a compact single row, vertically
centering the heading beside the picker without reserving description space.
Local retains its description;
pending cloud deletion shows retry guidance. Local has no collaborator section.
MongoDB keeps the existing collaborator controls; moving to Local is disabled until
owner access loads. Selecting MongoDB
for a Local workspace queues its complete upload. Selecting Local for a MongoDB
workspace opens the shared destructive modal with typed workspace-name
confirmation, explicitly explaining permanent cloud deletion for everyone and
retention of only this computer's current workspace. Disable controls while the
worker runs; a failed/interrupted move shows pending guidance and can be retried.

### Workspace collaborators

Settings places an Add Collaborators section below the Session card using
the existing 14-point section heading without a subtitle, bordered card, recessed
username input, and shared violet primary action. Add 8 points of space below the
Username label and cap the input width at 320 points, shrinking with the available
space. Leave 16 points between the field and action; they stay on one row at the
minimum window size.
Leave 8 additional points below the input row before sync guidance, errors, or
success feedback. Align these messages and wrapped lines to the field's left edge.
Add Collaborators, Manage Projects, and Workspace data each have a full-width 1-point
`BORDER` divider above their heading, with 44 points of space above the divider
and 24 points below it.
Manage Projects has no subtitle. A Cycles section below it opens the cycle
editor: a 560-point dialog with one row per cycle (name, `YYYY-MM-DD` start and
end, state caption, trash action) and an Add cycle button that proposes the next
two-week cycle. Each invalid row shows its error inline; Save rejects the draft
until every row is valid. Renaming a used cycle notes how many issues follow the
new name. Deleting a used cycle asks inline first; Save then clears it from
those issues.
Return submits a nonblank username; plain N keeps
typing in this field. While adding, disable the input/action and show Adding….
Show missing-user and connection errors inline in the existing error color, and
successful/already-added feedback in green. Sharing is available after the
workspace has synced. Switching workspaces or accounts clears this form's draft
and feedback. The recipient loads the shared workspace on sign-in, reopen, focus regain, or reload.
Hide the entire Workspace access block, including its heading, owner row, and
spacing, when the loaded workspace has no collaborators. Show it after the first
collaborator is added and hide it after the last is removed. Keep loading and
failure feedback visible while access is unknown.
Below the input and feedback, constrain the Workspace access list to the measured
width of the username input and Add collaborator button row. Leave 28 points
above its heading without a divider. Trailing controls end at the button's
right edge. The list shows the immutable
owner with a right-aligned Owner caption and every collaborator. Only the owner sees
right-aligned, 25-point trash icon actions beside collaborators, using the shared
icon button with a username-specific removal tooltip; the owner has no removal
action. Keep rows 32 points high,
truncate long usernames with a full-name tooltip, and retain the list on failure.
Load access automatically on a worker thread without a Refresh action in the header.
Disable changes while a request is
pending, show a spinner on the selected row, and update the list after a successful
save.

### Feedback and destructive flows

Use the shared error notice close to the affected dialog/control and keep the draft
open so the user can correct it. Reserve room for notices in small dialogs; bound
long diagnostics in Details so Save/Cancel and destructive confirmations stay visible. Storage errors belong in an app-wide toast and must not imply that a
failed change was saved. Errors and toasts with recovery actions stay visible
until resolved or dismissed. Native success confirmations can be dismissed and
expire after eight seconds. Clipboard feedback is
local to the triggering control; the agent-prompt copy confirmation lasts 3 seconds.

Workspace/project deletion includes an impact description, typed-name confirmation,
Cancel, and the existing disabled/enabled destructive action states. Workspace
deletion is owner-only: clearly state that it permanently deletes the MongoDB
database for everyone, removes local caches and managed backup contents, creates
no backup, and cannot be undone. Explain that other devices purge cached copies
when they reconnect. Show Deleting… and disable the app and confirmation controls
while the worker runs; keep failures visible and allow retry without claiming
success. Project deletion retains its complete local backup. Empty states offer a relevant next
action and retain enough context to distinguish “no data” from “no filter matches”.

## 7. Elevation, iconography and motion

### Elevation

| Element | Existing shadow (offset, blur, black alpha) |
| --- | --- |
| Dropdown | (0, 6), 16, 70/255 |
| Shared modal | (0, 12), 36, 120/255 |
| Issue modal | (0, 24), 64, 153/255 |
| Roadmap project card | (0, 2), 6, 32/255 |
| Board issue card, resting → hovered | Y offset 4 → 14; blur 12 → 28; alpha 140 → 190/255 |

Dark and Bluelight share these shadows with zero spread. Avoid adding a
large shadow to every recessed panel. Small semantic dots and drop targets use localized glows; they should not
turn into neon panel outlines.

### Iconography and branding

UI icons are custom vectors from `design::Icon` and `design::draw`, built on a
16-point reference coordinate system with a nominal 1.3-point scaled stroke.
Common rendered sizes are 12–16 points; 20 and 28 are used where more emphasis is
needed. Preserve the open, rounded, consistent line style. Add a missing icon to
the existing vector vocabulary rather than using emoji or a second icon library.

Command-key badges draw the Command symbol as a vector to preserve its alignment
and width; use the shared shortcut-pill/action-button helpers. Status, priority,
checks, stars, and the project mark also have their own shared drawing functions.

Use the transparent `assets/Tackle-mark.svg` / `.png` for the sidebar and splash.
Use `assets/Tackle.svg` / `.png` and `assets/Tackle.icns` for full desktop artwork,
Dock, and Finder. Preserve their aspect ratios, transparency, editable SVGs,
resolution, and license files. See the [README](README.md#development) for
regeneration and lossless recompression commands.

### Motion specification

| Behavior | Existing value |
| --- | --- |
| Card hover, lift, reflow and settle | 180 ms |
| Card easing | Cubic Bézier (0.16, 1, 0.3, 1) |
| Drop-well transition | 200 ms; CSS `ease` curve (0.25, 0.1, 0.25, 1) |
| Drag pose | Scale 0.96; rotation −1 degree |
| Source-card opacity | 0.35 |
| Floating drag-preview opacity | 0.85 |
| Destination marker | 2-point accent insertion line with end dots |
| Brief launch splash | 250 ms in normal builds |

Use monotonic UI time and the existing transition helpers. Interrupted transitions
continue from the current pose, rather than jumping back to a starting pose.
Preserve full-card previews, destination highlights, cancellation on Escape/focus
loss/outside drop, and the return to the saved slot if persistence fails. A painted
animation must not commit data. Snapshot builds disable egui's general style
animation for deterministic capture; card motion has dedicated sequence capture.

## 8. Keyboard, focus and accessibility conventions

- Preserve `N` / `⌘N`, `⌘,`, `⌘F`, `⌘1`, `⌘2`, `⌘Return`, and Escape as documented
  in the [README](README.md#shortcuts). Plain `N` must not interrupt text editing.
- The complete shortcut map lives in [README.md](README.md#shortcuts) and the
  in-app reference (`⌘/`, also available in Settings). The reference uses a
  680-point modal, a persistent title/close row, Workspace / Issue editor / Controls
  tabs, grouped bordered wells, 34-point rows, and right-aligned shared shortcut
  badges. Keep the modifier legend and scroll hint visible below the scroll area.
  `⌘1`–`⌘3` switch reference tabs; Page Up/Down, Home/End and Up/Down scroll it.
  Global commands are scoped
  outside overlays. Issue editors use `⌘1`–`⌘9` for field focus; `⌘⇧↑` / `⌘⇧↓`
  save and navigate. Search supports Down to focus and Return to open its first result.
- Tab and Shift-Tab traverse actionable controls inside the active modal. Static
  captions and window drag regions are not Tab stops. Multiline form inputs use
  Tab for navigation. Project and workspace creation focus the first field.
  Closing restores the opener's focus. Property menus trap Tab/Shift-Tab and Up/Down within choices;
  selection or Escape returns focus to the trigger. Enter/Space activates focused
  controls. Keyboard issue moves use the same commit path as dragging.
- Custom painted controls use `keyboard::focus` for a 1-point violet inset outline
  and scroll newly focused controls into view. Keep the existing palette and
  geometry; do not depend on hover to communicate focus.
- Add every `egui::TextEdit` through `design::text_field`. It hides egui's
  full-row caret and paints a one-pixel-aligned, 1-point caret spanning one em
  around the baseline (0.78 em above, 0.22 em below), clamped to its row, so
  custom line heights never stretch it. It keeps egui's caret color and blink.
- Keep focus visible and predictable. Opening an input dialog focuses the intended
  field; toolbar formatting returns focus to the description. Popups and overlays
  must not make Save/Cancel or close controls unreachable.
- Give icon actions explanatory hover text and the existing pointer/grab cursor.
  For custom controls, follow nearby `response.widget_info(...)` usage to provide
  a meaningful widget label and type. Painting a label alone does not create an
  accessible interactive control.
- Preserve readable text, unclipped focus/selection states, and sufficiently large
  hit regions relative to the glyph. A small icon does not imply a tiny hit target.
- Use status symbols, labels, counts, and shapes alongside color. Keep destructive
  actions explicit and error messages actionable.

These are contribution rules and existing conventions, not a claim that the app
has completed an accessibility audit or implements every platform accessibility
feature. Test new controls with keyboard input as well as the mouse.

## 9. Recipe for a consistent UI addition

1. Identify the closest existing screen/component and read its source. Choose
   whether the addition belongs to navigation, workspace content, an editor,
   properties, or a temporary overlay.
2. Reuse its surface, spacing, typography, action hierarchy, and semantic color
   helpers. Keep a local exception local; avoid duplicating raw color literals.
3. Reuse or extend a shared primitive when there is a real second caller. Put
   feature-specific rendering in a cohesive module and return actions to the app.
4. Preserve IDs, focus, keyboard shortcuts, clipping and scrolling. Include
   empty, hover, selected, disabled, error, and long-content cases as applicable.
5. Verify draft/Save/Cancel and persistence-failure behavior. UI polish must not
   change saved issue identity, ordering, or data safety.
6. Capture relevant renderer scenes with disposable data; inspect at the normal
   viewport and minimum window size. Compare against the existing UI before
   accepting an intentional visual change.
7. Update this guide when an intentional reusable design rule changes, and update
   the shared implementation in the same change. Keep contributor guidance linked
   so future UI work finds the rule.

## 10. Visual verification references

Existing reference images live in [assets/previews](assets/previews). Useful scenes
include [board](assets/previews/board.png), [list](assets/previews/list.png),
[projects](assets/previews/projects.png), [issue](assets/previews/issue.png),
[Markdown](assets/previews/markdown.png), [settings](assets/previews/settings.png), [cycles](assets/previews/cycles.png),
and [long modal content](assets/previews/modal-long.png). Stored previews can lag
behind newer intentional changes; current source and fresh captures resolve drift.

Follow the [renderer snapshot workflow](README.md#renderer-snapshots). For example:

```sh
TACKLE_DATA_DIR=/tmp/tackle-design-review \
TACKLE_SNAPSHOT_SCENE=issue \
TACKLE_SNAPSHOT_TO=/tmp/tackle-design-issue.png \
cargo run --locked --features snapshots
```

Use absolute output paths and disposable data. Review dropdowns, narrow windows,
long project/label names, description text, images, empty data, and active filters
when relevant. Native header changes additionally require
`TACKLE_NATIVE_CONTROLS_VERIFY=1`; drag changes need the existing sequence scenes.
Run the code checks in [AGENTS.md](AGENTS.md) for implementation changes, and keep
checked-in reference previews unchanged for behavior-preserving cleanup unless
there is an intentional visual update.

## 11. Web and mobile application

The Next.js application in `web/` follows the same palette, bundled typography,
branding, semantic colors, surface treatments, and draft/Save/Cancel hierarchy.
Its CSS variables in `web/src/app/globals.css` map to `Palette` roles and use the
same “ultraviolet ink” values, IBM Plex Sans/Mono (with JetBrains Mono as a symbol
fallback), sentence-case section labels, fully rounded chips, keycap shortcuts, and
status glyphs. `IdTag` in `web/src/components/icons.tsx` draws the identifier tag,
and the web `Icon` paths mirror the native vector icons on the same 16-point grid.
Project colors in `web/src/lib/model.ts` keep the native index order. Keep mobile
adaptations within this visual language.

Use regular, medium, and semibold IBM Plex Sans for the same text roles as
native. Use regular IBM Plex Mono for identifiers, counts, shortcuts, and code.
Markdown headings and bold text use semibold. The offline reconnect page uses
the same bundled regular and semibold faces, cached by the service worker.

Align the sidebar brand with its left-aligned workspace and navigation content.
Global web errors, connectivity warnings, and update messages use the same
bottom-corner toast treatment as native feedback. The web update notice is its own toast:
a raised card with a lit top edge and a 28 × 2 violet stroke (amber while
offline), an upload icon in a tinted tile, "An update is ready" with one line
of guidance, and Later beside the primary Update now. While a draft is open,
Update now stays disabled with a "Waiting for your draft" hint; offline it
explains that reconnecting installs it; after Update now it shows a spinner
and "Updating Tackle…". Later hides the notice until a newer update arrives.
On phones the actions are equal 44-pixel buttons. On phones, use 12-pixel
insets with room for device safe areas. Offline and update toasts follow their
underlying conditions so reconnect and update actions stay available. Keep full
long diagnostics in Details, and keep
modal headers and Save/Cancel actions visible while the body scrolls.

The desktop issue toolbar keeps the view switch, label tabs, dropdowns, and
search on one row when they fit. When the dropdowns and search wrap, align
their row with the view switch. The dropdowns and search share a control height.

The page and column filter panels share one geometry in both clients: the
native layout scaled by 0.9 (`SCALE` in `src/issue_filters.rs`).
Use a 470-pixel outer width on desktop, anchor it to its trigger, and keep the
surrounding workspace visible at full brightness. Keep the identity header and
action footer in place while the paired fields scroll. On phones, the panel
fills the visual viewport like the issue editor, with the header below the top
safe area, the footer above the home indicator and only the fields scrolling;
there is no outside area, so the close button dismisses it. Use the mobile scale: an 18-pixel title with the
active-count pill beside it and a one-line 14-pixel description, 15-pixel
section headings divided by rules 24 pixels apart, 14-pixel field captions,
44-pixel chips (15-pixel text) and one full-width 44-pixel picker per row
(16-pixel text). Picker options are 44 pixels high with an accent check on the
chosen one. Clear, Cancel and Apply share a 44-pixel height and 15-pixel
semibold text; Cancel and Apply share a minimum width.

On desktop, the main header has a sidebar toggle. Collapsing the sidebar gives
its space to the active view. The browser remembers the desktop layout.
On narrow screens, navigation uses a dismissible drawer, touch controls have
larger hit regions, and board columns scroll horizontally inside the board.
The phone header shows the page or project name at 16 pixels with a 13-pixel ID
tag and 44-pixel actions; New issue is a 44-pixel primary square that keeps the
shared under-glow and top lip, and New project keeps its label. The board toolbar
uses 16-pixel gutters and 12 pixels between rows: a 44-pixel Board/List switch
with 15-pixel labels, a 13-pixel issue count and bordered 44-pixel filter
buttons; labels scroll edge to edge as 36-pixel pills inside 44-pixel hit areas;
search and the priority and assignee selects are 44 pixels high with 16-pixel
text, and the selects use the shared chevron instead of native arrows.
Issue editors become full-screen, and project and workspace forms open as
bottom sheets sized to their content. Each has a scrollable body between the
title and persistent actions. Keep the close and footer controls at least 44
CSS pixels high and use 16-pixel form text on phones by default. Use safe-area
padding and the visual viewport when the on-screen keyboard reduces the
available space.
Issue dialogs open in Description Preview with focus on the dialog itself.
The dialog container has no focus outline. Tab moves to the first action
and shows its focus indicator. The title grows and shrinks with its wrapped
text and uses a straight accent underline on focus.
On touch, project and workspace dialogs focus their heading. On desktop,
those forms focus their first field. Mobile page containers and dialog footers
use a 6-pixel minimum bottom inset. Count space that browser chrome or the
keyboard already excludes from the viewport toward the device safe area.
The mobile board reserves the same bottom inset, so its columns end above the
home indicator. Above it, a lane rail lists every lane as status symbol, name
and count; the current lane's tab is raised like the selected view switch and
carries its lane's 28 × 2 status stroke. Tapping a tab scrolls to that lane,
and swiping lanes moves the selection. Lanes snap to the 16-pixel gutter with
the next lane peeking in, and each lane heading keeps symbol, name, count,
column filter and add on one row. Cards use 16-pixel titles, 14-pixel
descriptions and 13-pixel label chips, and estimates read "1 pt" or "N pts".
On touch, holding a board card or list row for 450 ms (without moving more than
10 pixels) lifts it like a drag preview and opens a charcoal dropdown anchored
to it: "Move to" with the four status symbols and a check on the current status,
then Star/Unstar and Open issue. Moves use the same commit as dragging and land
at the end of the chosen lane. Scrolling the board, tapping outside or Escape
closes the menu; cards suppress the iOS callout and text selection.
The stacked issue editor places Properties below Sub-issues. On phones, the
description uses 16-pixel body text in both Write and Preview. Property fields
and sub-issue titles also use 16-pixel text to prevent focus zoom. Issue toolbar
controls, label chips, the drawer workspace picker, and sub-issue checkboxes
keep 44-pixel hit areas, and the Markdown toolbar narrows its buttons to keep
every action in view. In the scrolled editor header, the issue title shrinks
before the project name. Settings section shortcuts stay on one row and scroll
horizontally when they do not fit. Focusable dialog and section headings use
the accent focus outline. Opening inline
issue deletion brings the issue reference confirmation into view. Status selection
provides a touch/keyboard alternative to dragging. Preserve
content size and hide secondary metadata before shrinking issue titles.

On desktop the web issue dialog is up to 1060 pixels wide. Its header shows the
project, copyable issue reference, and issue title when the title field scrolls
out of view. The editor and properties sidebar scroll independently. Focus
expands the dialog while keeping the sidebar visible. The Markdown field grows
with its content and the formatting toolbar stays within reach. In Preview,
read-only checklist boxes serve as list markers beside the first line. Wrapped
lines align with the item text. Properties use
compact badges. Sub-issues wrap within one card with dividers and a progress
badge. The Edit button selects a sub-issue title, and Enter finishes the edit
in the draft. Keep the Save and Cancel footer visible as the body scrolls.
On phones, align the sub-issue checkbox and actions with the first line of the title.
The phone issue dialog is one scroll between the fixed header and footer, built
from heading-plus-card sections 24 pixels apart: a 22-pixel title with its
13-pixel Created date beneath, then Description, Sub-issues and Properties, each
with a 15-pixel heading. Properties form one grouped card of 48-pixel rows with
14-pixel labels on the left and 16-pixel values on the right. The header ID chip
is 32 pixels high, and the footer pairs 44-pixel bordered icon buttons with
equal-width Cancel and Save.

The web issue list keeps the reference, priority, and label alongside the
assignee and wraps the title across its own row on phones. Project cards show
completion and active issue counts with the project color on the progress bar.
Settings uses section shortcuts, visual theme choices, and feedback next to the
action that triggered it. Keep sign-in reachable in short viewports and let
touch users choose when to open the keyboard.

Web content saves update the workspace immediately and show sync status in the
header while queued writes run in order. Keep editing and page navigation usable
while writes are pending. Use a persistent toast when background sync pauses.

The web sign-in and account creation forms share a centered 420-pixel card and
use the bundled mark above it. The sign-in page uses a faint violet glow and
dot pattern behind the card, a highlighted top edge, and a violet gradient on
the primary action. Keep visible labels above the 48-pixel recessed fields and
place the password visibility control inside the field.

Background reads keep navigation and editing available. Saving an issue or project
returns to the underlying view with the pending edit visible. On failure the view
rolls back and the editor reopens with its draft and error. Connectivity failures
and revision conflicts stay visible. Offer Home Screen installation instructions
before sign-in on iPhone and iPad, and show installation guidance or status in Settings. A pending PWA
update waits until the user finishes editing and explicitly activates it. An
offline launch shows a reconnect page that retries when the connection returns.
Do not put private workspace data in service-worker caches.

See [web/README.md](web/README.md) for platform differences, browser verification,
and the physical iPhone/installed-PWA checks required before release.
