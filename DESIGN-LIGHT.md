# Tackle Light theme colors

The colors below apply when Light is selected in the native macOS app or the web app. Values are sRGB. RGB channels run from 0 to 255, and alpha is named where used. [Native palette](src/theme.rs) · [Web palette](web/src/app/globals.css)

## Surfaces and outlines

- **Canvas** `bg` / `--bg` · `#11131A` · RGB `17, 19, 26`. Main page background and the default native text-input background.
- **Sidebar** `sidebar` / `--sidebar` · `#0F1117` · RGB `15, 17, 23`. Sidebar surface and native egui window fill.
- **Card** `card` / `--card` · `#1B1F2B` · RGB `27, 31, 43`. Issue cards, standard buttons, and native dropdowns.
- **Well** `well` / `--well` · `#151822` · RGB `21, 24, 34`. Board columns, project cards, and recessed areas in the issue editor. Web list groups use it as well.
- **Modal** `modal` / `--modal` · `#181B25` · RGB `24, 27, 37`. Dialog frames in both apps and the web sign-in card.
- **Web header** `--header` · `#141720` · RGB `20, 23, 32`. App header, issue-group headers, standard dialog headers, and dialog action areas. The native app header uses a blend listed below.
- **Recessed control** `recessed` / `--recessed` · `#101219` · RGB `16, 18, 25`. Board/List switch housing, issue search, and web input fields.
- **Project progress track** `track` / `--track` · `#0F1118` · RGB `15, 17, 24`. Unfilled part of a project progress bar. The filled part uses the project's color.
- **Border** `border` / `--border` · `#2E3443` · RGB `46, 52, 67`. Card and field outlines, separators, and inactive native priority bars.
- **Browser and installed PWA chrome** `#0A0C12` · RGB `10, 12, 18`. The browser theme color and manifest background use this fixed value. [Web metadata](web/src/app/layout.tsx) · [PWA manifest](web/src/app/manifest.ts)

## Text, actions, and interaction states

- **Primary text** `text` / `--text` · `#F1F5F9` · RGB `241, 245, 249`. Titles, body copy, selected navigation text, and account initials.
- **Secondary text** `muted` / `--muted` · `#BAC6D8` · RGB `186, 198, 216`. Issue IDs, metadata, inactive navigation icons, and Backlog status.
- **Quiet text** `subtle` / `--subtle` · `#9EADC4` · RGB `158, 173, 196`. Hints, secondary counts, and web input placeholders.
- **Accent** `accent` / `--accent` · `#98A1FF` · RGB `152, 161, 255`. Focus rings, selected navigation indicators, links, In review status, Feature labels, and filled checkboxes.
- **Native checkmark** `on_accent` · `#11131A` · RGB `17, 19, 26`. Checkmarks on accent-filled subtasks and Markdown task boxes. Web checkboxes use the browser's checkmark with `--accent` as their accent color.
- **Primary foreground** `#FFFFFF` · RGB `255, 255, 255`. Text on filled primary actions, native project and workspace delete buttons, the web issue delete button, and the issue editor's assignee mark.
- **Primary fill** `primary` / `--primary` · `#635FD8` · RGB `99, 95, 216`. Default fill on primary actions.
- **Primary hover** `primary_hover` / `--primary-hover` · `#6C67E0` · RGB `108, 103, 224`. Hover fill and native primary-action keyboard focus fill.
- **Primary pressed** `primary_pressed` / `--primary-pressed` · `#5753C7` · RGB `87, 83, 199`. Pressed fill and issue editor assignee mark background.
- **Control hover** `hover` / `--hover` · `#232837` · RGB `35, 40, 55`. Hovered buttons and controls. Also fills the native issue editor's disabled Save button.
- **Card hover** `card_hover` / `--card-hover` · `#202534` · RGB `32, 37, 52`. Hovered board issue cards.
- **Active control** `active` / `--active` · `#2B2F43` · RGB `43, 47, 67`. Pressed standard controls and selected web controls that use the active fill.
- **Native hover outline** `hover_border` · `#56507A` · RGB `86, 80, 122`. Default hovered egui widget border. Web buttons derive their hover outline from `--border` and `--accent`.
- **Native text selection** `selection` · `#3B3658` · RGB `59, 54, 88`. Selected text background with an `accent` selection stroke. Web text selection uses the browser default.

## Status, priority, labels, and project colors

- **Backlog** uses `#BAC6D8`. **In progress** uses `#FBBF24`. **In review** uses `#98A1FF`. **Done** uses `#2DD49B`.
- **Urgent priority** `urgent` · `#ED787D` · RGB `237, 120, 125`. **High priority** `high` · `#F59E0B` · RGB `245, 158, 11`. Medium, Low, and None use `#BAC6D8` for priority foreground. Inactive bars use solid `border` on native and the priority foreground at 15% alpha on web.
- **Labels** use `#FB7185` for Design and Bug, `#98A1FF` for Feature, `#22D3EE` for Improvement, `#FBBF24` for Docs, and `#BAC6D8` for other names.
- **Project color 0** is `#98A1FF` (RGB `152, 161, 255`) on native and `#818CF8` (RGB `129, 140, 248`) on web. Indexes 1–5 use the same values in both apps.
- **Project color 1** · `#2DD49B` · RGB `45, 212, 155`. Also used for Done, success notices, and the web connection indicator.
- **Project color 2** · `#FBBF24` · RGB `251, 191, 36`. Also used for In progress, Docs, starred issues, and web warning notices.
- **Project color 3** · `#22D3EE` · RGB `34, 211, 238`. Also used for Improvement.
- **Project color 4** · `#FB7185` · RGB `251, 113, 133`. Also used for Design and Bug.
- **Project color 5** · `#C4C5CF` · RGB `196, 197, 207`. Neutral project identity.

[Native status, priority, and label mappings](src/main.rs) · [Web project and label mappings](web/src/lib/model.ts) · [Web status and priority colors](web/src/app/globals.css)

## Feedback and destructive actions

- **Danger** `danger` / `--danger` · `#E17382` · RGB `225, 115, 130`. Destructive labels, error notice icons, and the tint for notice borders.
- **Error notice tint** `error_bg` · `#44252A` · RGB `68, 37, 42`. Both apps blend it into `card` at 16% for error notice fills.
- **Native widget errors** `inline_error` · `#FF8080` · RGB `255, 128, 128`. The error foreground configured for egui. In-app notices use the danger color for their icon and the primary and secondary text colors for their copy.
- **Delete confirmation button** `#A63E4E` · RGB `166, 62, 78`. Used for native project and workspace deletion and web issue deletion, with white text.
- **Native issue delete button** `#AA414D` · RGB `170, 65, 77`. Filled confirmation action inside the issue editor.
- **Notice borders and icon fills.** Blend the notice hue into `border` at 22% and into `card` at 10%, respectively. Use danger for errors, high priority amber on native and project amber on web for warnings, green for success, and accent for web information notices. Non-error notice fills blend their hue into `card` at 3.5%.
- **Delete confirmation panels.** Blend danger into `card` at 3.5% and into `border` at 15% for native project and workspace deletion or 22% for native issue and web deletion. Native Settings delete controls blend danger into `card` at 6% and into `border` at 25%. The native confirmation icon tile blends danger into `card` at 12%.

[Native notices](src/feedback.rs) · [Native deletion colors](src/settings.rs) · [Native issue editor](src/issue_editor.rs) · [Web notice and deletion styles](web/src/app/globals.css)

## Blended colors

Each percentage gives the contribution of the named color over the base color. Native `mix` interpolates RGB channels and truncates to whole numbers. Web uses CSS `color-mix(in srgb, …)`. [Native color helpers](src/design.rs) · [Web color rules](web/src/app/globals.css)

- **Native header and list groups.** The header blends `sidebar` into `bg` at 50%. List groups use 40%. Both resolve to `#101218` on Light. The selected sidebar row in both apps blends `text` into `sidebar` at 7%.
- **Workspace picker and monograms.** Native picker fill blends `card` into `sidebar` at 50% at rest and uses solid `card` when highlighted. Its border blends `border` into `sidebar` at 60% at rest and `accent` into `border` at 35% when highlighted. Native monogram fill and border blend the workspace color into `sidebar` at 20% and 35%. The web workspace avatar blends `accent` into `card` at 14% and uses an accent border at 30% alpha.
- **Native dropdowns and view switch.** Selected dropdown rows blend `accent` into `card` at 18%. Hovered or active dropdown rows blend `text` into `card` at 8%. The selected Board/List tab blends `text` into `card` at 1.5% and into `border` at 6%.
- **Filters and shortcuts.** Selected label tabs blend `text` into `bg` at 9% in both apps. Native hover and shortcut pill fills use 4%. Native filter badge fills use 3.5% at rest and 6.5% on hover. Native status and priority filter choices use 13% of the option hue over `card` for the selected fill and 65% over `border` for the selected or focused border. Native filter dropdown borders use 35% accent when active and 50% on hover. Web keyboard hints use 4% `text` over `bg`, and count and platform pills use 3%. Native shortcut help groups blend `card` into `bg` at 55%.
- **Issue cards.** Native fill transitions from `card` to `card_hover`, while the border blends in `text` from 3.5% to 10% and uses `accent` during drag. Web cards use `card` and `card_hover`, with 4% `text` in the resting border and 20% `accent` in the hovered border. The subtask summary in both apps blends `text` into `card` at 3%. Progress uses `accent` over a track of `card` with 8% `text` on native or solid `border` on web.
- **Issue labels.** Native chip fill blends the label hue into `card` at 10%. Chip text blends `text` into the hue at 20%. The border blends that text color into the chip fill at 24%. Web chip text uses the label hue directly, with 9% of the hue over `card` for the fill and the hue at 25% alpha for the border.
- **Project and assignee marks.** Native project mark fill and border blend the project hue into `bg` at 10% and 35%. Native named assignee fill and border blend the category hue into `card` at 22% and 40%. Initials blend `text` into the hue at 25%. The empty assignee border blends `muted` into `border` at 30%. The native account avatar has a `#475569` to `#334155` gradient, while the web account avatar uses `#354052`. Other web avatars use 18% `accent` over `card` and 25% over `border`.
- **Issue editor.** Tinted property fields blend the property hue into `card` at 11% and into `border` at 27%. Their text blends `text` into the property hue at 23%. The subtask count badge uses 10% `accent` over `card` and 22% over `border`. The editor dialog in both apps uses 10% `text` over `border`. The web editor header adds an inset highlight using `text` at 8% alpha.
- **Markdown and editor surfaces.** The native Markdown preview blends `text` into `bg` at 2.5% for code blocks and 3.5% for inline code. The formatting toolbar uses 3% `text` over `card` in both apps. The native project editor blends `bg` into `card` at 65% for description wells and `card` into `bg` at 45% for the preview panel. In that preview, the card border uses 28% of the project hue over `border`, the project key pill uses 12% over `card`, and sample issue ID pills use 2.5% `text` over `bg`. The native create workspace dialog uses 70% `card` over `bg` for its inset panel and 12% `accent` over `card` for its icon tile, with a border that blends in 25% `accent`.
- **Web controls and welcome screen.** Standard hovered buttons use 35% `accent` over `border`. The welcome brand tile uses 13% `accent` over `card` in its gradient and 26% over `border`. The welcome card border uses 15% `accent` over `border`. Its primary action blends 97% `primary` with 3% `sidebar` by default and 85% `primary_hover` with 15% `sidebar` on hover, with `primary_pressed` as the other gradient stop and the pressed fill.

## Scrims, shadows, and translucent accents

- **Native scrims.** The modal backdrop uses `#030408B4`, with alpha `180/255`. The attachment preview uses black at `190/255` alpha. Its thumbnail Copy and Remove controls use black at `185/255` at rest and `230/255` on hover, with `#D2D2D2` icons at rest and `#F1F5F9` on hover.
- **Native shadows.** Black at `32/255` for project cards, `70/255` for dropdowns, `120/255` for standard modals, `153/255` for the issue modal, and `140/255` to `190/255` from resting to hovered board issue cards.
- **Native save shortcut.** Black fill and white outline, each at `51/255` alpha, with a white glyph.
- **Native board accents.** The column bar blends the status hue into `bg` at 60% and the radial status glow peaks at `16/255` alpha. During drag, the drop well scales the primary fill and accent border up to `14/255` and `89/255` alpha. Native color dots, label chips, and filter dots apply gamma multipliers of `0.025`, `0.04`, and `0.045` to their glow colors.
- **Web scrims.** Dialog backdrop uses `rgba(3, 4, 8, 0.71)`. The mobile sidebar overlay uses `#030408B4`, with alpha `180/255`.
- **Web black shadows.** Project cards use `#00000022`, the selected view switch uses `#00000033`, welcome inputs use `#00000044`, resting issue cards and standard dialogs use `#00000088`, and hovered issue cards and the issue dialog use `#00000099`. The welcome card also uses `#00000088`.
- **Web translucent colors.** The board column line uses the status hue at 60% alpha. The focused subtask row uses `text` at 4% alpha. The connection indicator glow uses `#2DD49B30` and filter label dots glow in their current hue at 30% alpha. The issue dialog adds `accent` at 7% alpha. The welcome screen uses `accent` at 15% for the background glow, 21% for its dot pattern, 18% for the brand tile glow, 8% for the card glow, and 55% for the card's top highlight.
- **Web primary button details.** The issue editor action adds a `#00000022` to transparent gradient and a `primary` shadow at 24% alpha. Its shortcut key uses `#00000033` fill and `#FFFFFF33` border. The welcome button uses a `#FFFFFF24` inset highlight and a `primary` shadow at 30% alpha.

[Native dialog and board colors](src/main.rs) · [Native drop colors](src/board.rs) · [Native attachment colors](src/description_images.rs) · [Web alpha and shadow values](web/src/app/globals.css)
