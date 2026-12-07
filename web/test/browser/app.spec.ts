import { readFileSync } from "node:fs";
import { id, nativeRecords } from "../fixtures";
import { restore } from "../../src/server/records";
import { test, expect, type Locator, type Page } from "@playwright/test";
async function signIn(
  page: Page,
  username = test.info().project.name === "iphone"
    ? "test-user-mobile"
    : "test-user",
) {
  await page.goto("/");
  await page.getByLabel("Username", { exact: true }).fill(username);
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
const workspaceSwitcher = (page: Page) => page.locator(".workspace-trigger");
async function expectCurrentWorkspace(page: Page, name: string | RegExp) {
  await expect(workspaceSwitcher(page)).toHaveAttribute(
    "aria-label",
    typeof name === "string"
      ? `Switch workspace: ${name}`
      : new RegExp(`^Switch workspace: ${name.source.replace(/^\^/, "")}`),
  );
}
/** Names in the workspace menu, opening and closing the phone drawer as needed. */
async function listedWorkspaces(page: Page) {
  const toggle = page.getByRole("button", { name: "Open navigation" });
  const drawer = await toggle.isVisible();
  if (drawer) await toggle.click();
  await workspaceSwitcher(page).click();
  const names = await page
    .getByRole("menu", { name: "Workspaces" })
    .locator(".workspace-choice")
    .evaluateAll((items) =>
      items.map((item) => item.getAttribute("aria-label")),
    );
  await page.keyboard.press("Escape");
  if (drawer)
    await page
      .getByRole("button", { name: "Close navigation", exact: true })
      .last()
      .click();
  return names;
}
async function chooseWorkspace(page: Page, name: string) {
  await workspaceSwitcher(page).click();
  await page.getByRole("menuitemradio", { name, exact: true }).click();
}
async function openWorkspaceCreator(page: Page) {
  await workspaceSwitcher(page).click();
  await page.getByRole("menuitem", { name: "Create workspace" }).click();
}
/** Long-press a phone board card: its menu moves, then opens, the issue. */
async function checkCardMenu(page: Page) {
  const card = page.getByRole("button", { name: /Explore keyboard-first/ });
  const longPress = async () => {
    await card.scrollIntoViewIfNeeded();
    // Let lane snapping settle; scrolling the board closes an open menu.
    await page.waitForTimeout(500);
    const box = (await card.boundingBox())!;
    const point = {
      pointerType: "touch",
      isPrimary: true,
      clientX: box.x + box.width / 2,
      clientY: box.y + 20,
    };
    await card.dispatchEvent("pointerdown", point);
    await page.waitForTimeout(600);
    await card.dispatchEvent("pointerup", point);
    await card.dispatchEvent("click");
  };
  const menu = page.getByRole("menu", { name: /^Move / });

  // Earlier tests may have moved the issue, so start from its current lane.
  const lane = (name: string) =>
    page
      .locator(".board-column")
      .filter({ has: page.getByRole("heading", { name, exact: true }) });
  const start = (await card.evaluate(
    (element) =>
      element.closest(".board-column")?.querySelector("h2")?.textContent,
  ))!;
  const target = start === "In review" ? "Done" : "In review";

  // A long press opens the menu instead of the issue, on the current status.
  await longPress();
  await expect(menu).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(card).toHaveClass(/lifted/);
  await expect(
    menu.getByRole("menuitemradio", { name: start }),
  ).toHaveAttribute("aria-checked", "true");
  await page.screenshot({ path: "test-results/iphone-card-menu.png" });
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);

  // Moving uses the same commit as dragging and leaves the issue reachable.
  await longPress();
  await menu.getByRole("menuitemradio", { name: target }).click();
  await expect(menu).toHaveCount(0);
  await expect(
    lane(target).getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();
  await longPress();
  await expect(
    menu.getByRole("menuitemradio", { name: target }),
  ).toHaveAttribute("aria-checked", "true");
  await menu.getByRole("menuitemradio", { name: start }).click();
  await expect(
    lane(start).getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();

  // Open issue still reaches the editor.
  await longPress();
  await menu.getByRole("menuitem", { name: "Open issue" }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
}
async function openDescriptionWriter(dialog: Locator) {
  await dialog.getByRole("button", { name: "Write", exact: true }).click();
  return dialog.getByRole("textbox", { name: "Description" });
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
  baseURL,
}, info) => {
  const isPhone = info.project.name === "iphone";
  const requests: string[] = [];
  page.on("request", (request) => {
    const url = new URL(request.url());
    if (request.method() === "GET" && url.pathname.startsWith("/api/"))
      requests.push(url.pathname + url.search);
  });
  await openFixtureWorkspace(page, baseURL!);
  const workspacePath = "/api/workspaces/0123456789abcdef01234567";
  expect(requests).toEqual(["/api/workspaces?session=1", workspacePath]);

  const refreshed = page.waitForResponse(
    (response) => new URL(response.url()).pathname === workspacePath,
  );
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  const response = await refreshed;
  expect(response.status()).toBe(204);
  expect(response.headers()["cache-control"]).toContain("no-store");
  await expect(
    page.getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();
  await expect(page.locator("html")).toHaveJSProperty(
    "scrollWidth",
    await page.locator("html").evaluate((el) => el.clientWidth),
  );
  const boardCard = page.getByRole("button", {
    name: /Explore keyboard-first/,
  });
  await expect(boardCard.locator(".card-title")).toHaveCSS(
    "font-size",
    isPhone ? "16px" : "12.15px",
  );
  await expect(boardCard.locator(".id-tag")).toHaveCSS("font-size", "10.5px");
  await expect(boardCard.locator(".label-chip")).toHaveCSS(
    "font-size",
    isPhone ? "13px" : "11px",
  );
  await page.screenshot({
    path: `test-results/${info.project.name}-board.png`,
  });
  // A single-point estimate reads in the singular.
  await expect(
    page
      .getByRole("button", { name: /Explore keyboard-first/ })
      .locator(".estimate"),
  ).toHaveText("1 pt");
  const rail = page.getByRole("navigation", { name: "Board lanes" });
  if (info.project.name === "iphone") {
    // The lane rail jumps between lanes and follows the board's scroll.
    const lanes = rail.getByRole("button");
    await expect(lanes).toHaveCount(4);
    await expect(lanes.first()).toHaveAttribute("aria-current", "true");
    await lanes.nth(2).click();
    await expect(lanes.nth(2)).toHaveAttribute("aria-current", "true");
    await expect
      .poll(() => page.locator(".board").evaluate((board) => board.scrollLeft))
      .toBeGreaterThan(0);
    await page
      .locator(".board")
      .evaluate((board) => board.scrollTo({ left: 0 }));
    await expect(lanes.first()).toHaveAttribute("aria-current", "true");
  } else {
    await expect(rail).toBeHidden();
  }
  await page.getByRole("button", { name: "List", exact: true }).click();
  await page.screenshot({ path: `test-results/${info.project.name}-list.png` });
  // List headings pin while their rows scroll and keep the group's filter.
  const listHeading = page.locator(".issue-group .group-heading").first();
  await expect(listHeading).toHaveCSS("position", "sticky");
  await expect(listHeading.locator(".column-filter")).toHaveCount(1);
  await navigate(page, "Projects");
  await expect(
    page.getByRole("heading", { name: "Projects", exact: true, level: 1 }),
  ).toBeVisible();
  const platformMark = page
    .getByRole("button", { name: /^Platform PLT/ })
    .locator(".project-card-mark");
  await expect(platformMark).toHaveCSS("color", "rgb(167, 150, 255)");
  await page.screenshot({
    path: `test-results/${info.project.name}-projects.png`,
  });
  await navigate(page, "Settings");
  await page.screenshot({
    path: `test-results/${info.project.name}-settings-dark.png`,
  });
  await page.getByRole("button", { name: "Bluelight", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await expect(page.locator("body")).toHaveCSS(
    "background-color",
    "rgb(17, 19, 26)",
  );
  await expect(page.locator(".app-header")).toHaveCSS(
    "background-color",
    "rgb(15, 17, 23)",
  );
  await page.screenshot({
    path: `test-results/${info.project.name}-settings-light.png`,
  });
  await navigate(page, "Projects");
  await expect(platformMark).toHaveCSS("color", "rgb(129, 140, 248)");
  await page.screenshot({
    path: `test-results/${info.project.name}-projects-light.png`,
  });
  await page.getByRole("button", { name: /^Platform PLT/ }).click();
  await page.getByRole("button", { name: "Board", exact: true }).click();
  await expect(page.locator(".group-heading .status-InProgress")).toHaveCSS(
    "color",
    "rgb(251, 191, 36)",
  );
  await expect(
    page
      .getByRole("button", { name: /Explore keyboard-first/ })
      .locator(".label-chip"),
  ).toHaveCSS("color", "rgb(251, 113, 133)");
  await page.screenshot({
    path: `test-results/${info.project.name}-board-light.png`,
  });
  await page.getByRole("button", { name: "List", exact: true }).click();
  await page.screenshot({
    path: `test-results/${info.project.name}-list-light.png`,
  });
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeFocused();
  await expect(dialog.locator(".markdown p").first()).toBeVisible();
  await page.screenshot({
    path: `test-results/${info.project.name}-issue-light.png`,
  });
  const caption = dialog.locator(".description-header > span");
  await expect(caption).toHaveCSS("font-family", /^Plex,/);
  await expect(caption).toHaveCSS("font-weight", "600");
  await expect(dialog.locator(".dialog-title-badge h2")).toHaveCSS(
    "font-family",
    /^PlexMono,/,
  );
  const description = await openDescriptionWriter(dialog);
  await expect(description).toHaveCSS("font-family", /^Plex,/);
  await expect(description).toHaveCSS("font-size", isPhone ? "16px" : "12.6px");
  await description.fill(
    "### Heading\n\n#### Details\n\n**Text** and `code`\n\n| Metric | Value |\n| :-- | --: |\n| Max drawdown | 30–33% |",
  );
  await dialog.getByRole("button", { name: "Preview", exact: true }).click();
  const markdown = dialog.locator(".markdown");
  await expect(markdown.locator("p")).toHaveCSS(
    "font-size",
    isPhone ? "16px" : "12.15px",
  );
  const heading = markdown.getByRole("heading", { level: 3 });
  const details = markdown.getByRole("heading", { level: 4 });
  await expect(heading).toHaveCSS("font-weight", "600");
  await expect(details).toHaveCSS("font-weight", "600");
  await expect(details).toHaveCSS("font-size", "13.5px");
  await expect(markdown.locator("strong")).toHaveCSS("font-weight", "600");
  await expect(markdown.locator("code")).toHaveCSS("font-family", /^PlexMono,/);
  const table = markdown.locator(".markdown-table table");
  const tableWidth = await table.evaluate(
    (element) => element.getBoundingClientRect().width,
  );
  const frameWidth = await markdown
    .locator(".markdown-table")
    .evaluate((element) => element.clientWidth);
  expect(Math.abs(tableWidth - frameWidth)).toBeLessThan(1);
  await expect(table.locator("th").first()).not.toHaveCSS(
    "background-color",
    "rgba(0, 0, 0, 0)",
  );
  await expect(table.locator("tbody td").first()).toHaveCSS(
    "font-weight",
    "600",
  );
  await expect(table.locator("tbody td").last()).toHaveCSS(
    "text-align",
    "right",
  );
  await page.screenshot({
    path: `test-results/${info.project.name}-markdown-light.png`,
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
  await expect(dialog).toHaveAccessibleName("New issue");
  await expect(dialog).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).not.toBeVisible();
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await expect(page.locator(".app-header")).toBeVisible();
  await navigate(page, "Settings");
  await expect(
    page.getByRole("button", { name: "Bluelight", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");
});
test.describe("issue filters", () => {
  // Fixture issues were created at 2026-11-07 02:50 in this timezone.
  test.use({ timezoneId: "Asia/Kolkata" });
  const chooseFilter = async (
    dialog: Locator,
    label: string,
    option: string,
  ) => {
    await dialog.getByRole("combobox", { name: label, exact: true }).click();
    await dialog.getByRole("option", { name: option, exact: true }).click();
  };
  const openAdvanced = async (page: Page) => {
    const toggle = page.getByRole("button", { name: "Show filters" });
    if (
      (await toggle.isVisible()) &&
      (await toggle.getAttribute("aria-expanded")) === "false"
    )
      await toggle.click();
    await page
      .getByRole("button", { name: "Advanced filters", exact: true })
      .click();
    return page.getByRole("dialog", { name: "Advanced filters" });
  };
  test("native-style filter controls combine rules and keep unapplied changes local", async ({
    page,
  }, info) => {
    const phone = info.project.name === "iphone";
    if (!phone) await page.setViewportSize({ width: 1280, height: 770 });
    await signIn(page, "test-user-views");
    let dialog = await openAdvanced(page);
    await expect(dialog).toBeFocused();
    await expect(dialog.getByRole("heading", { level: 3 })).toHaveText([
      "Workflow",
      "Dates",
      "People & organization",
      "Details",
    ]);
    if (!phone) {
      const bounds = await dialog.boundingBox();
      expect(bounds?.width).toBe(470);
      expect(Math.round(bounds?.height ?? 0)).toBe(610);
    }
    expect(
      await dialog.evaluate(
        (element) => getComputedStyle(element, "::backdrop").backgroundColor,
      ),
    ).toBe("rgba(0, 0, 0, 0)");
    await page.mouse.move(0, 0);
    await dialog.screenshot({
      path: `test-results/${info.project.name}-advanced-filters.png`,
    });

    const date = dialog.getByRole("combobox", { name: "Created", exact: true });
    await date.focus();
    await page.keyboard.press("ArrowDown");
    await expect(date).toHaveAttribute("aria-expanded", "true");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await expect(date).toHaveText("Today");
    await date.click();
    await page.keyboard.press("Escape");
    await expect(date).toHaveAttribute("aria-expanded", "false");
    await expect(dialog).toBeVisible();
    await date.click();
    await expect(date).toHaveAttribute("aria-expanded", "true");
    await page.mouse.click(2, 2);
    await expect(date).toHaveAttribute("aria-expanded", "false");
    await expect(dialog).toBeVisible();
    await dialog.getByRole("button", { name: "Clear", exact: true }).click();

    for (const name of ["Backlog", "In progress", "High", "Medium"]) {
      const button = dialog.getByRole("button", { name, exact: true });
      await button.click();
      await expect(button).toHaveAttribute("aria-pressed", "true");
    }
    const assignee = dialog.getByRole("combobox", {
      name: "Assignee",
      exact: true,
    });
    await assignee.click();
    await expect(
      dialog.getByRole("option", { name: "AI", exact: true }),
    ).toBeVisible();
    await expect(
      dialog.getByRole("option", { name: "test-user-views", exact: true }),
    ).toBeVisible();
    await page.screenshot({
      path: `test-results/${info.project.name}-advanced-filter-picker.png`,
    });
    await dialog
      .getByRole("option", { name: "Unassigned", exact: true })
      .click();
    await chooseFilter(dialog, "Label", "Design");
    await chooseFilter(dialog, "Cycle", "Cycle 14 · Active");
    await chooseFilter(dialog, "Project", "Platform");
    await expect(dialog.locator(".filter-active")).toHaveText("6 active");
    if (!phone) {
      await page.setViewportSize({ width: 1000, height: 600 });
      await page.mouse.move(0, 0);
      await dialog.screenshot({
        path: "test-results/desktop-advanced-filters-selected-small.png",
      });
    }
    await dialog.getByRole("button", { name: "Apply", exact: true }).click();
    await expect(page.locator(".issue-card .card-title")).toHaveText([
      "Explore keyboard-first navigation",
    ]);

    dialog = await openAdvanced(page);
    await dialog.getByRole("button", { name: "Clear", exact: true }).click();
    await expect(dialog.locator(".filter-active")).toHaveCount(0);
    await dialog
      .getByRole("button", { name: "Discard filter changes" })
      .click();
    await expect(page.locator(".issue-card .card-title")).toHaveCount(1);
    await expect(
      page.getByRole("button", { name: "Advanced filters", exact: true }),
    ).toBeFocused();
    dialog = await openAdvanced(page);
    await dialog.getByRole("button", { name: "Clear", exact: true }).click();
    // Phones show the panel full screen, so there is no outside to tap.
    if (phone)
      await dialog
        .getByRole("button", { name: "Discard filter changes" })
        .click();
    else await page.mouse.click(2, 2);
    await expect(dialog).toHaveCount(0);
    await expect(page.locator(".issue-card .card-title")).toHaveCount(1);
    await page
      .getByRole("button", { name: "Clear filters", exact: true })
      .click();
    await expect(page.locator(".issue-card .card-title")).toHaveCount(10);
  });

  // test-user-views has a private copy of the fixture that no test edits.
  test("date windows, custom ranges, and column filters stay view-only", async ({
    page,
  }) => {
    await page.clock.setFixedTime(new Date("2026-11-13T12:00:00+05:30"));
    await signIn(page, "test-user-views");
    const count = page.locator(".view-controls .issue-count");
    const titles = () =>
      page.locator(".issue-card .card-title").allTextContents();
    const original = await titles(),
      total = `${original.length} issues`;
    await expect(count).toHaveText(total);
    const created = async (window: string, from = "", through = "") => {
      const dialog = await openAdvanced(page);
      await chooseFilter(dialog, "Created", window);
      if (window === "Date range…") {
        await dialog.getByLabel("Created from").fill(from);
        await dialog.getByLabel("Created through").fill(through);
      }
      await dialog.getByRole("button", { name: "Apply" }).click();
      await expect(dialog).toHaveCount(0);
    };

    // The seventh local calendar date (Nov 7) is still inside Last 7 days.
    await created("Last 7 days");
    await expect(count).toHaveText("10 issues");
    await created("Unknown date");
    await expect(count).toHaveText("0 issues");
    await created("Date range…", "2026-11-07", "2026-11-07");
    await expect(count).toHaveText("10 issues");
    await created("Date range…", "2026-11-08", "2026-11-13");
    await expect(count).toHaveText("0 issues");
    let dialog = await openAdvanced(page);
    await dialog.getByLabel("Created from").fill("2026-11-14");
    await expect(dialog.getByRole("alert")).toContainText("on or before");
    await expect(dialog.getByRole("button", { name: "Apply" })).toBeDisabled();
    await dialog.getByRole("button", { name: "Cancel" }).click();
    await expect(count).toHaveText("0 issues");
    dialog = await openAdvanced(page);
    await dialog.getByRole("button", { name: "Clear" }).click();
    await dialog.getByRole("button", { name: "Apply" }).click();
    await expect(count).toHaveText(total);

    // A column filter narrows only its own column and count.
    const column = (name: string) =>
      page.locator(".board-column").filter({
        has: page.getByRole("heading", { name, exact: true }),
      });
    const counts = async () =>
      Promise.all(
        ["Backlog", "In progress", "In review", "Done"].map((name) =>
          column(name).locator(".count").textContent(),
        ),
      );
    const before = await counts(),
      withSubtasks = await column("Backlog")
        .locator(".issue-card")
        .filter({ has: page.locator(".subtask-progress") })
        .count(),
      kept = Number(before[0]) - withSubtasks;
    expect(withSubtasks).toBeGreaterThan(0);
    await column("Backlog")
      .getByRole("button", { name: /^Backlog filters/ })
      .click();
    dialog = page.getByRole("dialog");
    await expect(dialog).toHaveAccessibleName("Backlog filters");
    await expect(
      dialog.getByRole("group", { name: "Status", exact: true }),
    ).toHaveCount(0);
    await page.screenshot({
      path: `test-results/${test.info().project.name}-column-filter.png`,
    });
    await chooseFilter(dialog, "Subtasks", "No subtasks");
    await dialog.getByRole("button", { name: "Apply" }).click();
    await expect(column("Backlog").locator(".count")).toHaveText(String(kept));
    await expect(
      column("Backlog").getByRole("button", { name: /^Backlog filters/ }),
    ).toHaveAccessibleName(`Backlog filters: 1 filter, ${withSubtasks} hidden`);
    expect((await counts()).slice(1)).toEqual(before.slice(1));
    await expect(count).toHaveText(`${original.length - withSubtasks} issues`);

    await page.getByRole("button", { name: "Clear filters" }).click();
    await expect(count).toHaveText(total);
    expect(await counts()).toEqual(before);
    expect(await titles()).toEqual(original);
  });
});
test("copying a project to another workspace keeps issues and full pictures", async ({
  page,
  baseURL,
}, info) => {
  // test-user-copy owns a private fixture copy whose PLT-1 has a picture.
  await signIn(page, "test-user-copy");
  const sourceId = "0123456789abcdef01234569";
  const headers = { origin: new URL(baseURL!).origin };
  const created = await page.request.post("/api/workspaces", {
    headers,
    data: {
      name: `Copy target ${info.project.name}`,
      requestId: crypto.randomUUID(),
    },
  });
  expect(created.ok()).toBeTruthy();
  const targetId: string = (await created.json()).id;
  const snapshot = async (id: string) =>
    (await page.request.get(`/api/workspaces/${id}`)).json();
  const source = await snapshot(sourceId);
  await page.reload();
  await expect(
    page.getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();
  await navigate(page, "Projects");
  await page
    .locator("article")
    .filter({ hasText: "Platform" })
    .getByRole("button", { name: "Edit project" })
    .click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Copy project" }).click();
  const destination = dialog.getByRole("combobox", {
    name: "Destination workspace",
  });
  // Only the user's other workspaces are offered.
  const { workspaces } = await (
    await page.request.get("/api/workspaces?session=1")
  ).json();
  const options = await destination
    .locator("option")
    .evaluateAll((list) => list.map((o) => (o as HTMLOptionElement).value));
  expect(options.sort()).toEqual(
    workspaces
      .map((w: { id: string }) => w.id)
      .filter((id: string) => id !== sourceId)
      .sort(),
  );
  await destination.selectOption(targetId);
  const key = dialog.getByLabel("Project key in destination");
  await key.fill("P-1");
  await dialog.getByRole("button", { name: "Copy to workspace" }).click();
  await expect(dialog.getByRole("alert")).toContainText("1–8 letters");
  await page.screenshot({
    path: `test-results/${info.project.name}-copy-project.png`,
  });
  expect((await snapshot(targetId)).projects).toEqual([]);
  await key.fill("PLTC");
  await dialog.getByRole("button", { name: "Copy to workspace" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: /PLTC-1.*Explore keyboard-first/ }),
  ).toBeVisible();
  await expect(page.locator(".view-controls .issue-count")).toHaveText(
    "10 issues",
  );

  const target = await snapshot(targetId);
  expect(target.projects.map((p: { key: string }) => p.key)).toEqual(["PLTC"]);
  type Row = { id: string; title: string; number: string; status: string };
  const summary = (issues: Row[]) =>
    issues.map(({ title, number, status }) => [title, number, status]);
  expect(summary(target.issues)).toEqual(
    summary(
      source.issues.filter((i: { projectId: string }) => i.projectId === "2"),
    ),
  );
  expect(await snapshot(sourceId)).toEqual(source);
  const copied = target.issues[0];
  expect(copied.pictures).toEqual(source.issues[0].pictures);
  const picture = await page.request.get(
    `/api/workspaces/${targetId}/pictures/${copied.id}/native-picture`,
  );
  expect(Buffer.from(await picture.body())).toEqual(
    readFileSync(new URL("../../../assets/Tackle-mark.png", import.meta.url)),
  );
});
test("pasted pictures stay in the draft until saved and keep their pixels", async ({
  page,
}) => {
  // test-user-pictures owns a private fixture workspace.
  const workspace = "0123456789abcdef0123456a";
  const sharp = (await import("sharp")).default;
  const transparent = await sharp({
    create: {
      width: 40,
      height: 30,
      channels: 4,
      background: { r: 0, g: 128, b: 255, alpha: 0.25 },
    },
  })
    .png()
    .toBuffer();
  const tooWide = await sharp({
    create: { width: 8193, height: 1, channels: 4, background: "#000" },
  })
    .png()
    .toBuffer();
  await signIn(page, "test-user-pictures");
  const issue = page.getByRole("button", {
    name: /Add workspace activity feed/,
  });
  const dialog = page.getByRole("dialog");
  // Issues open in Preview; paste into the Markdown source.
  const edit = async () => {
    await issue.click();
    await dialog.getByRole("button", { name: "Write", exact: true }).click();
  };
  const paste = (png: Buffer) =>
    page.getByLabel("Description", { exact: true }).evaluate(
      (target, bytes) => {
        const data = new DataTransfer();
        data.items.add(
          new File([new Uint8Array(bytes)], "screenshot.png", {
            type: "image/png",
          }),
        );
        target.dispatchEvent(
          new ClipboardEvent("paste", {
            clipboardData: data,
            bubbles: true,
            cancelable: true,
          }),
        );
      },
      [...png],
    );
  const snapshot = async () =>
    (await page.request.get(`/api/workspaces/${workspace}`)).json();
  const before = await snapshot();
  const description = before.issues[1].description;

  // Cancel discards a pasted picture and leaves the saved issue unchanged.
  await edit();
  await paste(transparent);
  await expect(
    dialog.getByRole("img", { name: "New picture 1" }),
  ).toBeVisible();
  await expect(dialog.getByLabel("Description", { exact: true })).toHaveValue(
    description,
  );
  await dialog
    .getByRole("img", { name: "New picture 1" })
    .scrollIntoViewIfNeeded();
  await page.screenshot({
    path: `test-results/${test.info().project.name}-new-picture.png`,
  });
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await snapshot()).toEqual(before);

  // Over-limit pictures are rejected before upload.
  await edit();
  await paste(tooWide);
  await expect(dialog.getByRole("alert")).toContainText("8192 pixels per side");
  await expect(dialog.getByRole("img", { name: /picture/ })).toHaveCount(0);

  await paste(transparent);
  await expect(
    dialog.getByRole("img", { name: "New picture 1" }),
  ).toBeVisible();
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  // The dialog hides while saving; wait until the editor closes.
  await expect(page.locator("dialog")).toHaveCount(0);
  await page.reload();
  await issue.click();
  const saved = dialog.getByRole("img", { name: "Picture 1" });
  await expect(saved).toBeVisible();
  await expect
    .poll(() => saved.evaluate((img) => (img as HTMLImageElement).naturalWidth))
    .toBe(40);
  const after = await snapshot();
  expect(after.issues[1].description).toBe(description);
  const [picture] = after.issues[1].pictures;
  expect(picture).toMatchObject({ width: 40, height: 30 });
  const bytes = await page.request.get(
    `/api/workspaces/${workspace}/pictures/${after.issues[1].id}/${picture.id}`,
  );
  expect(Buffer.from(await bytes.body())).toEqual(transparent);
});
test("desktop issue toolbar fits as the viewport and sidebar change", async ({
  page,
}, info) => {
  test.skip(info.project.name !== "desktop");
  await page.setViewportSize({ width: 1280, height: 800 });
  await signIn(page);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));

  const toolbar = page.locator(".toolbar");
  const measure = () =>
    toolbar.evaluate((el) => {
      const rect = (selector: string) =>
        el.querySelector(selector)!.getBoundingClientRect().toJSON();
      return {
        view: rect(".segmented"),
        labels: rect(".label-filters"),
        priority: rect("#priority-filter"),
        assignee: rect("#assignee-filter"),
        search: rect(".search-field"),
      };
    });

  const wide = await measure();
  expect(wide.priority.y + wide.priority.height / 2).toBeCloseTo(
    wide.view.y + wide.view.height / 2,
    0,
  );
  expect(wide.assignee.y).toBe(wide.priority.y);
  expect(wide.search.y).toBe(wide.priority.y);
  expect(wide.search.height).toBe(wide.priority.height);
  expect(wide.assignee.height).toBe(wide.priority.height);
  await toolbar.screenshot({ path: "test-results/desktop-toolbar-1280.png" });

  await page.getByLabel("Filter priority").selectOption("High");
  await page.getByRole("textbox", { name: "Search issues" }).fill("keyboard");
  await page.getByRole("button", { name: "Clear search" }).click();
  await expect(
    page.getByRole("textbox", { name: "Search issues" }),
  ).toBeEmpty();
  await page.getByRole("button", { name: "Clear filters" }).click();

  await page.setViewportSize({ width: 1100, height: 800 });
  const narrow = await measure();
  expect(narrow.priority.y).toBeGreaterThanOrEqual(narrow.labels.bottom);
  expect(narrow.priority.x).toBe(narrow.view.x);
  await toolbar.screenshot({ path: "test-results/desktop-toolbar-1100.png" });

  const sidebar = page.locator("#workspace-navigation");
  const collapse = page.getByRole("button", { name: "Collapse sidebar" });
  const expand = page.getByRole("button", { name: "Expand sidebar" });
  await expect(collapse).toHaveAttribute("aria-expanded", "true");
  await collapse.press("Enter");
  await expect(sidebar).toBeHidden();
  await expect(expand).toHaveAttribute("aria-expanded", "false");
  await expect(expand).toBeFocused();
  const collapsed = await measure();
  expect(collapsed.priority.y + collapsed.priority.height / 2).toBeCloseTo(
    collapsed.view.y + collapsed.view.height / 2,
    0,
  );
  await page.screenshot({ path: "test-results/desktop-sidebar-collapsed.png" });

  await page.reload();
  await expect(expand).toBeVisible();
  await expect(sidebar).toBeHidden();
  await page.setViewportSize({ width: 820, height: 800 });
  const openNavigation = page.getByRole("button", { name: "Open navigation" });
  await openNavigation.click();
  await expect(sidebar).toBeInViewport();
  await page.keyboard.press("Escape");
  await expect(openNavigation).toBeFocused();

  await page.setViewportSize({ width: 1100, height: 800 });
  await expect(sidebar).toBeHidden();
  await expand.click();
  await expect(sidebar).toBeVisible();
});
test("Command-B toggles the desktop sidebar outside text fields and dialogs", async ({
  page,
}, info) => {
  test.skip(info.project.name !== "desktop");
  await signIn(page);
  const sidebar = page.locator("#workspace-navigation");
  await expect(sidebar).toBeVisible();
  await page.keyboard.press("ControlOrMeta+b");
  await expect(sidebar).toBeHidden();
  await page.reload();
  await expect(sidebar).toBeHidden();
  await page.keyboard.press("ControlOrMeta+b");
  await expect(sidebar).toBeVisible();

  const search = page.getByRole("textbox", {
    name: "Search issues",
    exact: true,
  });
  await search.focus();
  await page.keyboard.press("ControlOrMeta+b");
  await expect(sidebar).toBeVisible();
  await search.blur();

  await page.keyboard.press("n");
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.keyboard.press("ControlOrMeta+b");
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(sidebar).toBeVisible();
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
    "Changes sync when you reconnect",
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
  await page.evaluate(() => {
    const setItem = Storage.prototype.setItem;
    Storage.prototype.setItem = function (key, value) {
      if (key.startsWith("tackle:pending:"))
        throw new DOMException(
          "Test queue storage limit",
          "QuotaExceededError",
        );
      setItem.call(this, key, value);
    };
  });
  await page.getByRole("button", { name: "Create issue", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.locator(".notice-error")).toContainText(
    "could not keep this change for background sync",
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
  const dialog = page.getByRole("dialog");
  const editSubtask = dialog.getByRole("button", { name: "Edit sub-issue 2" });
  const subtask = dialog.getByRole("textbox", {
    name: "Sub-issue 2",
    exact: true,
  });
  const savedSubtask = await subtask.inputValue();
  await dialog.getByRole("button", { name: "Add sub-issue" }).click();
  await dialog.getByRole("button", { name: "Edit sub-issue 3" }).click();
  const emptySubtask = dialog.getByRole("textbox", {
    name: "Sub-issue 3",
    exact: true,
  });
  await expect(emptySubtask).toBeFocused();
  await expect(emptySubtask).toHaveCSS("outline-style", "none");
  await expect(emptySubtask).not.toHaveCSS(
    "border-bottom-color",
    "rgba(0, 0, 0, 0)",
  );
  await dialog
    .locator(".subtask")
    .last()
    .screenshot({
      path: `test-results/${info.project.name}-subtask-focus.png`,
    });
  await editSubtask.click();
  await subtask.fill("Discard this sub-issue edit");
  await page.getByLabel("Issue title", { exact: true }).fill("Cancelled title");
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(
    page.getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  await expect(subtask).toHaveValue(savedSubtask);
  const draftDescription = await openDescriptionWriter(
    page.getByRole("dialog"),
  );
  await draftDescription.fill("# Mobile draft\n\n**Kept safely**");
  const editedSubtask = `Edited on ${info.project.name}`;
  await editSubtask.click();
  await expect(subtask).toBeFocused();
  await subtask.pressSequentially(editedSubtask);
  await expect(subtask).toHaveValue(editedSubtask);
  await subtask.press("Enter");
  await expect(editSubtask).toBeFocused();
  await page.screenshot({
    path: `test-results/${info.project.name}-issue.png`,
  });
  await page.reload();
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  await expect(
    page.getByRole("dialog").getByRole("heading", { name: "Mobile draft" }),
  ).toBeVisible();
  await openDescriptionWriter(page.getByRole("dialog"));
  await expect(draftDescription).toHaveValue(
    "# Mobile draft\n\n**Kept safely**",
  );
  await expect(subtask).toHaveValue(editedSubtask);
  await page.getByLabel("Status", { exact: true }).selectOption("InReview");
  // The primary action is a plain label; ⌘↵ / Ctrl+Enter still saves.
  const save = page.getByRole("button", { name: "Save", exact: true });
  await expect(save).toHaveText("Save");
  await expect(save.locator("kbd")).toHaveCount(0);
  if (info.project.name === "iphone") await save.click();
  else await page.keyboard.press("ControlOrMeta+Enter");
  await expect(page.getByRole("dialog")).not.toBeVisible();
  await page.keyboard.press("n");
  const create = page
    .getByRole("dialog")
    .getByRole("button", { name: "Create issue", exact: true });
  await expect(create).toHaveText("Create issue");
  await expect(create.locator("kbd")).toHaveCount(0);
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  await expect(page.getByLabel("Status", { exact: true })).toHaveValue(
    "InReview",
  );
  await expect(subtask).toHaveValue(editedSubtask);
  await expect(page.getByRole("dialog")).toHaveAccessibleName("PLT-1");
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
});
test("offline saves stay queued and reconnect creates one issue", async ({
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
  await expect(page.getByRole("dialog")).not.toBeVisible();
  await expect(
    page.getByRole("button", { name: new RegExp(title) }),
  ).toBeVisible();
  await expect(
    page.locator(".toast-viewport").getByText("Sync paused", { exact: true }),
  ).toBeVisible();
  await context.setOffline(false);
  await expect(page.locator(".save-state")).toHaveText("All changes saved");
  await page.reload();
  await expect(
    page
      .getByRole("button")
      .filter({ has: page.locator(".card-title", { hasText: title }) }),
  ).toHaveCount(1);
});
test("Settings downloads a native backup and warns about queued changes", async ({
  page,
  context,
}) => {
  // A separate member account keeps the shared fixture accounts under the
  // per-account sign-in limit.
  await signIn(page, "test-user-sync");
  await navigate(page, "Settings");
  const name = page.getByLabel("Name", { exact: true });
  const original = await name.inputValue();
  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "Download backup" }).click();
  const file = await download;
  expect(file.suggestedFilename()).toMatch(
    /^tackle-studio[a-z0-9-]*-backup-\d{4}-\d{2}-\d{2}\.json$/,
  );
  const saved = JSON.parse(
    Buffer.concat(
      await Array.fromAsync(await file.createReadStream()),
    ).toString("utf8"),
  );
  expect(saved.teamspaces[0].name).toBe(original);
  expect(saved.projects).toHaveLength(3);
  expect(saved.issues.length).toBeGreaterThanOrEqual(10);
  await expect(page.getByText(/^Backup downloaded as/)).toBeVisible();

  const warning = page.getByText(
    "Changes still waiting to sync are not included in the backup.",
  );
  await expect(warning).not.toBeVisible();
  await context.setOffline(true);
  await name.fill("Studio offline");
  await page.getByRole("button", { name: "Save name" }).click();
  await expect(warning).toBeVisible();
  await expect(
    page.locator(".toast-viewport").getByText("Sync paused", { exact: true }),
  ).toBeVisible();
  await context.setOffline(false);
  await expect(page.locator(".save-state")).toHaveText("All changes saved");
  await expect(warning).not.toBeVisible();
  await name.fill(original);
  await page.getByRole("button", { name: "Save name" }).click();
  await expect(page.locator(".save-state")).toHaveText("All changes saved");
});
test.describe("project deletion", () => {
  // Route stubs must see the backup request, not a service worker fetch.
  test.use({ serviceWorkers: "block" });
  test("needs the typed name and a backup, then removes the project everywhere", async ({
    page,
    context,
  }, info) => {
    await signIn(page, "test-user-sync");
    const name = `Disposable ${info.project.name}`;
    await navigate(page, "Projects");
    await page
      .getByRole("button", { name: "New project", exact: true })
      .click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Name", { exact: true }).fill(name);
    await dialog
      .getByLabel("Issue prefix", { exact: true })
      .fill(info.project.name === "iphone" ? "DELM" : "DELD");
    await dialog
      .getByRole("button", { name: "Create project", exact: true })
      .click();
    await expect(dialog).not.toBeVisible();
    await expect(page.locator(".save-state")).toHaveText("All changes saved");

    // A second tab showing the project falls back after it is deleted.
    const other = await context.newPage();
    await other.goto("/");
    const projectButton = (tab: Page) =>
      tab
        .getByRole("navigation", { name: "Project views" })
        .getByRole("button", { name: new RegExp(`^${name} \\d+$`) });
    await expect(
      other.getByRole("button", { name: /Explore keyboard-first/ }),
    ).toBeVisible();
    const toggle = other.getByRole("button", { name: "Open navigation" });
    if (await toggle.isVisible()) await toggle.click();
    await projectButton(other).click();
    await expect(other.locator(".app-shell")).toBeVisible();

    const openDeletion = async () => {
      await navigate(page, "Settings");
      await page
        .getByRole("listitem")
        .filter({ hasText: name })
        .getByRole("button", { name: "Edit" })
        .click();
      await dialog.getByRole("button", { name: "Delete project" }).click();
    };
    const confirmation = dialog.getByLabel("Confirm project name");
    const remove = dialog.getByRole("button", { name: "Back up and delete" });
    await openDeletion();
    await expect(dialog.getByText(/Permanently delete/)).toContainText(
      "0 issues",
    );
    await confirmation.fill(name.toLowerCase());
    await expect(remove).toBeDisabled();
    await dialog.getByRole("button", { name: "Cancel deletion" }).click();
    await expect(confirmation).not.toBeVisible();

    await page.route("**/api/workspaces/*/backup", (route) =>
      route.fulfill({
        status: 503,
        contentType: "application/json",
        body: JSON.stringify({ error: "Backup storage is unavailable." }),
      }),
    );
    await dialog.getByRole("button", { name: "Delete project" }).click();
    await confirmation.fill(name);
    await remove.click();
    await expect(
      dialog.getByText("Backup storage is unavailable."),
    ).toBeVisible();
    await page.unroute("**/api/workspaces/*/backup");
    await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
    await page.reload();
    await expect(
      page.getByRole("button", { name: /Explore keyboard-first/ }),
    ).toBeVisible();
    await navigate(page, "Settings");
    await expect(
      page.getByRole("listitem").filter({ hasText: name }),
    ).toBeVisible();

    await page
      .getByRole("listitem")
      .filter({ hasText: name })
      .getByRole("button", { name: "Edit" })
      .click();
    await dialog.getByRole("button", { name: "Delete project" }).click();
    await confirmation.fill(name);
    const download = page.waitForEvent("download");
    await remove.click();
    const backup = JSON.parse(
      Buffer.concat(
        await Array.fromAsync(await (await download).createReadStream()),
      ).toString("utf8"),
    );
    expect(backup.projects.map((p: { name: string }) => p.name)).toContain(
      name,
    );
    await expect(dialog).not.toBeVisible();
    await expect(
      page.getByRole("listitem").filter({ hasText: name }),
    ).toHaveCount(0);

    await other.reload();
    await expect(
      other.getByRole("button", { name: /Explore keyboard-first/ }),
    ).toBeVisible();
    await expect(other.getByRole("button", { name, exact: true })).toHaveCount(
      0,
    );
    await other.close();
  });
});
test("only the owner can permanently delete a workspace, and every tab lets go", async ({
  page,
  context,
  baseURL,
}, info) => {
  await signIn(page, "test-user-sync");
  await navigate(page, "Settings");
  // The fixture workspace belongs to test-user: no action, and the API refuses.
  await expect(
    page.getByRole("heading", { name: "Workspace", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Delete workspace…" }),
  ).toHaveCount(0);
  const refused = await page.request.delete(`/api/workspaces/${id}`, {
    headers: { origin: new URL(baseURL!).origin },
    data: { confirmation: "Studio" },
  });
  expect(refused.status()).toBe(403);

  const name = `Doomed ${info.project.name}`;
  await page
    .getByRole("main")
    .getByRole("button", { name: "Create workspace", exact: true })
    .click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name", { exact: true }).fill(name);
  await dialog
    .getByRole("button", { name: "Create workspace", exact: true })
    .click();
  await expect(dialog).not.toBeVisible();
  await expect.poll(() => listedWorkspaces(page)).toContain(name);

  const other = await context.newPage();
  await other.goto("/");
  await expectCurrentWorkspace(other, name);

  await navigate(page, "Settings");
  await page.getByRole("button", { name: "Delete workspace…" }).click();
  const confirmation = page.getByLabel("Confirm workspace name");
  const remove = page.getByRole("button", {
    name: "Delete workspace",
    exact: true,
  });
  await expect(page.getByText(/creates no backup/)).toBeVisible();
  await confirmation.fill(name.toUpperCase());
  await expect(remove).toBeDisabled();
  await confirmation.fill(name);
  await remove.click();

  for (const tab of [page, other]) {
    await expectCurrentWorkspace(tab, /^Studio/);
    await expect.poll(() => listedWorkspaces(tab)).not.toContain(name);
  }
  const listed = await page.request.get("/api/workspaces");
  expect(
    ((await listed.json()) as { name: string }[]).map((w) => w.name),
  ).not.toContain(name);
  await other.reload();
  await expect(
    other.getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();
  await expect.poll(() => listedWorkspaces(other)).not.toContain(name);
  await other.close();
});
test("the owner removes a collaborator, whose open tab then loses access", async ({
  page,
  browser,
  baseURL,
}, info) => {
  await signIn(page, "test-user-sync");
  const name = `Shared ${info.project.name}`;
  await navigate(page, "Settings");
  await page
    .getByRole("main")
    .getByRole("button", { name: "Create workspace", exact: true })
    .click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name", { exact: true }).fill(name);
  await dialog
    .getByRole("button", { name: "Create workspace", exact: true })
    .click();
  await expect(dialog).not.toBeVisible();
  await navigate(page, "Settings");
  await page.getByLabel("Username", { exact: true }).fill("test-user-guest");
  await page.getByRole("button", { name: "Add collaborator" }).click();
  await expect(page.getByText("Collaborator added.")).toBeVisible();
  // The owner row never offers removal.
  await expect(
    page.getByRole("button", { name: "Remove test-user-sync" }),
  ).toHaveCount(0);

  // The collaborator opens the shared workspace in their own browser.
  const memberContext = await browser.newContext();
  const member = await memberContext.newPage();
  // The guest's only workspace is the new one, so it has no fixture issues.
  await member.goto("/");
  await member.getByLabel("Username", { exact: true }).fill("test-user-guest");
  await member
    .getByLabel("Password", { exact: true })
    .fill("test-password-only");
  await member.getByRole("button", { name: "Sign in", exact: true }).click();
  await expect(member.locator(".app-shell")).toBeVisible();
  const workspaceId = await page.evaluate(() =>
    localStorage.getItem("tackle:workspace:test-user-sync"),
  );
  await member.evaluate(
    (id) => localStorage.setItem("tackle:workspace:test-user-guest", id!),
    workspaceId,
  );
  await member.reload();
  await expectCurrentWorkspace(member, name);
  await navigate(member, "Settings");
  // A collaborator has no remove action, and the server refuses one.
  await expect(member.getByRole("button", { name: /^Remove / })).toHaveCount(0);
  const current = await (
    await member.request.get(`/api/workspaces/${workspaceId}`)
  ).json();
  const refused = await member.request.post(`/api/workspaces/${workspaceId}`, {
    headers: { origin: new URL(baseURL!).origin },
    data: {
      revision: current.revision,
      operation: { type: "removeMember", username: "test-user-sync" },
      requestId: crypto.randomUUID(),
    },
  });
  expect(refused.status()).toBe(403);

  await page.getByRole("button", { name: "Remove test-user-guest" }).click();
  await page
    .getByRole("button", { name: "Remove test-user-guest", exact: true })
    .last()
    .click();
  await expect(
    page.getByText("Removed test-user-guest from this workspace."),
  ).toBeVisible();
  await expect(page.locator(".access-row")).toHaveCount(0);

  await member.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect.poll(() => listedWorkspaces(member)).not.toContain(name);
  await memberContext.close();
});
test("account creation stays usable in short viewports and preserves auth feedback", async ({
  page,
}, info) => {
  if (info.project.name === "iphone")
    await page.setViewportSize({ width: 320, height: 320 });
  await page.goto("/");
  const username = page.getByLabel("Username", { exact: true });
  const password = page.getByLabel("Password", { exact: true });
  await expect(username).toBeEmpty();
  await expect(password).toBeEmpty();
  await expect(
    page.getByRole("button", { name: "Sign in", exact: true }),
  ).toBeDisabled();
  await password.fill("test-password-only");
  await page.getByRole("button", { name: "Show password" }).click();
  const create = page.getByRole("button", { name: "Create new user" });
  await create.scrollIntoViewIfNeeded();
  await expect(create).toBeInViewport();
  await create.click();
  await expect(
    page.getByRole("heading", { name: "Create your account" }),
  ).toBeVisible();
  await expect(password).toBeEmpty();
  await expect(password).toHaveAttribute("type", "password");
  await expect(password).toHaveAttribute("autocomplete", "new-password");

  await username.fill(
    info.project.name === "iphone" ? "test-user-mobile" : "test-user",
  );
  await password.fill("test-password-only");
  const submit = page.getByRole("button", {
    name: "Create account",
    exact: true,
  });
  await submit.click();
  await expect(
    page
      .getByRole("region", { name: "Create your account" })
      .getByRole("alert"),
  ).toContainText("already exists");
  await expect(password).toBeEmpty();

  await username.fill(`new-user-${info.project.name}`);
  await password.fill("test-password-only");
  await submit.click();
  await expect(
    page
      .getByRole("main")
      .getByRole("button", { name: "Create workspace", exact: true }),
  ).toBeVisible();
});
test("workspace screens keep navigation and content readable", async ({
  page,
  baseURL,
}, info) => {
  const phone = info.project.name === "iphone";
  if (phone)
    await page.addInitScript(() => {
      Object.defineProperty(navigator, "standalone", { value: true });
    });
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
  await expect(
    page.locator(".app-header").getByRole("button", {
      name: "New issue",
      exact: true,
    }),
  ).toHaveCount(0);
  if (phone) {
    const board = page.locator(".board");
    const column = board.locator(".board-column").first();
    const issues = column.locator(".group-issues");
    const add = column.getByRole("button", { name: "New issue", exact: true });
    const browserHeight = (await column.boundingBox())!.height;
    await board.evaluate((element) => {
      element.style.setProperty("--mobile-safe-area-bottom", "34px");
    });
    // Columns end above the home indicator, even in Home Screen apps that
    // report 100lvh taller than the layout viewport.
    await expect(board).toHaveCSS("padding-bottom", "34px");
    expect((await column.boundingBox())!.height).toBe(browserHeight - 28);
    await page.evaluate(() => {
      Object.defineProperty(window, "innerHeight", {
        configurable: true,
        value: 641,
      });
      const viewport = window.visualViewport!;
      Object.defineProperty(viewport, "height", {
        configurable: true,
        value: 641,
      });
      viewport.dispatchEvent(new Event("resize"));
    });
    await expect(board).toHaveCSS("padding-bottom", "34px");
    await page.screenshot({ path: "test-results/mobile-compact-board.png" });
    await issues.evaluate((element) => {
      element.scrollTop = element.scrollHeight;
    });
    await expect(add).toBeInViewport();
    const bounds = (await add.boundingBox())!;
    expect(bounds.y + bounds.height).toBeLessThanOrEqual(700 - 34);
    await add.click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toHaveAccessibleName("New issue");
    await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
    await board.evaluate((element) => {
      element.style.removeProperty("--mobile-safe-area-bottom");
    });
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
  await page.getByRole("button", { name: "Bluelight", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Bluelight", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");
  await page.screenshot({
    path: `test-results/${info.project.name}-refreshed-settings.png`,
  });
  await page.getByRole("button", { name: "Home Screen", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "Home Screen", exact: true }),
  ).toBeFocused();
  await expect(
    page.getByText(
      phone ? "Running as an installed app." : "Open Tackle in Safari and tap",
    ),
  ).toBeInViewport();
});

test("issue editor opens without a title caret and fits the title and footer", async ({
  page,
  baseURL,
}, info) => {
  const phone = info.project.name === "iphone";
  // Phones use the 22/28 mobile title; desktop keeps 24/30.
  const oneLine = phone ? "29px" : "31px";
  const twoLines = phone ? "57px" : "61px";
  await openFixtureWorkspace(page, baseURL!);
  if (phone) await page.setViewportSize({ width: 320, height: 700 });
  const issue = page.getByRole("button", { name: /Explore keyboard-first/ });
  await issue.focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog");
  const title = dialog.getByLabel("Issue title", { exact: true });
  const preview = dialog.getByRole("button", { name: "Preview", exact: true });
  await expect(dialog).toBeFocused();
  await expect(dialog).toHaveCSS("outline-style", "none");
  await expect(preview).toHaveAttribute("aria-pressed", "true");
  await expect(dialog.locator(".dialog-title-badge")).toHaveCSS(
    "outline-style",
    "none",
  );
  await expect(dialog.locator(".markdown")).toBeVisible();
  if (!phone) {
    await page.keyboard.press("Tab");
    const copyReference = dialog.getByRole("button", {
      name: "Copy issue reference",
    });
    await expect(copyReference).toBeFocused();
    await expect(copyReference).toHaveCSS("outline-style", "solid");
  }
  await title.fill("Short title");
  await expect(title).toBeFocused();
  await expect(title).toHaveCSS("height", oneLine);
  await expect(title).toHaveCSS("border-bottom-left-radius", "0px");
  await title.fill("First line\nSecond line");
  await expect(title).toHaveCSS("height", twoLines);
  if (phone) {
    await title.fill(
      "Make the number fallback safe without breaking seeded games",
    );
    expect((await title.boundingBox())!.height).toBeGreaterThan(29);
  }
  await title.fill("Short title");
  await expect(title).toHaveCSS("height", oneLine);
  await page.keyboard.press("Escape");
  await expect(issue).toBeFocused();

  await page
    .getByRole("button", { name: "New issue in Backlog", exact: true })
    .click();
  await expect(dialog).toHaveAccessibleName("New issue");
  await expect(dialog).toBeFocused();
  await expect(dialog).toHaveCSS("outline-style", "none");
  await expect(preview).toHaveAttribute("aria-pressed", "false");
  await expect(
    dialog.getByRole("textbox", { name: "Description" }),
  ).toBeVisible();
  await expect(title).toHaveCSS("height", oneLine);
  await page.screenshot({
    path: `test-results/${info.project.name}-issue-layout.png`,
  });
  if (phone) {
    const footer = dialog.locator(".dialog-footer");
    await footer.evaluate((element) =>
      element.style.setProperty("--mobile-safe-area-bottom", "34px"),
    );
    await expect(footer).toHaveCSS("padding-bottom", "34px");
    // Home Screen apps report 100lvh taller than the layout viewport even with
    // the keyboard closed; that must not eat the home-indicator padding.
    await page.evaluate(() => {
      const viewport = window.visualViewport!;
      Object.defineProperty(window, "innerHeight", {
        configurable: true,
        value: 641,
      });
      Object.defineProperties(viewport, {
        height: { configurable: true, value: 641 },
        offsetTop: { configurable: true, value: 0 },
      });
      viewport.dispatchEvent(new Event("resize"));
    });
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

  const longTitle = "Allow an active racer to rejoin after a disconnect";
  await title.fill(longTitle);
  const description = await openDescriptionWriter(dialog);
  const step =
    "Reconnect to a race from the same browser and verify that progress, timing, and position are restored.\n";
  await description.fill(
    `### Reproduction\n${step.repeat(22)}\n### Acceptance criteria\n- An expired session still receives the usual rejection.`,
  );
  expect((await description.boundingBox())!.height).toBeGreaterThan(500);
  await expect(description).toHaveCSS("overflow-y", "hidden");

  if (!phone) {
    const inspector = dialog.getByRole("heading", { name: "Properties" });
    await expect(inspector).toHaveCSS("font-size", "11.5px");
    await expect(
      dialog.locator(".issue-property > span:first-child").first(),
    ).toHaveCSS("font-size", "12px");
    const inspectorTop = (await inspector.boundingBox())!.y;
    await dialog.locator(".editor-document").evaluate((element) => {
      element.scrollTop = 250;
    });
    await expect(dialog.locator(".issue-header-title")).toHaveText(longTitle);
    await expect(
      dialog.getByRole("group", { name: "Markdown formatting" }),
    ).toBeInViewport();
    expect((await inspector.boundingBox())!.y).toBe(inspectorTop);
    const focus = dialog.getByRole("button", { name: "Focus", exact: true });
    const regularWidth = (await dialog.boundingBox())!.width;
    // Focus resizes with a short transition, staying centred throughout.
    const centred = async () => {
      const box = (await dialog.boundingBox())!;
      const viewport = page.viewportSize()!;
      return (
        Math.abs(box.x + box.width / 2 - viewport.width / 2) < 1 &&
        Math.abs(box.y + box.height / 2 - viewport.height / 2) < 1
      );
    };
    await focus.click();
    expect(await centred()).toBe(true);
    await expect
      .poll(async () => (await dialog.boundingBox())!.width)
      .toBeCloseTo(page.viewportSize()!.width * 0.96, 0);
    expect(await centred()).toBe(true);
    await expect(inspector).toBeVisible();
    await focus.click();
    await expect
      .poll(async () => (await dialog.boundingBox())!.width)
      .toBe(regularWidth);
    expect(await centred()).toBe(true);
  }

  await dialog.getByRole("button", { name: "Add sub-issue" }).click();
  const subtask = dialog.getByRole("textbox", {
    name: "Sub-issue 1",
    exact: true,
  });
  await expect(subtask).toBeFocused();
  const initialHeight = (await subtask.boundingBox())!.height;
  await subtask.fill(
    "Define the recovery window, how a racer proves ownership of a resume session, and what happens when the recovery window expires. Confirm that scoreboard and progress stay consistent.",
  );
  expect((await subtask.boundingBox())!.height).toBeGreaterThan(initialHeight);
  if (phone) {
    const row = dialog.locator(".subtask").first();
    const alignment = await row.evaluate((element) => {
      const title = element.querySelector("textarea")!;
      const style = getComputedStyle(title);
      const center = (selector: string) => {
        const { top, height } = element
          .querySelector(selector)!
          .getBoundingClientRect();
        return top + height / 2;
      };
      return {
        text:
          title.getBoundingClientRect().top +
          parseFloat(style.paddingTop) +
          parseFloat(style.lineHeight) / 2,
        checkbox: center('input[type="checkbox"]'),
        edit: center(".subtask-edit"),
        remove: center(".subtask-remove"),
      };
    });
    for (const center of [alignment.checkbox, alignment.edit, alignment.remove])
      expect(Math.abs(center - alignment.text)).toBeLessThanOrEqual(1);
    await row.screenshot({ path: "test-results/iphone-subtask-alignment.png" });
  }
  await expect(
    dialog.getByRole("button", { name: "Create issue", exact: true }),
  ).toBeInViewport();
  if (!phone) {
    await description.fill(
      "### Reproduction\nStart a two-player race, disconnect one racer while the other is still typing, and reopen the race from the same browser. Check whether the returning racer can resume from their previous position.\n\n### Acceptance criteria\n- A returning racer resumes from the same position, with progress and timing restored.\n- An expired session or a different profile receives the usual active-room rejection.",
    );
    await dialog
      .getByRole("combobox", { name: "Status" })
      .selectOption("InReview");
    const label = dialog.getByRole("combobox", { name: "Label" });
    await label.fill("Improvement");
    await label.blur();
    await dialog.locator(".editor-document").evaluate((element) => {
      element.scrollTop = 0;
    });
    await page.screenshot({
      path: "test-results/desktop-new-issue-wrapped-subtask.png",
    });
  }
});

test("clicking description preview focuses the Markdown source and preserves links", async ({
  page,
}, info) => {
  await signIn(page, "test-user-views");
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  const dialog = page.getByRole("dialog");
  const preview = dialog.locator(".markdown");
  const source = dialog.getByRole("textbox", { name: "Description" });
  const clickPreview = async (target: Locator) => {
    if (info.project.name === "iphone") await target.tap();
    else await target.click();
  };
  await clickPreview(preview);
  await expect(source).toBeFocused();
  const markdown = "Some **notes** and a [link](/preview-link).";
  await source.fill(markdown);
  await dialog.getByRole("button", { name: "Preview", exact: true }).click();

  await page
    .context()
    .route("**/preview-link", (route) =>
      route.fulfill({ body: "Link target" }),
    );
  const popup = page.waitForEvent("popup");
  await clickPreview(preview.getByRole("link", { name: "link", exact: true }));
  await (await popup).close();
  await expect(preview).toBeVisible();

  await clickPreview(preview.getByText("notes", { exact: true }));
  await expect(source).toBeFocused();
  await expect(source).toHaveValue(markdown);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  await expect(preview).toBeVisible();
  await expect(preview.getByText("notes", { exact: true })).toHaveCount(0);
});

test("issue modal copies the reference and updates Markdown and sub-issue progress in the draft", async ({
  page,
  baseURL,
}, info) => {
  await openFixtureWorkspace(page, baseURL!);
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  const dialog = page.getByRole("dialog", { name: "PLT-1" });
  await expect(dialog).toBeFocused();
  await page.screenshot({
    path: `test-results/${info.project.name}-redesigned-issue.png`,
  });

  await page.evaluate(() => {
    Object.defineProperty(navigator.clipboard, "writeText", {
      value: async (text: string) => {
        document.body.dataset.copiedText = text;
      },
    });
  });
  await dialog.getByRole("button", { name: "Copy issue reference" }).click();
  await expect(page.locator("body")).toHaveAttribute(
    "data-copied-text",
    "PLT-1",
  );

  const description = await openDescriptionWriter(dialog);
  await description.fill("Draft description");
  await dialog.getByRole("button", { name: "Task list" }).click();
  await expect(description).toHaveValue("Draft description\n- [ ] ");
  await expect(description).toBeFocused();
  await description.pressSequentially("Check layout");
  await expect(dialog.getByText("7 words, 36 characters")).toBeVisible();
  await dialog.getByRole("button", { name: "Preview", exact: true }).click();
  await expect(dialog.getByText("Check layout", { exact: true })).toBeVisible();

  const progress = dialog.getByRole("progressbar", {
    name: "Completed sub-issues",
  });
  await expect(progress).toHaveJSProperty("value", 1);
  await dialog.getByRole("checkbox", { name: "Complete sub-issue 2" }).check();
  await expect(progress).toHaveJSProperty("value", 2);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();

  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  await expect(progress).toHaveJSProperty("value", 1);
  await expect(dialog.locator(".markdown")).not.toContainText("Check layout");
});

test("Markdown checklist boxes align with wrapped text and preserve ordinary list markers", async ({
  page,
}, info) => {
  await signIn(page, "test-user-views");
  if (info.project.name === "iphone")
    await page.setViewportSize({ width: 320, height: 700 });
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  const dialog = page.getByRole("dialog");
  const description = await openDescriptionWriter(dialog);
  await description.fill(
    [
      "- [x] This checklist item wraps across multiple lines so every continuation can be compared with the start of the text. The checkbox sits beside the first line.",
      "  - [ ] Nested task",
      "- Ordinary bullet",
      "",
      "1. [ ] Unchecked task with a second paragraph",
      "",
      "   The second paragraph belongs to this task.",
      "2. Ordinary numbered item",
    ].join("\n"),
  );
  await dialog.getByRole("button", { name: "Preview", exact: true }).click();
  const preview = dialog.locator(".markdown");
  const boxes = preview.getByRole("checkbox");
  await expect(boxes).toHaveCount(3);
  await expect(boxes.first()).toBeChecked();
  for (const box of await boxes.all()) {
    await expect(box).toBeDisabled();
    await expect(box).toHaveCSS("width", "16px");
    await expect(box).toHaveCSS("height", "16px");
  }
  for (const item of await preview.locator(".task-list-item").all())
    await expect(item).toHaveCSS("list-style-type", "none");
  await expect(preview.getByText("Ordinary bullet", { exact: true })).toHaveCSS(
    "list-style-type",
    "disc",
  );
  await expect(
    preview.getByRole("listitem").filter({ hasText: "Ordinary numbered item" }),
  ).toHaveCSS("list-style-type", "decimal");

  const layout = await boxes.first().evaluate((box) => {
    const item = box.closest("li")!;
    const text = Array.from(box.parentNode!.childNodes).find((node) =>
      node.textContent?.includes("This checklist item"),
    )!;
    const range = document.createRange();
    range.selectNodeContents(text);
    const marker = box.getBoundingClientRect();
    return {
      markerRight: marker.right,
      markerCenterY: marker.top + marker.height / 2,
      firstLineCenterY:
        item.getBoundingClientRect().top +
        parseFloat(getComputedStyle(item).lineHeight) / 2,
      lineStarts: Array.from(range.getClientRects(), (rect) => rect.left),
    };
  });
  expect(layout.lineStarts.length).toBeGreaterThan(1);
  expect(layout.markerRight).toBeLessThan(layout.lineStarts[0]);
  expect(layout.markerCenterY).toBeCloseTo(layout.firstLineCenterY, 0);
  for (const start of layout.lineStarts)
    expect(start).toBeCloseTo(layout.lineStarts[0], 0);
  await page.screenshot({
    path: `test-results/${info.project.name}-markdown-checklist.png`,
  });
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
  const description = await openDescriptionWriter(page.getByRole("dialog"));
  await description.focus();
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
    await expect(dialog).toBeFocused();
    await page.screenshot({ path: "test-results/iphone-narrow-editor.png" });
  }
  await expect(
    dialog.getByRole("button", { name: "Properties", exact: true }),
  ).toHaveCount(0);
  const write = dialog.getByRole("button", { name: "Write", exact: true });
  const preview = dialog.getByRole("button", { name: "Preview", exact: true });
  await write.click();
  await expect(dialog.getByLabel("Description", { exact: true })).toHaveCSS(
    "font-size",
    "16px",
  );
  await expect(write).toHaveCSS("font-size", "14px");
  await expect(preview).toHaveCSS("font-size", "14px");
  await preview.click();
  await expect(preview).toHaveAttribute("aria-pressed", "true");
  await expect(preview).toHaveCSS("font-size", "14px");
  await expect(write).toHaveCSS("font-size", "14px");
  await expect(dialog.locator(".markdown p").first()).toHaveCSS(
    "font-size",
    "16px",
  );
  await expect(
    dialog.getByRole("textbox", { name: "Sub-issue 1", exact: true }),
  ).toHaveCSS("font-size", "16px");
  if (info.project.name === "iphone")
    await page.screenshot({
      path: "test-results/iphone-description-preview.png",
    });
  const properties = dialog.getByRole("heading", { name: "Properties" });
  await properties.scrollIntoViewIfNeeded();
  await expect(properties).toBeInViewport();
  await expect(properties).toHaveCSS("font-size", "15px");
  const propertyLabels = await dialog
    .locator(".issue-property > span:first-child, .issue-starred > span")
    .evaluateAll((elements) =>
      elements.map((element) => ({
        text: element.textContent?.trim(),
        fontSize: parseFloat(getComputedStyle(element).fontSize),
        height: element.getBoundingClientRect().height,
      })),
    );
  expect(propertyLabels.map(({ text }) => text)).toEqual([
    "Project",
    "Status",
    "Priority",
    "Assignee",
    "Label",
    "Estimate",
    "Cycle",
    "Starred",
  ]);
  for (const label of propertyLabels) {
    expect(label.fontSize, label.text).toBe(14);
    expect(label.height, label.text).toBeLessThan(label.fontSize * 2);
  }
  // Section headings share one size; Created moves under the title on phones.
  await expect(dialog.locator(".description-header")).toHaveCSS(
    "font-size",
    "15px",
  );
  await expect(dialog.getByRole("heading", { name: "Sub-issues" })).toHaveCSS(
    "font-size",
    "15px",
  );
  await expect(dialog.locator(".issue-created")).toHaveCSS("font-size", "13px");
  await expect(dialog.locator(".issue-date")).toBeHidden();
  const status = dialog.getByRole("combobox", { name: "Status" });
  await expect(status).toHaveCSS("font-size", "16px");
  await expect(status).toHaveCSS("min-height", "44px");
  expect(await body.evaluate((element) => element.scrollTop)).toBeGreaterThan(
    0,
  );
  await expect(
    dialog.getByRole("button", { name: "Save", exact: true }),
  ).toBeInViewport();
  await dialog
    .getByRole("button", { name: "Delete issue", exact: true })
    .click();
  const confirmation = dialog.getByLabel(/^Type PLT-\d+ to confirm$/);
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
  await openWorkspaceCreator(page);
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

test("phone fields avoid focus zoom and controls keep 44-pixel hit areas", async ({
  page,
  baseURL,
}, info) => {
  test.skip(info.project.name !== "iphone");
  const sizes = (selector: string) =>
    page.locator(selector).evaluateAll((elements) =>
      elements
        .filter((element) => element.getClientRects().length)
        .map((element) => {
          const { width, height } = element.getBoundingClientRect();
          const fontSize = parseFloat(getComputedStyle(element).fontSize);
          return {
            name: element.outerHTML.slice(0, 80),
            width,
            height,
            fontSize,
          };
        }),
    );
  const expectTargets = async (selector: string) => {
    const targets = await sizes(selector);
    expect(targets.length).toBeGreaterThan(0);
    for (const target of targets) {
      expect(target.width, target.name).toBeGreaterThanOrEqual(44);
      expect(target.height, target.name).toBeGreaterThanOrEqual(44);
    }
  };
  const expectNoZoom = async (selector: string) => {
    const fields = await sizes(selector);
    expect(fields.length).toBeGreaterThan(0);
    for (const field of fields)
      expect(field.fontSize, field.name).toBeGreaterThanOrEqual(16);
  };
  await openFixtureWorkspace(page, baseURL!);
  for (const viewport of [
    { width: 320, height: 568 },
    { width: 393, height: 659 },
  ]) {
    await page.setViewportSize(viewport);
    const filters = page.locator(".filter-toggle");
    if ((await filters.getAttribute("aria-expanded")) !== "true")
      await filters.click();
    await expectNoZoom(".toolbar-filters select, .search-field input");
    await expectTargets(
      ".view-controls .segmented button, .label-filters button, .toolbar-filters select, .search-field",
    );
    await page.getByRole("button", { name: "Open navigation" }).click();
    await expectTargets(".workspace-trigger");
    await workspaceSwitcher(page).click();
    await expectTargets(".workspace-choice, .workspace-create");
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Close navigation" }).last().click();

    await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
    const dialog = page.getByRole("dialog");
    await openDescriptionWriter(dialog);
    await expectNoZoom(
      ".dialog textarea, .dialog select, .dialog input:not([type='checkbox'])",
    );
    await expectTargets(".subtask-check");
    // The Starred row is the hit area; its switch keeps its drawn pill shape.
    await expectTargets(".issue-starred");
    const starred = (await dialog
      .locator(".issue-starred input")
      .boundingBox())!;
    expect([starred.width, starred.height]).toEqual([34, 20]);
    const toolbar = dialog.getByRole("group", { name: "Markdown formatting" });
    const { x, width } = (await toolbar.boundingBox())!;
    for (const button of await toolbar.getByRole("button").all()) {
      const bounds = (await button.boundingBox())!;
      expect(bounds.x).toBeGreaterThanOrEqual(x);
      expect(bounds.x + bounds.width).toBeLessThanOrEqual(x + width);
    }
    await dialog.locator(".editor-scroll").evaluate((element) => {
      element.scrollTop = element.scrollHeight;
    });
    await expect(dialog.locator(".issue-header-title")).toBeVisible();
    const project = dialog.locator(".issue-modal-project-name");
    expect(
      await project.evaluate(
        (element) => element.getBoundingClientRect().width,
      ),
    ).toBeGreaterThanOrEqual(40);
    await page.screenshot({
      path: `test-results/iphone-${viewport.width}-scrolled-editor.png`,
    });
    await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
    await expect(dialog).toBeHidden();
  }

  await page.setViewportSize({ width: 320, height: 568 });
  await navigate(page, "Settings");
  const tabs = page.getByRole("navigation", { name: "Settings sections" });
  const tops = await tabs
    .getByRole("button")
    .evaluateAll((buttons) =>
      buttons.map((button) => button.getBoundingClientRect().top),
    );
  expect(new Set(tops).size).toBe(1);
  await page.getByRole("button", { name: "Home Screen", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "Home Screen", exact: true }),
  ).toBeFocused();
  await expect(page.locator("html")).toHaveJSProperty(
    "scrollWidth",
    await page.locator("html").evaluate((element) => element.clientWidth),
  );

  await navigate(page, "Projects");
  await page
    .getByRole("button", { name: /New project/ })
    .first()
    .click();
  const heading = page.getByRole("heading", { name: "New project" });
  await expect(heading).toBeFocused();
  await expect(heading).toHaveCSS("outline-style", "solid");
  const accent = await page.evaluate(() => {
    const probe = document.createElement("i");
    probe.style.color = "var(--accent)";
    document.body.append(probe);
    const color = getComputedStyle(probe).color;
    probe.remove();
    return color;
  });
  await expect(heading).toHaveCSS("outline-color", accent);
});

test("revision conflicts keep the draft until the user reviews the current version", async ({
  page,
}) => {
  await signIn(page);
  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  const description = await openDescriptionWriter(page.getByRole("dialog"));
  await description.fill("Draft preserved through a conflict");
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
  await expect(page.getByRole("dialog").locator(".markdown")).toHaveText(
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

test("PWA recovers after reconnecting and waits for drafts before updating", async ({
  page,
  context,
}) => {
  await signIn(page);
  const manifest = await (
    await page.request.get("/manifest.webmanifest")
  ).json();
  expect(manifest.display).toBe("standalone");
  await expect(page.locator('link[rel="apple-touch-icon"]')).toHaveAttribute(
    "href",
    "/icons/apple-touch-icon.png",
  );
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
  const worker = await page.request.get("/sw.js");
  expect(worker.headers()["cache-control"]).toContain("no-cache");
  expect(await worker.text()).toMatch(/^const BUILD_ID = "[a-f0-9-]+";/);
  const toolbar = page.locator(".toolbar");
  const beforeOffline = await toolbar.boundingBox();
  expect(beforeOffline).not.toBeNull();
  await context.setOffline(true);
  const toasts = page.locator(".toast-viewport");
  await expect(
    toasts.getByText("You’re offline", { exact: true }),
  ).toBeVisible();
  await expect(toasts).toHaveCSS("position", "fixed");
  await expect(toasts).toBeInViewport();
  expect(await toolbar.boundingBox()).toEqual(beforeOffline);
  await page.reload();
  const offlineHeading = page.getByRole("heading", { name: "You’re offline" });
  await expect(offlineHeading).toBeVisible();
  await expect(offlineHeading).toHaveCSS("font-family", /^Plex,/);
  await expect(offlineHeading).toHaveCSS("font-weight", "600");
  expect(
    await page.evaluate(async () => {
      await document.fonts.ready;
      return Array.from(document.fonts)
        .filter((face) => face.family === "Plex" && face.status === "loaded")
        .map((face) => face.weight);
    }),
  ).toEqual(["400", "600"]);
  await expect(page.getByRole("link", { name: "Try again" })).toBeVisible();
  await context.setOffline(false);
  await expect(
    page.getByRole("button", { name: /Explore keyboard-first/ }),
  ).toBeVisible();

  await page.getByRole("button", { name: /Explore keyboard-first/ }).click();
  const draft = await openDescriptionWriter(page.getByRole("dialog"));
  await draft.fill("Draft while the PWA update waits");
  // Registering a new script URL exercises the real waiting worker lifecycle.
  await page.evaluate(async () => {
    await navigator.serviceWorker.register("/sw.js?update-test", {
      updateViaCache: "none",
    });
  });
  await expect(toasts.getByText("An update is ready")).toBeVisible();
  // While a draft is open the update waits, and says so.
  const update = toasts.getByRole("button", { name: "Update now" });
  await expect(update).toBeDisabled();
  await expect(toasts.getByText("Waiting for your draft")).toBeVisible();
  await expect(draft).toHaveValue("Draft while the PWA update waits");
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(update).toBeEnabled();
  await expect(toasts.getByRole("button", { name: "Later" })).toBeVisible();
  await toasts.locator(".update-notice").screenshot({
    path: `test-results/${test.info().project.name}-update-notice.png`,
  });
  const reloaded = page.waitForEvent("framenavigated", {
    predicate: (frame) => frame === page.mainFrame(),
  });
  await page.getByRole("button", { name: "Update now" }).click();
  await reloaded;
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
    const description = await openDescriptionWriter(page.getByRole("dialog"));
    await description.fill("Preserved while read-only");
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
    await expect(page.getByRole("dialog").locator(".markdown")).toHaveText(
      "Preserved while read-only",
    );
    await page.getByRole("button", { name: "Cancel", exact: true }).click();
    const toast = page.locator(".toast-viewport").getByRole("alert");
    await expect(toast).toContainText("Saved data needs attention");
    await expect(toast).toBeInViewport();
    await expect(
      toast.getByRole("button", { name: "Dismiss notice" }),
    ).toHaveCount(0);
    await toast.getByText("Details", { exact: true }).click();
    await expect(toast.getByText(diagnostic, { exact: false })).toBeVisible();
  });
});

test("workspace and project creation persist through reload", async ({
  page,
}, info) => {
  await signIn(page);
  // Reuses this sign-in; the login limit allows few per test account.
  if (info.project.name === "iphone") await checkCardMenu(page);
  const toggle = page.getByRole("button", { name: "Open navigation" });
  if (await toggle.isVisible()) await toggle.click();
  // The workspace menu works from the keyboard.
  const trigger = workspaceSwitcher(page);
  await trigger.focus();
  await page.keyboard.press("ArrowDown");
  const menu = page.getByRole("menu", { name: "Workspaces" });
  await expect(
    menu.getByRole("menuitemradio", { checked: true }),
  ).toBeFocused();
  await page.screenshot({
    path: `test-results/${info.project.name}-workspace-menu.png`,
    animations: "disabled",
  });
  // Escape closes only the menu, leaving the phone drawer open.
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await expect(trigger).toBeFocused();
  await expect(page.locator("#workspace-navigation")).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await expect(
    menu.getByRole("menuitem", { name: "Create workspace" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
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
  await chooseWorkspace(page, `Web verification ${info.project.name}`);
  if (await close.count()) await close.last().click();
  await navigate(page, "Projects");
  await expect(
    page.getByRole("button", { name: /Mobile project MOB/ }),
  ).toBeVisible();
});

test.describe("background synchronization", () => {
  test.use({ serviceWorkers: "block" });
  test("a delayed create leaves editing responsive and dependent writes sync in order", async ({
    page,
  }) => {
    await signIn(page, "test-user-sync");
    let release!: () => void;
    const blocked = new Promise<void>((resolve) => {
      release = resolve;
    });
    const requests: {
      revision: string;
      operation: { issue: { id?: string; title: string } };
    }[] = [];
    await page.route(`**/api/workspaces/${id}`, async (route) => {
      if (route.request().method() === "POST") {
        requests.push(route.request().postDataJSON());
        if (requests.length === 1) await blocked;
      }
      await route.continue();
    });
    const title = `Queued issue ${test.info().project.name} ${Date.now()}`;
    try {
      await page
        .getByRole("button", { name: "New issue in Backlog", exact: true })
        .click();
      await page.getByLabel("Issue title", { exact: true }).fill(title);
      await page
        .getByRole("button", { name: "Create issue", exact: true })
        .click();
      await expect(page.getByRole("dialog")).not.toBeVisible();
      await page.getByRole("button", { name: new RegExp(title) }).click();
      await page
        .getByLabel("Issue title", { exact: true })
        .fill(`${title} edited`);
      await page.getByRole("button", { name: "Save", exact: true }).click();
      await expect(page.getByRole("dialog")).not.toBeVisible();
      await expect(
        page.getByRole("button", { name: new RegExp(`${title} edited`) }),
      ).toBeVisible();
      await expect.poll(() => requests.length).toBe(1);
      release();
      await expect(page.locator(".save-state")).toHaveText("All changes saved");
      expect(requests.map((request) => request.operation.issue.title)).toEqual([
        title,
        `${title} edited`,
      ]);
      expect(requests[1].operation.issue.id).toMatch(/^\d+$/);
      expect(requests[1].revision).not.toEqual(requests[0].revision);
      await page.reload();
      await expect(
        page.getByRole("button", { name: new RegExp(`${title} edited`) }),
      ).toHaveCount(1);
    } finally {
      release();
    }
  });

  test("a warm reload stays editable and a failed save survives another reload", async ({
    page,
  }) => {
    const path = "**/api/workspaces/0123456789abcdef01234567";
    const stale = { ...restore(id, nativeRecords()), loadVersion: "initial" };
    await page.route("**/api/workspaces?session=1", (route) =>
      route.fulfill({
        json: { username: "test-user", workspaces: [{ id, name: stale.name }] },
      }),
    );
    await page.route(path, (route) => route.fulfill({ json: stale }));
    await page.goto("/");
    await expect(
      page.getByRole("button", { name: /Explore keyboard-first/ }),
    ).toBeVisible();
    let releaseRead!: () => void, releaseWrite!: () => void;
    const reading = new Promise<void>((done) => {
      releaseRead = done;
    });
    const writing = new Promise<void>((done) => {
      releaseWrite = done;
    });
    const requestIds: string[] = [];
    await page.route(path, async (route) => {
      if (route.request().method() === "GET") {
        await reading;
        await route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify(stale),
        });
      } else {
        requestIds.push(route.request().postDataJSON().requestId);
        await writing;
        await route.fulfill({
          status: 503,
          contentType: "application/json",
          body: JSON.stringify({ error: "Delayed save failed" }),
        });
      }
    });
    try {
      await page.reload({ waitUntil: "domcontentloaded" });
      const original = page.getByRole("button", {
        name: /Explore keyboard-first/,
      });
      await original.click();
      await page
        .getByLabel("Issue title", { exact: true })
        .fill("Pending confirmation");
      await page.getByRole("button", { name: "Save", exact: true }).click();
      await expect(
        page.getByRole("button", { name: /Pending confirmation/ }),
      ).toBeVisible();
      await expect(page.getByRole("dialog")).not.toBeVisible();
      const response = page.waitForResponse(
        (r) =>
          r.request().method() === "GET" &&
          r.url().endsWith("/0123456789abcdef01234567"),
      );
      releaseRead();
      await response;
      await expect(
        page.getByRole("button", { name: /Pending confirmation/ }),
      ).toBeVisible();
      releaseWrite();
      await expect(
        page.getByRole("button", { name: /Pending confirmation/ }),
      ).toBeVisible();
      await expect(
        page.locator(".toast-viewport").getByRole("alert"),
      ).toContainText("Delayed save failed");
      await page.reload({ waitUntil: "domcontentloaded" });
      await expect(
        page.getByRole("button", { name: /Pending confirmation/ }),
      ).toBeVisible();
      await expect.poll(() => requestIds.length).toBe(2);
      expect(requestIds[0]).toBe(requestIds[1]);
    } finally {
      releaseRead();
      releaseWrite();
    }
  });
});
