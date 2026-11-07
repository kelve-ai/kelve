// Showing something again: kelve opens a new tab, which is what brings the
// browser to the front with it shown, and a kelve tab already showing the
// same thing gives it its place, where you were in it, and closes. A tab
// you've moved around in can't close itself: it says it's open in a newer tab.

import { expect, test, type Page } from '@playwright/test'
import { me, newLink, openFile, repo, shown, signIn, world } from '../world'

/** The agent shows something, as its `open` tool does: what's open, and the link kelve gave the person. */
async function show(what: Record<string, unknown>) {
  const w = world()
  const agent = me(w)
  await agent.hello()
  const before = shown(w.logFile).length
  const opened = await agent.open(what)
  return { id: opened.id, link: await newLink(w.logFile, before) }
}

/**
 * A new tab on a link, as the person's browser opens one for kelve: the
 * link is its first page, where a test's new page has a blank one before it.
 */
async function newTab(page: Page, link: string) {
  const tab = await page.context().newPage()
  await tab.evaluate((to) => location.replace(to), link)
  await tab.waitForURL(/#\/o\/\d+/)
  return tab
}

test('work handed over goes to the kelve tab you have, with no new tab', async ({ page, context }) => {
  await signIn(page)
  await page.goto('/#/skills')
  await expect(page.getByRole('link', { name: 'Skills' })).toBeVisible()
  // A tab says it's there as it listens.
  await page.waitForTimeout(500)
  const agent = me(world())
  await agent.hello()
  const before = context.pages().length
  const opened = await agent.open({ what: 'worktree', base: 'main', path: repo(), title: 'A piece of work', said: 'It does the thing.' })
  await expect(page).toHaveURL(new RegExp(`#/(o/${opened.id}|debrief/|change/|handover/)`))
  expect(context.pages()).toHaveLength(before)
})

test('a tab opened since work was handed over stays on what it opened', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/skills')
  await page.waitForTimeout(500)
  const agent = me(world())
  await agent.hello()
  // Nobody's looking: it waits for the tab they have.
  await page.evaluate(() => navigator.sendBeacon('/api/tabs/here'))
  await agent.open({ what: 'worktree', base: 'main', path: repo(), title: 'Work nobody saw', said: 'It does a third thing.' })
  await page.waitForURL(/#\/(o|debrief|change|handover)\//)
  const later = await page.context().newPage()
  await later.goto(page.url().replace(/#.*/, '#/skills'))
  await later.waitForTimeout(800)
  await expect(later).toHaveURL(/#\/skills$/)
  await later.close()
})

test('work handed over leaves a tab alone while you are writing in it', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/skills/new')
  const box = page.getByRole('textbox').first()
  await box.fill('Half a thought')
  await page.waitForTimeout(500)
  const agent = me(world())
  await agent.hello()
  await agent.open({ what: 'worktree', base: 'main', path: repo(), title: 'Another piece of work', said: 'It does another thing.' })
  await page.waitForTimeout(800)
  await expect(page).toHaveURL(/#\/skills\/new/)
  await expect(box).toHaveValue('Half a thought')
})

const RETRIES = { what: 'folder', title: 'Retries that back off', said: 'Each retry now waits twice as long as the last.' }

test('showing again what a tab shows takes its place, where you were in it, and the old tab closes', async ({ page }) => {
  await signIn(page)
  const root = repo()
  const first = await show({ ...RETRIES, path: root })
  const old = await newTab(page, first.link)
  await expect(old.locator('.reader .title')).toBeVisible()
  // Where you were in it: a file, there from the start, so the tab has been nowhere else.
  await old.evaluate((id) => location.replace(`#/o/${id}?f=src%2Fretry.rs`), first.id)
  await expect(old.locator('.fv-name')).toContainText('src/retry.rs')

  const again = await show({ ...RETRIES, path: root, said: 'Each retry now waits a little at random too.' })
  expect(again.id, 'the same thing, brought up to date').toBe(first.id)
  const closed = old.waitForEvent('close')
  const fresh = await newTab(page, again.link)
  await closed
  await expect(fresh.locator('.fv-name')).toContainText('src/retry.rs')
  expect(new URL(fresh.url()).hash).toBe(`#/o/${first.id}?f=src%2Fretry.rs`)
  // A kelve tab on something else stays as it was.
  expect(page.isClosed()).toBe(false)
  await expect(page.getByText('This is open in a newer tab.')).toHaveCount(0)
})

test('a tab you moved around in says it’s open in a newer tab, and shows it here again if you ask', async ({ page }) => {
  await signIn(page)
  const root = repo()
  const first = await show({ ...RETRIES, path: root })
  await page.goto(first.link)
  await expect(page.locator('.reader .title')).toBeVisible()
  await openFile(page, 'src/retry.rs')

  const again = await show({ ...RETRIES, path: root, said: 'Each retry now waits a little at random too.' })
  const fresh = await newTab(page, again.link)
  await expect(fresh.locator('.fv-name')).toContainText('src/retry.rs')
  await expect(page.getByRole('heading', { level: 1, name: 'This is open in a newer tab.' })).toBeVisible()
  await expect(page.getByText('kelve showed it again there, up to date. You can close this tab.')).toBeVisible()

  await page.getByRole('button', { name: 'Show it here instead' }).click()
  await expect(page.locator('.fv-name')).toContainText('src/retry.rs')
})

test('work handed over while you meet your agent waits for home, and keeps the name you typed', async ({ page }) => {
  await signIn(page, undefined, { new: true })
  await page.goto('/#/welcome')
  await expect(page.getByRole('heading', { level: 1, name: 'Meet your agent' })).toBeVisible()
  await page.getByLabel('Give it a name, if you like').fill('Pip')
  // A look picked: the name's field no longer has the focus.
  await page.getByRole('radio', { name: 'Mint' }).click()
  await page.waitForTimeout(500)
  const agent = me(world())
  await agent.hello()
  const opened = await agent.open({ what: 'worktree', base: 'main', path: repo(), title: 'Work while meeting', said: 'It does a fourth thing.' })
  await page.waitForTimeout(800)
  await expect(page).toHaveURL(/#\/welcome$/)
  await expect(page.getByLabel('Give it a name, if you like')).toHaveValue('Pip')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page.getByRole('heading', { level: 1, name: /What should your agent get better at (first|next)\?/ })).toBeVisible()
  await page.getByRole('link', { name: 'Ask me after its first piece of work' }).click()
  const toast = page.getByRole('status').filter({ hasText: 'Your agent handed work over while you were meeting it.' })
  await expect(toast).toBeVisible()
  await toast.getByRole('button', { name: 'See it' }).click()
  await expect(page).toHaveURL(new RegExp(`#/(o/${opened.id}|debrief/|change/|handover/)`))
})
