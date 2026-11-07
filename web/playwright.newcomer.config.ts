// Someone new to kelve, installing it from kelve.ai and getting their first
// debrief (e2e/newcomer). Not part of `bun run e2e`: it installs a release,
// so it runs every week and by hand (.github/workflows/newcomer.yml), or
// against this checkout with `bun dev/kelve.ts newcomer --check`.

import { defineConfig, devices } from '@playwright/test'

export default defineConfig({
  testDir: 'e2e/newcomer',
  workers: 1,
  timeout: 5 * 60_000,
  expect: { timeout: 15_000 },
  reporter: process.env.CI ? [['list'], ['html', { open: 'never', outputFolder: 'newcomer-report' }]] : [['list']],
  use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 }, trace: 'retain-on-failure', screenshot: 'only-on-failure' },
})
