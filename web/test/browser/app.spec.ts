import { test, expect, type Page } from "@playwright/test";
async function signIn(page: Page) {
  await page.goto("/");
  await page
    .getByLabel("Username", { exact: true })
    .fill(
      test.info().project.name === "iphone" ? "test-user-mobile" : "test-user",
    );
  await page.getByLabel("Password", { exact: true }).fill("test-password-only");
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  await expect(
    page.getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();
}
async function navigate(page: Page, name: string) {
  const toggle = page.getByRole("button", { name: "Open navigation" });
  if (await toggle.isVisible()) await toggle.click();
  await page.getByRole("button", { name, exact: true }).click();
}
async function openFixtureWorkspace(page: Page, baseURL: string) {
  const response = await page.request.post("/api/auth", {
    headers: { origin: new URL(baseURL).origin },
    data: {
      username:
        test.info().project.name === "iphone"
          ? "test-user-mobile"
          : "test-user",
      password: "test-password-only",
      create: false,
    },
  });
  expect(response.ok()).toBeTruthy();
  await page.goto("/");
  await expect(
    page.getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();
}
test("native-style views and themes fit desktop and mobile widths", async ({
  page,
}, info) => {
  await signIn(page);
  await expect(page.locator("html")).toHaveJSProperty(
    "scrollWidth",
    await page.locator("html").evaluate((el) => el.clientWidth),
  );
  await page.screenshot({
    path: `test-results/${info.project.name}-board.png`,
  });
  await page.getByRole("button", { name: "List", exact: true }).click();
  await page.screenshot({ path: `test-results/${info.project.name}-list.png` });
  await navigate(page, "Projects");
  await expect(
    page.getByRole("heading", { name: "Projects", exact: true, level: 1 }),
  ).toBeVisible();
  await page.screenshot({
    path: `test-results/${info.project.name}-projects.png`,
  });
  await navigate(page, "Settings");
  await page.screenshot({
    path: `test-results/${info.project.name}-settings-dark.png`,
  });
  await page.getByRole("button", { name: "Light", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await page.screenshot({
    path: `test-results/${info.project.name}-settings-light.png`,
  });
  await navigate(page, "Projects");
  await page.screenshot({
    path: `test-results/${info.project.name}-projects-light.png`,
  });
  await page.getByRole("button", { name: /^Platform PLT/ }).click();
  await page.getByRole("button", { name: "Board", exact: true }).click();
  await page.screenshot({
    path: `test-results/${info.project.name}-board-light.png`,
  });
  await page.getByRole("button", { name: "List", exact: true }).click();
  await page.screenshot({
    path: `test-results/${info.project.name}-list-light.png`,
  });
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  await expect(
    page.getByRole("dialog").getByRole("heading", { level: 2 }),
  ).toBeFocused();
  await page.screenshot({
    path: `test-results/${info.project.name}-issue-light.png`,
  });
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.keyboard.press("Control+1");
  await expect(
    page.getByRole("button", { name: "Board", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("Control+2");
  await expect(
    page.getByRole("button", { name: "List", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("Control+f");
  await expect(
    page.getByRole("textbox", { name: "Search issues", exact: true }),
  ).toBeFocused();
  await page
    .getByRole("textbox", { name: "Search issues", exact: true })
    .press("n");
  await expect(page.getByRole("dialog")).not.toBeVisible();
  await page
    .getByRole("textbox", { name: "Search issues", exact: true })
    .fill("");
  await page.keyboard.press("Control+n");
  await expect(
    page.getByRole("dialog").getByRole("heading", { name: "New issue" }),
  ).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).not.toBeVisible();
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
});
test("aligned navigation and bounded feedback keep modal actions reachable", async ({
  page,
  context,
}, info) => {
  await signIn(page);
  if (info.project.name === "desktop") {
    const brand = await page.locator(".brand img").boundingBox();
    const workspace = await page.locator(".workspace-picker").boundingBox();
    expect(brand && workspace).toBeTruthy();
    expect(Math.abs(brand!.x - workspace!.x)).toBeLessThanOrEqual(12);
  }
  await context.setOffline(true);
  await expect(page.locator(".notice-warning")).toContainText(
    "Reconnect to save",
  );
  await page.screenshot({
    path: `test-results/${info.project.name}-warning.png`,
  });
  await page
    .getByRole("button", { name: "New issue in Backlog", exact: true })
    .click();
  await page
    .getByLabel("Issue title", { exact: true })
    .fill("Draft with a failed save");
  await page.getByRole("button", { name: "Create issue", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.locator(".notice-error")).toContainText(
    "draft has been kept",
  );
  await expect(dialog.locator(".notice-error")).toBeInViewport();
  await expect(
    dialog.getByRole("button", { name: "Create issue" }),
  ).toBeInViewport();
  await page.screenshot({
    path: `test-results/${info.project.name}-error-modal.png`,
  });
  await page.setViewportSize({ width: 390, height: 393 });
  await expect(dialog.locator(".notice-error")).toBeInViewport();
  await expect(
    dialog.getByRole("button", { name: "Create issue" }),
  ).toBeInViewport();
  await page.screenshot({
    path: `test-results/${info.project.name}-short-error-modal.png`,
  });
  await context.setOffline(false);
});
test("issue drafts cancel locally, persist across reload, and save the original issue", async ({
  page,
}, info) => {
  await signIn(page);
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  await page.getByLabel("Issue title", { exact: true }).fill("Cancelled title");
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(
    page.getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  await page
    .getByLabel("Description", { exact: true })
    .fill("# Mobile draft\n\n**Kept safely**");
  await page.screenshot({
    path: `test-results/${info.project.name}-issue.png`,
  });
  await page.reload();
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  await expect(page.getByLabel("Description", { exact: true })).toHaveValue(
    "# Mobile draft\n\n**Kept safely**",
  );
  await page.getByLabel("Status", { exact: true }).selectOption("InReview");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByRole("dialog")).not.toBeVisible();
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  await expect(page.getByLabel("Status", { exact: true })).toHaveValue(
    "InReview",
  );
  await expect(page.getByRole("dialog")).toHaveAccessibleName("PLT-1");
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
});
test("offline and failed saves keep drafts; retries create one issue", async ({
  page,
  context,
}) => {
  await signIn(page);
  await page
    .getByRole("button", { name: "New issue in Backlog", exact: true })
    .click();
  const title = `Mobile capture ${Date.now()}`;
  await page.getByLabel("Issue title", { exact: true }).fill(title);
  await context.setOffline(true);
  await page.getByRole("button", { name: "Create issue", exact: true }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await expect(page.getByRole("dialog").getByRole("alert")).toContainText(
    "offline",
  );
  await context.setOffline(false);
  await page.getByRole("button", { name: "Create issue", exact: true }).click();
  await expect(page.getByRole("dialog")).not.toBeVisible();
  await page.reload();
  await expect(
    page
      .getByRole("button")
      .filter({ has: page.locator(".card-title", { hasText: title }) }),
  ).toHaveCount(1);
});
test("workspace screens keep navigation and content readable", async ({
  page,
  baseURL,
}, info) => {
  const phone = info.project.name === "iphone";
  await page.setViewportSize(
    phone ? { width: 320, height: 700 } : { width: 1440, height: 900 },
  );
  await page.goto("/");
  const password = page.getByLabel("Password", { exact: true });
  if (phone)
    await expect(page.locator(".welcome")).toHaveCSS("padding-bottom", "6px");
  await page.getByRole("button", { name: "Show password" }).click();
  await expect(password).toHaveAttribute("type", "text");
  await page.getByRole("button", { name: "Hide password" }).click();
  await expect(password).toHaveAttribute("type", "password");
  await page.screenshot({
    path: `test-results/${info.project.name}-refreshed-sign-in.png`,
  });

  await openFixtureWorkspace(page, baseURL!);
  if (phone) {
    const board = page.locator(".board");
    await expect(board).toHaveCSS("padding-bottom", "6px");
    await board.evaluate((element) => {
      element.style.setProperty("--mobile-safe-area-bottom", "34px");
    });
    await expect(board).toHaveCSS("padding-bottom", "34px");
    await board.evaluate((element) => {
      element.style.removeProperty("--mobile-safe-area-bottom");
    });
    await page.screenshot({ path: "test-results/mobile-compact-board.png" });
    await page.getByRole("button", { name: "Open navigation" }).click();
    await expect(page.locator(".sidebar-footer")).toHaveCSS(
      "padding-bottom",
      "6px",
    );
    await page.getByRole("button", { name: "Close navigation" }).last().click();
  }
  await page.getByRole("button", { name: "List", exact: true }).click();
  if (phone)
    await expect(page.locator(".issue-groups")).toHaveCSS(
      "padding-bottom",
      "6px",
    );
  const row = page.getByRole("button", { name: /Explore keyboard-first/ });
  await expect(row.locator(".label-chip")).toBeVisible();
  await expect(row.locator(".card-title")).toHaveCSS(
    "white-space",
    phone ? "normal" : "nowrap",
  );
  await page.screenshot({
    path: `test-results/${info.project.name}-refreshed-list.png`,
  });

  await navigate(page, "Projects");
  if (phone)
    await expect(page.locator(".projects-page")).toHaveCSS(
      "padding-bottom",
      "6px",
    );
  const project = page.getByRole("button", { name: /^Platform PLT/ });
  await expect(project).toContainText(/\d+ of \d+ complete/);
  await page.screenshot({
    path: `test-results/${info.project.name}-refreshed-projects.png`,
  });
  await project.click();
  await expect(page.locator(".breadcrumb strong")).toHaveText("Platform");

  await navigate(page, "Settings");
  if (phone)
    await expect(page.locator(".settings-page")).toHaveCSS(
      "padding-bottom",
      "6px",
    );
  await page.getByRole("button", { name: "Light", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Light", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");
  await page.screenshot({
    path: `test-results/${info.project.name}-refreshed-settings.png`,
  });
  await page.getByRole("button", { name: "Install", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "Install on iPhone" }),
  ).toBeFocused();
  await expect(
    page.getByText("Open Tackle in Safari.", { exact: true }),
  ).toBeInViewport();
});

test("issue editor opens without a title caret and fits the title and footer", async ({
  page,
  baseURL,
}, info) => {
  const phone = info.project.name === "iphone";
  await openFixtureWorkspace(page, baseURL!);
  if (phone) await page.setViewportSize({ width: 320, height: 700 });
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  const dialog = page.getByRole("dialog");
  const title = dialog.getByLabel("Issue title", { exact: true });
  await expect(dialog.getByRole("heading", { level: 2 })).toBeFocused();
  await title.fill("Short title");
  await expect(title).toBeFocused();
  await expect(title).toHaveCSS("height", "31px");
  await expect(title).toHaveCSS("border-bottom-left-radius", "0px");
  await title.fill("First line\nSecond line");
  await expect(title).toHaveCSS("height", "61px");
  if (phone) {
    await title.fill(
      "Make the number fallback safe without breaking seeded games",
    );
    expect((await title.boundingBox())!.height).toBeGreaterThan(31);
  }
  await title.fill("Short title");
  await expect(title).toHaveCSS("height", "31px");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();

  await page
    .getByRole("button", { name: "New issue in Backlog", exact: true })
    .click();
  await expect(
    dialog.getByRole("heading", { name: "New issue" }),
  ).toBeFocused();
  await expect(title).toHaveCSS("height", "31px");
  await page.screenshot({
    path: `test-results/${info.project.name}-issue-layout.png`,
  });
  if (phone) {
    const footer = dialog.locator(".dialog-footer");
    await footer.evaluate((element) =>
      element.style.setProperty("--mobile-safe-area-bottom", "34px"),
    );
    await expect(footer).toHaveCSS("padding-bottom", "34px");
    await page.evaluate(() => {
      const viewport = window.visualViewport!;
      Object.defineProperties(viewport, {
        height: { configurable: true, value: 300 },
        offsetTop: { configurable: true, value: 24 },
      });
      viewport.dispatchEvent(new Event("resize"));
    });
    await expect(footer).toHaveCSS("padding-bottom", "6px");
    await expect(
      dialog.getByRole("button", { name: "Create issue" }),
    ).toBeInViewport();
  }
});

test("mobile landscape and short keyboard-like viewports keep save actions reachable", async ({
  page,
  baseURL,
}, info) => {
  await openFixtureWorkspace(page, baseURL!);
  await page.setViewportSize({
    width: info.project.name === "iphone" ? 852 : 1024,
    height: 393,
  });
  await page
    .getByRole("button", { name: "New issue in Backlog", exact: true })
    .click();
  await page.getByLabel("Description", { exact: true }).focus();
  const save = page.getByRole("button", { name: "Create issue", exact: true });
  await expect(save).toBeInViewport();
  await expect(
    page.getByRole("button", { name: "Close dialog" }),
  ).toBeInViewport();
  await expect(page.locator("html")).toHaveJSProperty(
    "scrollWidth",
    await page.locator("html").evaluate((el) => el.clientWidth),
  );
  await page.screenshot({
    path: `test-results/${info.project.name}-landscape-editor.png`,
  });
});

test("narrow dialogs keep actions visible when the visual viewport shrinks", async ({
  page,
  baseURL,
}, info) => {
  await openFixtureWorkspace(page, baseURL!);
  await page.setViewportSize({ width: 320, height: 700 });
  const issue = page.getByRole("button", { name: /Explore keyboard-first/ });
  await issue.click();
  const dialog = page.getByRole("dialog");
  const body = dialog.locator(".editor-scroll");
  if (info.project.name === "iphone") {
    await expect(dialog.getByRole("heading", { level: 2 })).toBeFocused();
    await page.screenshot({ path: "test-results/iphone-narrow-editor.png" });
  }
  await dialog.getByRole("button", { name: "Properties", exact: true }).click();
  await expect(
    dialog.getByRole("heading", { name: "Properties" }),
  ).toBeFocused();
  expect(await body.evaluate((element) => element.scrollTop)).toBeGreaterThan(
    0,
  );
  await expect(
    dialog.getByRole("button", { name: "Save", exact: true }),
  ).toBeInViewport();
  await dialog
    .getByRole("button", { name: "Delete issue", exact: true })
    .click();
  const confirmation = dialog.getByLabel("Confirm issue reference");
  await expect(confirmation).toBeInViewport();
  await confirmation.fill("PLT-1");
  await dialog.getByRole("button", { name: "Cancel deletion" }).click();
  await expect(confirmation).toHaveCount(0);
  await expect(
    dialog.getByRole("button", { name: "Delete issue", exact: true }),
  ).toBeFocused();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(issue).toBeInViewport();

  await page.getByRole("button", { name: "Open navigation" }).click();
  await page
    .getByRole("button", { name: "Create workspace", exact: true })
    .click();
  await expect(dialog).toHaveAccessibleName("Create workspace");
  if (info.project.name === "iphone") {
    await expect(dialog.getByRole("heading", { level: 2 })).toBeFocused();
  }
  await expect(dialog.getByLabel("Name", { exact: true })).toHaveCSS(
    "font-size",
    "16px",
  );
  const action = dialog.getByRole("button", { name: "Create workspace" });
  await dialog.getByLabel("Name", { exact: true }).fill("Mobile draft");
  await page.screenshot({
    path: `test-results/${info.project.name}-workspace-sheet.png`,
  });
  // Emulate keyboard occlusion without resizing the layout viewport.
  await page.evaluate(() => {
    const viewport = window.visualViewport!;
    Object.defineProperties(viewport, {
      height: { configurable: true, value: 300 },
      offsetTop: { configurable: true, value: 24 },
    });
    viewport.dispatchEvent(new Event("resize"));
  });
  await expect
    .poll(async () => {
      const bounds = await action.boundingBox();
      return bounds && Math.round(bounds.y + bounds.height);
    })
    .toBeLessThanOrEqual(324);
  await expect(
    dialog.getByRole("button", { name: "Close dialog" }),
  ).toBeInViewport();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
});

test("revision conflicts keep the draft until the user reviews the current version", async ({
  page,
}) => {
  await signIn(page);
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  await page
    .getByLabel("Description", { exact: true })
    .fill("Draft preserved through a conflict");
  const path = "/api/workspaces/0123456789abcdef01234567";
  const snapshot = await (await page.request.get(path)).json();
  const changed = await page.request.post(path, {
    headers: { origin: "http://127.0.0.1:3100" },
    data: {
      revision: snapshot.revision,
      operation: { type: "renameWorkspace", name: "Studio" },
      requestId: crypto.randomUUID(),
    },
  });
  expect(changed.ok()).toBeTruthy();
  // A real mutation advances the revision even if a prior test used this name.
  const latest = await changed.json();
  await page.request.post(path, {
    headers: { origin: "http://127.0.0.1:3100" },
    data: {
      revision: latest.revision,
      operation: { type: "renameWorkspace", name: "Studio updated" },
      requestId: crypto.randomUUID(),
    },
  });
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(
    page.getByText("This workspace changed on another device.", {
      exact: true,
    }),
  ).toBeVisible();
  await expect(page.getByLabel("Description", { exact: true })).toHaveValue(
    "Draft preserved through a conflict",
  );
  await expect(
    page.getByRole("button", { name: "Save", exact: true }),
  ).toBeDisabled();
  await page
    .getByRole("button", {
      name: "I reviewed it · Use latest revision",
      exact: true,
    })
    .click();
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByRole("dialog")).not.toBeVisible();
});

test("PWA caches only public assets and serves an offline landing page", async ({
  page,
  context,
}) => {
  await signIn(page);
  const manifest = await (
    await page.request.get("/manifest.webmanifest")
  ).json();
  expect(manifest.display).toBe("standalone");
  expect(
    manifest.icons.some((i: { purpose: string }) => i.purpose === "maskable"),
  ).toBeTruthy();
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready;
  });
  await page.reload();
  await expect(
    page.getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();
  const privateResponse = await page.request.get("/api/workspaces");
  expect(privateResponse.headers()["cache-control"]).toContain("no-store");
  const cached = await page.evaluate(async () => {
    const names = await caches.keys();
    const urls: string[] = [];
    for (const name of names)
      for (const request of await (await caches.open(name)).keys())
        urls.push(new URL(request.url).pathname);
    return urls;
  });
  expect(cached).toContain("/offline.html");
  expect(cached.some((url) => url.startsWith("/api/"))).toBeFalsy();
  await context.setOffline(true);
  await page.reload();
  await expect(
    page.getByRole("heading", { name: "You’re offline" }),
  ).toBeVisible();
  await context.setOffline(false);
  await page.getByRole("link", { name: "Try again" }).click();
  await expect(
    page.getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();
});

test.describe("saved-data failure", () => {
  test.use({ serviceWorkers: "block" });
  test("invalid persisted data leaves the editor read-only and preserves its draft", async ({
    page,
  }) => {
    await signIn(page);
    const diagnostic = `Invalid saved data. Nothing was changed. ${"The saved issue could not be validated; repair the source record before retrying. ".repeat(3)}`;
    await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
    await page
      .getByLabel("Description", { exact: true })
      .fill("Preserved while read-only");
    await page.route("**/api/workspaces/0123456789abcdef01234567", (route) =>
      route.request().method() === "POST"
        ? route.fulfill({
            status: 422,
            contentType: "application/json",
            body: JSON.stringify({
              error: diagnostic,
            }),
          })
        : route.continue(),
    );
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await page
      .getByRole("dialog")
      .getByText("Details", { exact: true })
      .click();
    await expect(page.getByRole("dialog").getByText(diagnostic)).toBeVisible();
    await expect(
      page.getByRole("button", { name: "Save", exact: true }),
    ).toBeDisabled();
    await expect(
      page.getByRole("button", { name: "Delete issue", exact: true }),
    ).toBeDisabled();
    await expect(page.getByLabel("Description", { exact: true })).toHaveValue(
      "Preserved while read-only",
    );
  });
});

test("workspace and project creation persist through reload", async ({
  page,
}, info) => {
  await signIn(page);
  const toggle = page.getByRole("button", { name: "Open navigation" });
  if (await toggle.isVisible()) await toggle.click();
  await page
    .getByRole("button", { name: "Create workspace", exact: true })
    .click();
  await page
    .getByRole("dialog")
    .getByLabel("Name", { exact: true })
    .fill(`Web verification ${info.project.name}`);
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Create workspace", exact: true })
    .click();
  await expect(page.getByRole("dialog")).not.toBeVisible();
  // Close the mobile drawer after the create flow if it is still open.
  const close = page.getByRole("button", {
    name: "Close navigation",
    exact: true,
  });
  if (await close.count()) await close.last().click();
  await page.getByRole("button", { name: "New project", exact: true }).click();
  await page
    .getByRole("dialog")
    .getByLabel("Name", { exact: true })
    .fill("Mobile project");
  await page.getByLabel("Issue prefix", { exact: true }).fill("MOB");
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Create project", exact: true })
    .click();
  await expect(page.getByRole("dialog")).not.toBeVisible();
  await page.reload();
  // Explicitly select the newly created workspace after refresh.
  await expect(page.locator(".app-shell")).toBeVisible();
  if (await toggle.isVisible()) await toggle.click();
  await page
    .getByLabel("Workspace", { exact: true })
    .selectOption({ label: `Web verification ${info.project.name}` });
  if (await close.count()) await close.last().click();
  await navigate(page, "Projects");
  await expect(
    page.getByRole("button", { name: /Mobile project MOB/ }),
  ).toBeVisible();
});
