// How the moves are timed: every frame of move A presented on time, from
// the display compositor's own record (e2e/timing). Frames depend on how
// busy the machine is, so these run by themselves, one at a time, in
// Chromium on this machine, and never beside the screenshot tests:
//   bun run timing

import { defineConfig, devices } from '@playwright/test'

const port = Number(process.env.TIMING_PORT ?? 4641)

export default defineConfig({
  testDir: 'e2e/timing',
  fullyParallel: false,
  workers: 1,
  timeout: 60_000,
  reporter: [['list']],
  use: { baseURL: `http://127.0.0.1:${port}` },
  webServer: { command: 'node e2e/looks/serve.mjs', url: `http://127.0.0.1:${port}/`, env: { LOOKS_PORT: String(port) }, reuseExistingServer: !process.env.CI },
  projects: [{ name: 'desktop', use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } } }],
})
