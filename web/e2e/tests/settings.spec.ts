// Settings (board Settings): the account, the agents connected, and how
// kelve looks. kelve's model has its own (model.spec.ts).

import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test } from '@playwright/test'
import { signIn, world } from '../world'

test('a browser that isn’t signed in is told how to open kelve', async ({ page }) => {
  await page.goto('/')
  await expect(page.getByText('This browser isn’t signed in to kelve.')).toBeVisible()
  await expect(page.locator('main .mono')).toHaveText('kelve')
})

test('appearance: light, dark or as the computer is, kept as chosen', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/settings/appearance')
  const appearance = page.getByRole('region', { name: 'Appearance' })
  await appearance.getByRole('group', { name: 'Colours' }).getByRole('button', { name: 'Dark' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await appearance.getByRole('group', { name: 'Colours' }).getByRole('button', { name: 'As the computer is' }).click()
  await expect(page.locator('html')).not.toHaveAttribute('data-theme', /./)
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
  await page.goto('/#/settings/agents')
  const agents = page.getByRole('region', { name: 'Agents' })
  await expect(agents).toContainText('Claude Code')
  for (const gone of ['comparison', 'skill', 'jobs session', '/kelve-jobs', 'hands work over']) {
    await expect(agents).not.toContainText(gone)
  }
  await agents.getByRole('button', { name: 'Disconnect Claude Code' }).click()
  await expect(agents).toContainText('No agent is connected')
  expect(JSON.parse(readFileSync(file, 'utf8'))).toEqual({ model: 'opus' })
})

test('account: signing in continues in the browser, and says what’s saved and what’s never sent', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/settings/account')
  const account = page.getByRole('region', { name: 'Account' })
  await expect(account).toContainText('Never sent: your sessions, the log or your files.')
  await expect(account).toContainText('Not signed in')
  await account.getByRole('button', { name: 'Sign in' }).click()
  await expect(account).toContainText('Continue in your browser')
  // The browser has it for a moment, then it's done.
  await expect(account).toContainText('Signed in to kelve', { timeout: 6_000 })
  await account.getByRole('button', { name: 'Sign out' }).click()
  await expect(account).toContainText('Not signed in')
  // Deleting everything asks first, and can be called off.
  await account.getByRole('button', { name: 'Delete', exact: true }).click()
  await expect(account).toContainText('It can’t be undone.')
  await account.getByRole('button', { name: 'Keep it' }).click()
  await expect(account.getByRole('button', { name: 'Delete', exact: true })).toBeVisible()
})

test('about: this kelve, its docs and source, and the tour again', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/settings/about')
  const about = page.getByRole('region', { name: 'About' })
  await expect(about.getByRole('link', { name: 'kelve.ai/docs' })).toHaveAttribute('href', 'https://kelve.ai/docs/')
  await expect(about.getByRole('link', { name: 'github.com/kelve-ai/kelve' })).toBeVisible()
  await about.getByRole('link', { name: 'Show it again' }).click()
  await expect(page).toHaveURL(/#\/tour$/)
  await expect(page.locator('.tl.on')).toContainText('Standard agents')
})
