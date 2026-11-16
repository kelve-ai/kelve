// The ship and the first run: a fresh kelve opens on arriving, five
// screens over the ship, word for word, with Next; then naming it, its
// shape, colour and name, kept; then the tour, one room a line, with Next
// and Skip and their keys; then straight into the first task, once. Home
// has the card and the four rooms under it, and going to one is the walk
// and the move, escape back, Outside with nothing out there yet; signed
// out, one faint line offers signing in; `kelve log` opens the log's
// newest session; and a tab left open once kelve has stopped says so,
// with `kelve` to copy.

import { expect, test, type Page } from '@playwright/test'
import { startKelve } from '../stack'
import { link, me, signIn, signInHome, world, type World } from '../world'

/** A kelve of its own, never opened before, for the first run: on a port `offset` past the tests' own kelve's. */
async function fresh(offset: number) {
  const port = Number(new URL(world().base).port) + offset
  const k = await startKelve(port, { log: `e2e/.server-${port}.log`, model: world().model })
  return k as typeof k & Pick<World, 'base' | 'secretFile' | 'linksFile'>
}

/** Arriving's five screens, word for word. */
const ARRIVING = [
  ['Agents do the work now.', 'They plan it, build it, and run for hours without you.'],
  ['Standard Co. trained them. One way of thinking, for everyone.', 'How they reason, what they try, when they stop: the same in all of them.'],
  ['Your years of knowing better aren’t in there.', 'What you check first. When you push back. What good looks like.'],
  ['kelve puts them there.', 'Your judgement, in an agent that works the way you would.'],
  ['It’s yours. Not your company’s. Not Standard Co.’s.', 'It goes with you into every agent you use.'],
]

/** The tour's line showing now. */
const step = (page: Page) => page.locator('.tl')

/** Through arriving's five screens, each read, with return and with Next. */
async function arrive(page: Page) {
  for (const [i, [one, two]] of ARRIVING.entries()) {
    await expect(page.locator('.say')).toHaveText(one)
    await expect(page.locator('.say2')).toHaveText(two)
    await expect(page.locator('.tdots i.on')).toHaveCount(1)
    const next = page.getByRole('button', { name: 'Next' })
    await expect(next.locator('kbd')).toHaveText('↵')
    if (i % 2) await next.click()
    else await page.keyboard.press('Enter')
  }
}

test('a fresh kelve opens on arriving, is named, tours the rooms and goes straight into the first task, once', async ({ page, browserName }) => {
  const k = await fresh(browserName === 'webkit' ? 11 : 10)
  try {
    await page.goto(await link(k))
    await expect(page).toHaveURL(/#\/arrive$/)
    // Nothing at the top while arriving.
    await expect(page.getByRole('banner').getByRole('link')).toHaveText(['kelve'])
    await arrive(page)
    // Naming it: it needs a name.
    await expect(page.getByRole('heading', { name: 'Name it.' })).toBeVisible()
    await expect(page.locator('main')).toContainText('You can change its name and look later, in its quarters.')
    const name = page.getByRole('textbox', { name: 'Its name' })
    await expect(name).toHaveAttribute('placeholder', 'Name your agent')
    await expect(name).toBeFocused()
    await page.keyboard.press('Enter')
    await expect(page.locator('.nmq')).toHaveText('It needs a name first.')
    // Another shape, another colour, and its name.
    await page.getByRole('button', { name: 'Another shape' }).last().click()
    await page.getByRole('radio', { name: 'Colour 3' }).click()
    await expect(page.getByRole('radio', { name: 'Colour 3' })).toHaveAttribute('aria-checked', 'true')
    await name.fill('Pip')
    await page.getByRole('button', { name: 'Keep' }).click()
    // The tour: one room a line.
    await expect(step(page)).toHaveText('Sandbox Show it how you’d do it.')
    await expect(page.getByRole('button', { name: 'Next' }).locator('kbd')).toHaveText('↵')
    await expect(page.getByRole('button', { name: 'Skip' }).locator('kbd')).toHaveText('esc')
    await expect(page.locator('.tdots i')).toHaveCount(4)
    await page.keyboard.press('Enter')
    await expect(step(page)).toHaveText('Log Watch it work your way.')
    await page.getByRole('button', { name: 'Next' }).click()
    await expect(step(page)).toHaveText('Quarters Everything it’s taken from you. Change any of it.')
    await page.keyboard.press('Enter')
    await expect(step(page)).toHaveText('Outside Closed, for now.')
    await page.keyboard.press('Enter')
    // Straight into the first task.
    await expect(page).toHaveURL(/#\/sim\/your-first-flow$/)
    await expect(page.locator('.bar')).toContainText('Start here. This is a flow')
    const persona = await page.evaluate(() => fetch('/api/persona').then((r) => r.json()))
    expect(persona.name).toBe('Pip')
    expect(persona.look.colours[0]).toBe('#58a36c')
    // Shown once: kelve opens at home from now on.
    await page.goto(await link(k))
    await expect(page.getByRole('navigation', { name: 'The rooms' })).toBeVisible()
    await expect(page).not.toHaveURL(/arrive/)
  } finally {
    await k.stop()
  }
})

test('skipped, the tour still goes into the first task; from settings, skipping goes home', async ({ page, browserName }) => {
  const k = await fresh(browserName === 'webkit' ? 13 : 12)
  try {
    await page.goto(await link(k))
    await arrive(page)
    await page.getByRole('textbox', { name: 'Its name' }).fill('Kit')
    await page.keyboard.press('Enter')
    await expect(step(page)).toContainText('Sandbox')
    await page.keyboard.press('Escape')
    await expect(page).toHaveURL(/#\/sim\/your-first-flow$/)
    await page.goto(`${k.base}/#/settings/about`)
    await page.getByRole('link', { name: 'Show it again' }).click()
    await expect(step(page)).toHaveText('Sandbox Show it how you’d do it.')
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
  await page.keyboard.press('Escape')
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
  // The session, its ask in the rail; or the log, with none yet.
  await expect(page.locator('.pg-rail h1')).toBeVisible()
})

test('a tab left open after kelve stopped says so, with kelve to copy', async ({ page, browserName }) => {
  const k = await fresh(browserName === 'webkit' ? 15 : 14)
  let stopped = false
  try {
    await signIn(page, k)
    await expect(page.getByRole('button', { name: 'Next' })).toBeVisible()
    await k.stop()
    stopped = true
    const line = page.getByRole('banner').getByRole('status')
    await expect(line).toHaveText('kelve has stopped. Run kelve to open it again.', { timeout: 15_000 })
    await expect(line.getByRole('button', { name: 'kelve' })).toBeVisible()
  } finally {
    if (!stopped) await k.stop()
  }
})
