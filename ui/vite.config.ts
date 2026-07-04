import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  server: {
    host: "127.0.0.1",
    port: 5173,
  },
  test: {
    setupFiles: ["./src/test-setup.ts"],
    // law/ holds Playwright specs (the law gate, run via `npm run law`), not
    // vitest unit tests — vitest's default glob would otherwise pick them up
    // and fail ("test() did not expect to be called here").
    include: ["src/**/*.{test,spec}.{ts,tsx}"],
  },
});
