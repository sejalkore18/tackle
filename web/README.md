# Tackle web application

Next.js App Router, TypeScript, and Tailwind CSS application for **TAC-11**.
Route Handlers run in the same Vercel deployment; there is no separate API server.

## Design

- Host the application on Vercel.
- Match the native application's UI as closely as practical. Use
  [DESIGN.md](../DESIGN.md), current Rust UI components, and renderer captures as
  references for branding, themes, typography, colors, spacing, icons, components,
  and interaction behavior.
- Adapt navigation, board/list views, and editors for mobile screens while
  retaining the same visual identity and core workflows.
- Support use as an installed PWA on iPhone 15, including standalone launch,
  safe-area handling, touch controls, and layouts that remain usable with the
  on-screen keyboard open.
- Define offline behavior and reliable persistence without silently losing drafts
  or saved changes. Keep authentication and workspace access secure.
- Preserve the native application and existing saved-data compatibility.

## Develop

Use Node.js 22.9 or newer. From this directory:

```sh
npm ci
cp .env.example .env.local
# Set TACKLE_MONGODB_URI and TACKLE_APP_ORIGIN in .env.local.
npm run dev
```

Open <http://127.0.0.1:3000>. Sign in with your existing Tackle username/password,
or create an account. Only MongoDB-backed workspaces linked to that account appear.
Native device-only workspaces remain on the Mac; promote them to MongoDB in the
native application to access them on the web.

Keep connection strings out of source control and `NEXT_PUBLIC_` variables. The
application never reads native application data, backup folders, or local MongoDB
configuration files. Development uses exactly the URI you explicitly set.

## Persistence and compatibility

- Use the existing MongoDB Atlas deployment or a replica set. Transactions are
  required; a standalone `mongod` is insufficient.
- Native Argon2id password hashes in `tackle_users.user_auth` and memberships in
  `user_workspaces` are shared. Web sessions and login throttling use separate
  `web_sessions` and `web_login_limits` collections with TTL indexes. Sessions are
  random and revocable; only token hashes are stored in MongoDB.
- The database login needs reads/writes and index creation in those account
  collections, lifecycle receipt access, and reads/writes in linked workspace
  databases. Creating workspaces needs collection creation. Credentials stay on
  the server.
- Native metadata, IDs, issue numbers, saved order, unknown dates, Markdown, and
  existing pictures are preserved. Formats 1–5 load; editing richer issue details
  deliberately upgrades the format to 5, which native supports.
- Opening a workspace reads picture metadata. Picture bytes are loaded and
  validated when the issue editor requests them. Background refresh reuses the
  open workspace when its version and membership metadata are unchanged. The
  Reload data button runs full validation. The server streams projects, issues,
  and picture headers in one snapshot query. New workspaces have a covering
  picture index. Legacy picture documents remain readable.
- Transactions validate records, membership, and revision before saving. Invalid
  or unsupported data blocks writes. Native permanent-deletion receipts fence
  writes so stale clients cannot recreate deleted workspaces.
- Stable issue-draft request IDs prevent duplicate creations after a lost save
  response. Content-free `web_mutations` receipts retain those IDs in the workspace
  database. Conflicts preserve the draft, fetch the latest workspace, and require
  explicit review in the editor before retrying with the new revision.

## Mobile, drafts, and offline behavior

Mobile navigation uses a drawer, the board scrolls within its own region, lists
hide secondary metadata, and the full-screen editor keeps actions visible while
its body scrolls. Safe-area padding, dynamic viewport units, and mobile-sized input
text account for device chrome. Status selection is the touch/keyboard alternative
to dragging.

The service worker caches **public assets only**. API results, authenticated
pictures, and workspace records never enter Cache Storage. An offline reload
shows a reconnect page that retries when the connection returns or when the app
returns to the foreground with a connection. An already-open workspace remains
editable and queues changes for replay when the connection returns.

Issue drafts are saved to browser local storage by account/workspace/issue, with
one new-issue draft per workspace. Reopen that editor after reconnecting/signing
in to recover it. Save or Cancel removes the recovery copy. Logout clears visible
state while retaining account-scoped drafts. The tab keeps one confirmed workspace
in session storage. A reload checks the account and current workspace memberships
before showing it. Visible tabs revalidate on focus, reconnect, and once a minute.
Workspace content edits appear immediately after the browser saves them to the
tab's sync queue. The queue survives reloading the same tab and sends one change
at a time against the last confirmed revision. Keep the tab open until it says
**All changes saved**. A paused queue offers retry and recovery actions. If a
single issue save conflicts with another device, Tackle can reopen its saved draft
for review. Malformed copies are preserved. Private browsing, site-data clearing,
or browser eviction can remove browser storage.
Each production build has its own service worker version. The app checks for
updates on reconnect and when it returns to the foreground. Apply an update
with **Update now** after closing open editors and syncing pending changes.

Desktop shortcuts: N/Command-N for new issue, Command-F for search, Command-comma
for Settings, Command-1/2 for Board/List, Command-Return to save, and Escape to
cancel a dialog. Control also works for modifier shortcuts.

## Deploy to Vercel

1. Import this repository into Vercel. Set **Root Directory** to `web`, framework
   to Next.js, and Node.js to 24. `vercel.json` uses `npm ci` and `npm run build`.
   Webpack is selected explicitly to support restricted local build environments.
2. Set server-only `TACKLE_MONGODB_URI` to the managed replica-set/Atlas URI and
   `TACKLE_APP_ORIGIN` to the exact HTTPS origin without a trailing slash, such as
   `https://your-tackle.vercel.app`. Set the right origin for each deployment
   environment and configure database network access for the deployment.
3. Deploy and verify sign-in, workspace load, issue save/reload, and access
   isolation. No dedicated backend host or local filesystem persistence is needed.
   Prefer an isolated database for preview deployments.
4. On iPhone, open the HTTPS URL in Safari and tap **Share → Add to Home Screen**.
   Turn on **Open as Web App** if shown, tap **Add**, and launch Tackle from its
   Home Screen icon. Installation steps are available before sign-in and in
   **Settings → Home Screen**. Sign in if prompted. Drafts are stored in the
   browser or installed app where you edit them.

## Verify

```sh
npm run typecheck
npm test
npm run build
npx playwright install chromium webkit
npm run test:e2e
```

Tests **always start a disposable MongoDB replica set and override inherited URI
configuration**. They never use the user's application database. MongoDB test
binaries download to `/tmp/tackle-mongodb-binaries`. Browser tests use an isolated
fixture account, Chromium desktop, and an iPhone 15 WebKit profile. Captures and
failure traces are written to ignored `test-results/`.

Run native checks from [AGENTS.md](../AGENTS.md) too. Browser emulation does not
replace physical iPhone checks for Home Screen installation, keyboard occlusion,
standalone safe areas, storage eviction, or a deployed PWA update. Verify those
on the deployed HTTPS app before closing TAC-11.

`npm run icons` regenerates web PWA icons from the editable native mark and runs
the repository's lossless optimizer. Native artwork remains untouched. Font
licenses are retained in `public/fonts/`.

## Current platform differences

The web app provides account/workspace creation and switching, project creation
and editing, board/list/Today views, search and filters, issue creation,
editing, deletion, status/order changes, subtasks, Markdown preview, themes, and
collaborator invitations. Existing native pictures can be viewed/downloaded at
full resolution and survive edits. **Settings → Download backup** saves the
confirmed server copy of the current workspace as a native `workspace.json` file
with full-resolution pictures; changes still queued in the tab are not included,
and Settings says so while any are pending. Editing a project offers **Delete
project**: after the exact project name is typed, Tackle waits for queued
changes to sync, downloads that complete backup, and only then deletes the
project, its issues, and their pictures in one server transaction. A failed
backup or delete leaves the project unchanged. The workspace owner can
also **Delete workspace** in Settings with the same typed-name confirmation and
native rules: the server writes a content-free deletion receipt, revokes every
membership, and drops the MongoDB database. No backup is created. Every open tab
clears that workspace's drafts, queued changes, and cached state; an interrupted
deletion finishes the next time the owner opens the app. The owner can **Remove** a
collaborator in Settings → Workspace access: their membership is revoked, so
their next request or refresh loses access; issues assigned to them are kept.
**Filters** follows the native panel, with workflow, dates, people & organization,
and details. Created and completed windows use the local timezone, Monday-based
weeks, inclusive custom ranges, and Unknown date for legacy issues. Each board
column and list group has its own filter for the current view. Filters are
view-only and last for the tab session. Done starts at All time.
Editing a project offers **Copy project**: choose another workspace you belong
to and a project key that is free there. After queued changes sync, the server
copies the project and its issues, in order and with their numbers, details,
dates, and full-resolution pictures, in one transaction across both workspaces.
The source project is unchanged, and a rejected key creates nothing.

In the issue editor, **Attach picture** or pasting an image adds a picture to the
draft; previews can be removed before saving, and Cancel discards them. PNG data
is kept byte for byte (other formats are converted to PNG), with native limits:
8 pictures, 8 MB PNG and 8192 pixels per side / 20 megapixels each. New pictures
upload in 3 MB chunks (below Vercel's request limit), then attach in the issue's
save transaction, where the server validates them again. Picture changes need a
connection and synced changes: they never enter the offline queue, and the
draft recovery copy keeps text only, which the editor says.

Native controls and device-local storage and automatic backups are not exposed
by this initial web implementation. Use native Tackle for
those flows. The browser does not expose a partial deletion flow that bypasses
native workspace/project deletion safety rules.
