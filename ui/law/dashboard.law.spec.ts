import { readFile } from "node:fs/promises";
import { test, expect, type Page } from "@playwright/test";
// vendored from @misty-step/aesthetic v2.17.1 — see vendor/aesthetic-law/README.md
// for why this is a vendored copy rather than a package import.
import {
  assertLaw,
  checkFontSize,
  checkRadius,
  collectConsoleErrors,
} from "./vendor/aesthetic-law/index.js";

/* the law gate (015), wired against curb's own served dashboard — the same
   invariants a consumer of '@misty-step/aesthetic/law' gets, proven on the
   real UI instead of eyeballed per PR. API responses are mocked from the
   same fixtures scripts/smoke-dashboard.mjs uses, so the dashboard renders
   its real populated state (agent table, meters, alerts) rather than an
   empty shell. */

const REPO_ROOT = new URL("../../", import.meta.url);

async function readJson(relativePath: string) {
  return JSON.parse(await readFile(new URL(relativePath, REPO_ROOT), "utf8"));
}

async function routeApi(page: Page) {
  const snapshot = await readJson("contracts/api/snapshot.json");
  const session = await readJson("contracts/api/session.json");
  const turns = await readJson("contracts/api/turns.json");

  // one session over its kill line, so the confirm-stop dialog is reachable
  const stoppableSession = {
    ...session,
    can_acknowledge: false,
    can_stop: true,
    explanation: "Over your kill line - stopping after the grace period.",
  };
  const stoppableSnapshot = {
    ...snapshot,
    sessions: snapshot.sessions.map((s: Record<string, unknown>, i: number) =>
      i === 0 ? stoppableSession : s,
    ),
  };

  const routes: Record<string, unknown> = {
    "/v1/snapshot": stoppableSnapshot,
    "/v1/config": await readJson("contracts/api/config.json"),
    "/v1/notifications/health": {
      enabled: true,
      available: true,
      status: "ready",
      message: "ready",
    },
    "/v1/onboarding": await readJson("contracts/api/onboarding.json"),
    "/v1/ready": await readJson("contracts/api/ready.json"),
    "/v1/service/rescan": stoppableSnapshot,
    "/v1/alerts": [],
  };

  await page.route("**/v1/**", async (route) => {
    const url = new URL(route.request().url());
    if (/^\/v1\/sessions\/[^/]+\/turns$/.test(url.pathname)) {
      await route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify(turns),
      });
      return;
    }
    if (/^\/v1\/sessions\/[^/]+$/.test(url.pathname)) {
      await route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify(stoppableSession),
      });
      return;
    }
    const payload = routes[url.pathname];
    if (payload === undefined) {
      await route.fulfill({
        status: 404,
        contentType: "application/json",
        body: JSON.stringify({ error: "unhandled law-gate route" }),
      });
      return;
    }
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify(payload),
    });
  });
}

const MODES = ["light", "dark"] as const;

for (const mode of MODES) {
  test(`dashboard compact · ${mode} · the law holds`, async ({ page }) => {
    const errors = collectConsoleErrors(page);
    await page.addInitScript((m) => localStorage.setItem("ae-mode", m), mode);
    await routeApi(page);
    await page.goto("/");
    await page.waitForLoadState("networkidle");
    await assertLaw(page, { consoleErrors: errors });
  });

  test(`dashboard expanded (limits & mode drawer) · ${mode} · the law holds`, async ({
    page,
  }) => {
    const errors = collectConsoleErrors(page);
    await page.addInitScript((m) => localStorage.setItem("ae-mode", m), mode);
    await routeApi(page);
    await page.goto("/");
    await page.waitForLoadState("networkidle");
    await page.getByRole("button", { name: "Expand for limits and detail" }).click();
    await assertLaw(page, { consoleErrors: errors });
  });

  test(`dashboard confirm-stop dialog · ${mode} · the law holds`, async ({
    page,
  }) => {
    const errors = collectConsoleErrors(page);
    await page.addInitScript((m) => localStorage.setItem("ae-mode", m), mode);
    await routeApi(page);
    await page.goto("/");
    await page.waitForLoadState("networkidle");
    await page.getByRole("button", { name: "Expand for limits and detail" }).click();
    await page.getByText("repo", { exact: false }).first().click();
    await page.getByText("Stop now", { exact: false }).first().click();
    await assertLaw(page, { consoleErrors: errors });
  });
}

test("the gate catches a planted off-law element (not theater)", async ({
  page,
}) => {
  // proves the wiring actually fails on a violation rather than silently
  // passing everything — mirrors aesthetic's own law.spec.ts self-test.
  await routeApi(page);
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  expect((await checkRadius(page)).pass).toBe(true);
  expect((await checkFontSize(page)).pass).toBe(true);

  await page.evaluate(() => {
    const bad = document.createElement("button");
    bad.textContent = "off-law";
    bad.style.borderRadius = "9px";
    bad.style.fontSize = "20px";
    document.body.appendChild(bad);
  });

  expect((await checkRadius(page)).pass).toBe(false);
  expect((await checkFontSize(page)).pass).toBe(false);
});
