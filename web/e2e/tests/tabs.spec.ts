// Work handed over with a debrief goes to the kelve tab you used last, with
// no new tab, unless you're in the middle of something there.

import { expect, test } from '@playwright/test'
import { me, repo, signIn, world } from '../world'

test('work handed over goes to the kelve tab you have, with no new tab', async ({ page, context }) => {
  await signIn(page)
  await page.goto('/#/skills')
  await expect(page.getByRole('link', { name: 'Skills' })).toBeVisible()
  // A tab says it's there as it listens.
  await page.waitForTimeout(500)
  const agent = me(world())
  await agent.hello()
  const before = context.pages().length
  const opened = await agent.open({ what: 'worktree', base: 'main', path: repo(), title: 'A piece of work', said: 'It does the thing.', debrief: true })
  await expect(page).toHaveURL(new RegExp(`#/(o/${opened.id}|q/|debrief/|change/|handover/)`))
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
  await agent.open({ what: 'worktree', base: 'main', path: repo(), title: 'Work nobody saw', said: 'It does a third thing.', debrief: true })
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
  await agent.open({ what: 'worktree', base: 'main', path: repo(), title: 'Another piece of work', said: 'It does another thing.', debrief: true })
  await page.waitForTimeout(800)
  await expect(page).toHaveURL(/#\/skills\/new/)
  await expect(box).toHaveValue('Half a thought')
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
  const opened = await agent.open({ what: 'worktree', base: 'main', path: repo(), title: 'Work while meeting', said: 'It does a fourth thing.', debrief: true })
  await page.waitForTimeout(800)
  await expect(page).toHaveURL(/#\/welcome$/)
  await expect(page.getByLabel('Give it a name, if you like')).toHaveValue('Pip')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page.getByRole('heading', { level: 1, name: /What should your agent get better at (first|next)\?/ })).toBeVisible()
  await page.getByRole('link', { name: 'Ask me after its first piece of work' }).click()
  const toast = page.getByRole('status').filter({ hasText: 'Your agent handed work over while you were meeting it.' })
  await expect(toast).toBeVisible()
  await toast.getByRole('button', { name: 'See it' }).click()
  await expect(page).toHaveURL(new RegExp(`#/(o/${opened.id}|q/|debrief/|change/|handover/)`))
})
