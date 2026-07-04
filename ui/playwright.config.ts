import { defineConfig } from "@playwright/test";

// The law gate (015): proves @misty-step/aesthetic's render-time invariants
// hold on curb's own served dashboard, not just eyeballed per PR. Separate
// testDir from vitest's src/**/*.test.tsx — this suite drives a real browser
// against a real dev server, vitest does not.
export default defineConfig({
  testDir: "./law",
  timeout: 30_000,
  webServer: {
    command: "npm run dev -- --port 4173 --strictPort",
    url: "http://127.0.0.1:4173",
    reuseExistingServer: !process.env.CI,
    timeout: 30_000,
  },
  use: {
    baseURL: "http://127.0.0.1:4173",
  },
});
