// The day's sitting (board SittingOnePage), as people use it: with two pieces
// of work waiting, home offers one debrief of the day; today's debrief page
// goes through the choices from both, the most worth teaching first, the same
// choice in both one, with both pieces' code beside it; you stop when you like,
// and its end sends what you taught to the same learning and checks as any
// debrief. In a kelve of its own, so the day is its own.

import { expect, test } from '@playwright/test'
import { debriefed } from '../debriefs'
import { startKelve } from '../stack'
import { agent } from '../agent'
import { secret, signIn, world } from '../world'

const words = (where: import('@playwright/test').Page) => where.locator('.st.now').getByRole('textbox', { name: /Your notes on/ })

test('home offers today’s work once, and its debrief goes from the best choice to what the checks found', async ({ page, browserName }) => {
  const port = Number(process.env.E2E_SITTING_PORT ?? 4675) + (browserName === 'webkit' ? 2 : 0)
  const fresh = await startKelve(port, world().graph, { log: `e2e/.sitting-${browserName}.log` })
  try {
    // Handed over before a browser is open, so none is taken to the work.
    const before = await debriefed('Read the timeout in whole seconds', fresh)
    // Two pieces of work, each with the same two choices in it.
    await debriefed('Retries that back off', fresh)
    const giveUp = await debriefed('Retries that give up', fresh)
    await signIn(page, fresh)
    // Not the first day: one debrief read and sent before.
    expect((await page.request.post(`${fresh.base}/api/debriefs/${before.id}/send`)).ok()).toBe(true)

    // One offer for the day, whatever the number of handovers.
    await page.goto(`${fresh.base}/#/`)
    const next = page.getByRole('region', { name: 'Next' })
    await expect(next).toContainText('2 choices I made in 2 pieces of work, the best first. About 3 minutes.')
    await expect(next.getByText('Not today')).toBeVisible()
    await next.getByRole('link', { name: 'Debrief today’s work' }).click()
    await expect(page).toHaveURL(/#\/debrief\/today/)
    await expect(page.getByRole('heading', { level: 1, name: 'Today’s work' })).toBeVisible()
    await expect(page.getByText('Stop whenever you like: the rest won’t pile up.')).toBeVisible()

    // The best first, from the newer work, and the same in the other: one
    // choice, with both pieces' code beside it.
    const now = page.locator('.st.now')
    await expect(now.getByRole('heading', { name: 'Write the waiting by hand, with no retry crate' })).toBeVisible()
    await expect(now.locator('.st-work')).toHaveText('From Retries that give up, and the same in Retries that back off')
    const code = page.getByRole('complementary', { name: 'The code' })
    await expect(code.locator('.hunk-h').filter({ hasText: 'Retries that give up' }).first()).toBeVisible()
    await expect(code.locator('.hunk-h').filter({ hasText: 'Retries that back off' }).first()).toBeVisible()
    await expect(page.locator('.foot .cnt')).toHaveText('1 of 2')

    // Taught here, as in any debrief.
    await expect(words(page)).toBeFocused()
    await page.keyboard.type('A crate once two callers need the same limit.')
    await page.keyboard.press('ControlOrMeta+Enter')
    await expect(now.getByRole('heading', { name: 'Start from 200 milliseconds' })).toBeVisible()
    await expect(page.locator('.foot .cnt')).toHaveText('2 of 2')
    // Taught in its own debrief, under its own key.
    await expect.poll(async () => {
      const v = (await (await page.request.get(`${fresh.base}/api/debriefs/${giveUp.id}`)).json()) as { approach: Array<{ teaching: { taught: boolean } }> }
      return v.approach[0].teaching.taught
    }).toBe(true)

    // Stopping is fine, and the end counts nothing missed.
    await page.locator('.foot').getByRole('button', { name: /End here/ }).click()
    const fin = page.locator('.fin2')
    await expect(fin.getByRole('heading', { name: 'What you taught me' })).toBeVisible()
    await expect(fin.getByText(/You didn’t get to/)).toHaveCount(0)
    await page.keyboard.press('s')
    await expect(page.getByRole('heading', { level: 1, name: 'Sent to your agent' })).toBeVisible()
    await expect(page.locator('.db-end-parts')).toContainText('A crate once two callers need the same limit')

    // The same learning as any debrief: the agent puts it in a skill, and
    // then the end offers to check it.
    const stand = agent(fresh.base, secret(fresh))
    await stand.work()
    await expect(page.getByText(/In your .+ skill, from Retries that give up and Retries that back off\./)).toBeVisible({ timeout: 15_000 })
    await page.getByRole('button', { name: 'Check it' }).click()
    await stand.work()
    await expect(page.getByRole('heading', { name: /changes what I do|made no difference/ })).toBeVisible({ timeout: 15_000 })

    // Home: nothing more today, and each piece keeps its own debrief.
    await page.getByRole('link', { name: 'Back to home' }).click()
    await expect(page.locator('.hm-next').filter({ hasText: 'Debrief today’s work' })).toHaveCount(0)
    for (const title of ['Retries that back off', 'Retries that give up']) {
      await expect(page.locator('.hm-row').filter({ hasText: title }).getByRole('link', { name: 'Open' })).toBeVisible()
    }
  } finally {
    fresh.stop()
  }
})
