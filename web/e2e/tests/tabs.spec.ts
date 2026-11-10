// Work handed over with a question goes to the kelve tab you used last, once
// the agent has written its debrief, with no new tab, unless you're in the
// middle of something there.

import { expect, test } from '@playwright/test'
import { debriefed, freshWords } from '../debriefs'
import { signIn } from '../world'

/** A title no other test, or run, has. */
const unique = (title: string) => `${title} ${Date.now().toString(36)}`

test('work handed over goes to the kelve tab you have, with no new tab', async ({ page, context }) => {
  await signIn(page)
  await page.goto('/#/skills')
  await expect(page.getByRole('link', { name: 'Skills' })).toBeVisible()
  // A tab says it's there as it listens.
  await page.waitForTimeout(500)
  const before = context.pages().length
  const { id } = await debriefed(unique('A piece of work'), undefined, freshWords())
  await expect(page).toHaveURL(new RegExp(`#/(o/\\d+|q/${id})`))
  expect(context.pages()).toHaveLength(before)
})

test('a tab opened since work was handed over stays on what it opened', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/skills')
  await page.waitForTimeout(500)
  // Nobody's looking: it waits for the tab they have.
  await page.evaluate(() => navigator.sendBeacon('/api/tabs/here'))
  await debriefed(unique('Work nobody saw'), undefined, freshWords())
  await page.waitForURL(/#\/(o|q)\//)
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
  await debriefed(unique('Another piece of work'), undefined, freshWords())
  await page.waitForTimeout(800)
  await expect(page).toHaveURL(/#\/skills\/new/)
  await expect(box).toHaveValue('Half a thought')
})

test('work handed over while you meet your agent waits for home, and keeps the name you typed', async ({ page }) => {
  await signIn(page, undefined, { new: true })
  await page.goto('/#/welcome')
  await expect(page.getByRole('heading', { level: 1, name: 'Meet your agent' })).toBeVisible()
  await page.getByLabel('Its name').fill('Pip')
  // A look picked: the name's field no longer has the focus.
  await page.getByRole('radio', { name: 'Mint' }).click()
  await page.waitForTimeout(500)
  const { id } = await debriefed(unique('Work while meeting'), undefined, freshWords())
  await page.waitForTimeout(800)
  await expect(page).toHaveURL(/#\/welcome$/)
  await expect(page.getByLabel('Its name')).toHaveValue('Pip')
  await page.getByRole('button', { name: 'Done' }).click()
  const toast = page.getByRole('status').filter({ hasText: 'Your agent handed work over while you were meeting it.' })
  await expect(toast).toBeVisible()
  await toast.getByRole('button', { name: 'See it' }).click()
  await expect(page).toHaveURL(new RegExp(`#/(o/\\d+|q/${id})`))
})
