import { defineConfig } from "@playwright/test";

// The robot player: Tilde as a player has it, in a real browser over a real
// tilde-server. `npm run test:browser`, once `npm run build` and
// `cargo build -p tilde-server` have made both. See "Tests and CI" in
// docs/ARCHITECTURE.md.
export default defineConfig({
  testDir: ".",
  outputDir: "../../target/browser-tests",
  globalSetup: "./setup.ts",
  // each test has a server and progress of its own
  fullyParallel: true,
  workers: 4,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  reporter: process.env.CI ? [["github"], ["list"]] : [["list"]],
  forbidOnly: !!process.env.CI,
  // a slow machine is no reason for a red cross; the report calls it flaky
  retries: process.env.CI ? 1 : 0,
  use: {
    actionTimeout: 10_000,
    screenshot: "only-on-failure",
    // a microphone that hears a beep, and nobody who has to allow it
    permissions: ["microphone"],
    launchOptions: { args: ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream"] },
  },
});
