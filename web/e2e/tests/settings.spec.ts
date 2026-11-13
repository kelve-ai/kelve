// Settings (board Settings): the agents connected, how kelve looks, and
// privacy.

import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test } from '@playwright/test'
import { signIn, world } from '../world'

test('a browser that isn’t signed in is told how to open kelve', async ({ page }) => {
  await page.goto('/')
  await expect(page.getByText('kelve open')).toBeVisible()
})

test('appearance: light, dark or as your system has it, kept as chosen', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/settings/appearance')
  const appearance = page.getByRole('region', { name: 'Appearance' })
  await appearance.getByRole('group', { name: 'Theme' }).getByRole('button', { name: 'Dark' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await appearance.getByRole('group', { name: 'Theme' }).getByRole('button', { name: 'Your system’s' }).click()
  for (const gone of ['Text size', 'Code colours']) await expect(appearance).not.toContainText(gone)
  expect((await page.request.get('/api/settings')).ok()).toBe(false)
})

test('agents: those connected, and disconnecting one takes kelve’s hook out of its settings', async ({ page }) => {
  await signIn(page)
  const w = world()
  const file = join(w.claudeDir, 'settings.json')
  mkdirSync(w.claudeDir, { recursive: true })
  writeFileSync(file, JSON.stringify({ model: 'opus' }))
  // kelve's hook, as `kelve setup` puts it in, run by an agent: Claude Code
  // itself isn't on its PATH, so it's never connected, or started.
  execFileSync(w.kelve, ['setup', '--agent', 'claude'], {
    env: {
      PATH: '/usr/bin:/bin',
      HOME: join(w.claudeDir, '..', 'home'),
      KELVE_URL: w.base,
      KELVE_BIND: `127.0.0.1:${new URL(w.base).port}`,
      KELVE_SECRET_FILE: w.secretFile,
      KELVE_DATA: w.dataDir,
      KELVE_CLAUDE_DIR: w.claudeDir,
      KELVE_AGENTS_HOME: join(w.claudeDir, '..', 'home'),
      KELVE_BROWSER: 'false',
      NO_COLOR: '1',
    },
    stdio: 'ignore',
  })
  await page.goto('/#/settings/agent')
  const agents = page.getByRole('region', { name: 'Agents' })
  await expect(agents).toContainText('Claude Code')
  for (const gone of ['comparison', 'skill', 'jobs session', '/kelve-jobs', 'hands work over']) {
    await expect(agents).not.toContainText(gone)
  }
  await agents.getByRole('button', { name: 'Disconnect Claude Code' }).click()
  await expect(agents).toContainText('No agent is connected')
  expect(JSON.parse(readFileSync(file, 'utf8'))).toEqual({ model: 'opus' })
})

test('privacy says who gets what, and there are no counts to share', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/settings/privacy')
  const privacy = page.getByRole('region', { name: 'Privacy' })
  await expect(privacy).toContainText('No one else gets anything.')
  await expect(privacy).not.toContainText('kelve.ai')
  await expect(privacy.getByRole('switch', { name: 'Share anonymous counts' })).toHaveCount(0)
})
