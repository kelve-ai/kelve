// Settings (board Settings): reading, how text and code look; your agent's
// hook, and kelve starting it for comparisons; and privacy.

import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test } from '@playwright/test'
import { signIn, world } from '../world'

test('a browser that isn’t signed in is told how to open kelve', async ({ page }) => {
  await page.goto('/')
  await expect(page.getByText('kelve open')).toBeVisible()
})

test('reading: text size and code colours change how code is drawn', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/settings/reading')
  const reading = page.getByRole('region', { name: 'Reading' })
  await reading.getByRole('group', { name: 'Text size' }).getByRole('button', { name: 'Large' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-code', 'large')
  await reading.getByRole('group', { name: 'Code colours' }).getByRole('button', { name: 'None' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-highlighting', 'none')
  await reading.getByRole('group', { name: 'Text size' }).getByRole('button', { name: 'Medium' }).click()
  await reading.getByRole('group', { name: 'Code colours' }).getByRole('button', { name: 'Full' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-highlighting', 'full')
})

test('reading: how text and code look, and nothing left of ideas you know', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/settings/reading')
  const reading = page.getByRole('region', { name: 'Reading' })
  await expect(reading.getByRole('group', { name: 'Text size' })).toBeVisible()
  await expect(reading).not.toContainText('Ideas you know')
  expect((await page.request.get('/api/known')).ok()).toBe(false)
})

test('the hook goes into Claude Code’s settings only when you turn it on', async ({ page }) => {
  await signIn(page)
  const file = join(world().claudeDir, 'settings.json')
  const set = (on: boolean) => page.evaluate((on) => fetch('/api/settings', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ hook: on }) }).then((r) => r.json()), on)
  expect((await set(true)).hook).toBe(true)
  expect(readFileSync(file, 'utf8')).toContain('kelve moment')
  expect((await set(false)).hook).toBe(false)
  expect(readFileSync(file, 'utf8')).not.toContain('kelve moment')
})

test('agents: those connected, and kelve starting yours for comparisons, never for checks of skills', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/settings/agent')
  const agents = page.getByRole('region', { name: 'Agents' })
  await expect(agents.getByRole('switch', { name: 'Let kelve start your agent for comparisons' })).toBeVisible()
  await expect(agents).toContainText('comparison')
  for (const gone of ['skill', 'jobs session', '/kelve-jobs', 'A question when your agent hands work over']) {
    await expect(agents).not.toContainText(gone)
  }
})

test('privacy says who gets what, and there are no counts to share', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/settings/privacy')
  const privacy = page.getByRole('region', { name: 'Privacy' })
  await expect(privacy).toContainText('No one else gets anything.')
  await expect(privacy).not.toContainText('kelve.ai')
  await expect(privacy.getByRole('switch', { name: 'Share anonymous counts' })).toHaveCount(0)
})
