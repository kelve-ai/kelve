// The ship and the first run (n-ship): a fresh kelve opens on arriving, two
// lines, a name written in place, and Start; the tour lights one room at a
// time, with Next and Skip and their keys, and ends on the sandbox's areas,
// once; home has the card and the four rooms under it, and going to one is the walk and the move,
// escape back, Outside with nothing out there yet; signed out, one faint line offers signing in; `kelve log`
// opens the log's newest session; and a tab left open once kelve has stopped
// says so, with `kelve` to copy.

import { expect, test, type Page } from '@playwright/test'
import { startKelve } from '../stack'
import { link, me, signIn, signInHome, world, type World } from '../world'

/** A kelve of its own, never opened before, for the first run: on a port `offset` past the tests' own kelve's. */
async function fresh(offset: number) {
  const port = Number(new URL(world().base).port) + offset
  const k = await startKelve(port, { log: `e2e/.server-${port}.log`, model: world().model })
  return k as typeof k & Pick<World, 'base' | 'secretFile' | 'linksFile'>
}

/** The tour's line showing now. */
const step = (page: Page) => page.locator('.tl.on')

test('a fresh kelve opens on arriving; the tour lights each room and ends on the sandbox, once', async ({ page, browserName }) => {
  const k = await fresh(browserName === 'webkit' ? 11 : 10)
  try {
    await page.goto(await link(k))
    await expect(page).toHaveURL(/#\/arrive$/)
    await expect(page.locator('main')).toContainText('Standard Co. is a big AI company. Its agents are all the same.')
    await expect(page.locator('main')).toContainText('kelve lets you make one your own.')
    const start = page.getByRole('button', { name: 'Start' })
    await expect(start.locator('kbd')).toHaveText('↵')
    // Nothing at the top while arriving.
    await expect(page.getByRole('banner').getByRole('link')).toHaveText(['kelve'])
    // It has no name until it's given one, written in place, ready for the keyboard.
    const name = page.getByRole('textbox', { name: 'Its name' })
    await expect(name).toHaveValue('')
    await expect(name).toHaveAttribute('placeholder', 'Give it a name')
    await expect(name).toBeFocused()
    await page.keyboard.type('Pip')
    await page.keyboard.press('Enter')
    await expect(step(page)).toContainText('Standard Co.’s agents The grey ones are Standard Co.’s.')
    await expect(page.getByRole('button', { name: 'Next' }).locator('kbd')).toHaveText('↵')
    await expect(page.getByRole('button', { name: 'Skip' }).locator('kbd')).toHaveText('esc')
    // Return moves on, and so does a click anywhere.
    await page.keyboard.press('Enter')
    await expect(step(page)).toContainText('Sandbox Small tasks, written as plain steps')
    await expect(page.locator('.tdots i.on')).toHaveCount(1)
    await page.mouse.click(40, 700)
    await expect(step(page)).toContainText('Log Your agent’s real work')
    await page.keyboard.press('Enter')
    await expect(step(page)).toContainText('Quarters Pip’s room')
    await expect(page.locator('.tdots i')).toHaveCount(5)
    await page.getByRole('button', { name: 'Next' }).click()
    await expect(step(page)).toContainText('Outside The way out, into the world. Nothing out there yet.')
    await page.keyboard.press('Enter')
    // The tour ends on the sandbox, its room on the side.
    await expect(page).toHaveURL(/#\/sim$/)
    await expect(page.getByRole('region', { name: 'Sandbox' })).toBeVisible()
    expect((await page.evaluate(() => fetch('/api/persona').then((r) => r.json()))).name).toBe('Pip')
    // Shown once: kelve opens at home from now on.
    await page.goto(await link(k))
    await expect(page.getByRole('navigation', { name: 'The rooms' })).toBeVisible()
    await expect(page).not.toHaveURL(/arrive/)
  } finally {
    await k.stop()
  }
})

test('skipped on arriving, the tour still ends on the sandbox; from settings, skipping goes home', async ({ page, browserName }) => {
  const k = await fresh(browserName === 'webkit' ? 13 : 12)
  try {
    await page.goto(await link(k))
    await page.getByRole('button', { name: 'Start' }).click()
    await expect(step(page)).toContainText('Standard Co.’s agents')
    await page.keyboard.press('Escape')
    await expect(page).toHaveURL(/#\/sim$/)
    // With no name given, it has none: kelve says "your agent".
    expect((await page.evaluate(() => fetch('/api/persona').then((r) => r.json()))).name).toBe('')
    await page.goto(`${k.base}/#/settings/about`)
    await page.getByRole('link', { name: 'Show it again' }).click()
    await expect(step(page)).toContainText('Standard Co.’s agents')
    await page.getByRole('button', { name: 'Skip' }).click()
    await expect(page).toHaveURL(/#\/$/)
  } finally {
    await k.stop()
  }
})

test('home: the walk and the move to each room, escape back, and the room on the card too', async ({ page }) => {
  await me().starts()
  await signInHome(page)
  const rooms = page.getByRole('navigation', { name: 'The rooms' })
  await expect(rooms.getByRole('link')).toHaveText(['Quarters', 'Sandbox', 'Outside', 'Log'])
  for (const [name, at] of [['Quarters', 'quarters'], ['Sandbox', 'sim'], ['Outside', 'port'], ['Log', 'log']]) {
    await rooms.getByRole('link', { name }).click()
    // The address follows once the room has settled.
    await expect(page).toHaveURL(new RegExp(`#/${at}$`))
    await expect(page.getByRole('region', { name })).toBeVisible()
    if (at === 'port') await expect(page.getByRole('region', { name })).toHaveText('OutsideNothing out here yet.')
    await expect(page.getByRole('banner').getByRole('link', { name: 'Home' })).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page).toHaveURL(/#\/$/)
    await expect(rooms).toBeVisible()
  }
  // A click while Dot walks ends the walk; the room comes all the same.
  await rooms.getByRole('link', { name: 'Log' }).click()
  await page.mouse.click(20, 860)
  await expect(page).toHaveURL(/#\/log$/)
  // The room's picture, clicked, goes home too.
  await page.locator('.art-room').click()
  await expect(page).toHaveURL(/#\/$/)
  // A room on the card is chosen there as well.
  await page.locator('.ship-hot [data-go="port"]').click()
  await expect(page).toHaveURL(/#\/port$/)
})

test('signed out, home offers signing in in one faint line, gone once signed in', async ({ page }) => {
  await signInHome(page)
  const nudge = page.locator('.nudge')
  await expect(nudge).toHaveText('New tasks as they come out, and your agent on every computer. Sign in')
  await nudge.getByRole('button', { name: 'Sign in' }).click()
  await expect(nudge).toContainText('Continue in your browser')
  await expect(nudge).toHaveClass(/gone/, { timeout: 6_000 })
  await page.reload()
  await expect(page.getByRole('navigation', { name: 'The rooms' })).toBeVisible()
  await expect(nudge).toHaveCount(0)
  // Signed out again, it's back.
  expect((await page.request.post('/api/account/sign-out')).ok()).toBe(true)
  await page.reload()
  await expect(nudge).toContainText('Sign in')
})

test('kelve log opens the log’s newest session, signed in', async ({ page }) => {
  await me().starts()
  await signInHome(page)
  await page.goto(await link(world(), 'log'))
  await expect(page).toHaveURL(/#\/log(\/[^/]+)?$/)
  await expect(page.getByRole('region', { name: 'Log' })).toBeVisible()
})

test('a tab left open after kelve stopped says so, with kelve to copy', async ({ page, browserName }) => {
  const k = await fresh(browserName === 'webkit' ? 15 : 14)
  let stopped = false
  try {
    await signIn(page, k)
    await expect(page.getByRole('button', { name: 'Start' })).toBeVisible()
    await k.stop()
    stopped = true
    const line = page.getByRole('banner').getByRole('status')
    await expect(line).toHaveText('kelve has stopped. Run kelve to open it again.', { timeout: 15_000 })
    await expect(line.getByRole('button', { name: 'kelve' })).toBeVisible()
  } finally {
    if (!stopped) await k.stop()
  }
})
