// Your agent (boards LoopFirstRun, LoopYourAgent and AgentEditorWardrobe):
// meeting it once its first part holds; what kelve can score, and starting
// a skill for one; the way in to its look, which is the character itself;
// its look kept as you go, with Undo; its name typed in place; and asking
// it to draw, which the stand-in agent does as kelve's `draw` job: three to
// choose from, one changed in words, and one that doesn't fit said plainly.

import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, type Page, test } from '@playwright/test'
import type { CharacterView } from '../../src/api/types'
import { startKelve } from '../stack'
import { me, secret, signIn, world } from '../world'

/** The person's agent, as kelve keeps it. */
async function character(page: Page, base = world().base): Promise<CharacterView> {
  return (await (await page.request.get(`${base}/api/character`)).json()) as CharacterView
}

/** Back to how kelve ships it, with no name given, for the tests after. */
async function asShipped(page: Page) {
  const shipped = (await (await page.request.get(`${world().base}/api/character`)).json()) as CharacterView
  const look = { ...shipped.look, character: 'robot' }
  look.robot = { ...look.robot, parts: { head: 'round', antenna: 'ball', hat: 'none', eyes: 'big', mouth: 'smile', ears: 'bolts', body: 'box', chest: 'panel', hands: 'hands', legs: 'legs' } }
  await page.request.post(`${world().base}/api/character`, { data: { name: '', look } })
}

test('meet your agent, once its first part holds: pick a look, give it a name, and done', async ({ page, browserName }) => {
  const port = Number(process.env.E2E_MEET_PORT ?? 4675) + (browserName === 'webkit' ? 2 : 0)
  const fresh = await startKelve(port, world().graph, { log: `e2e/.meet-${browserName}.log` })
  try {
    // Sam's first name, from their git config: their agent's until they give it one.
    const home = join(fresh.claudeDir, '..', 'home')
    mkdirSync(home, { recursive: true })
    writeFileSync(join(home, '.gitconfig'), '[user]\n\tname = Sam Clark\n')
    await signIn(page, fresh, { new: true })
    // Nothing before the first question: home is home, not meeting it.
    await expect(page.getByRole('region', { name: 'What happened' })).toBeVisible()
    await expect(page).not.toHaveURL(/#\/welcome$/)
    // Its first part held, home's top line opens this.
    await page.goto(`${fresh.base}/#/welcome`)
    await expect(page.getByRole('heading', { level: 1, name: 'Meet your agent' })).toBeVisible()
    await expect(page.getByRole('navigation', { name: 'kelve' })).toHaveCount(0)
    const looks = page.getByRole('radiogroup', { name: 'How it looks' })
    await expect(looks.getByRole('radio', { name: 'Sky' })).toHaveAttribute('aria-checked', 'true')
    await looks.getByRole('radio', { name: 'Sunny' }).click()
    await expect(looks.getByRole('radio', { name: 'Sunny' })).toHaveAttribute('aria-checked', 'true')
    const name = page.getByLabel('Its name')
    await expect(name).toHaveAttribute('placeholder', 'Sam’s agent')
    // A name with markup in it is turned away, in a sentence.
    await name.fill('<b>Bolt</b>')
    await page.getByRole('button', { name: 'Done' }).click()
    await expect(page.getByRole('alert')).toContainText('markup')
    await name.fill('Bolt')
    await name.press('Enter')
    await expect(page).toHaveURL(/#\/$/)
    await expect(page.getByRole('navigation', { name: 'kelve' }).getByRole('link', { name: 'Home' })).toHaveAttribute('aria-current', 'page')
    await expect(page.getByRole('heading', { level: 1, name: 'Bolt' })).toBeVisible()
    const kept = await character(page, fresh.base)
    expect(kept.name).toBe('Bolt')
    expect(kept.look.robot.parts.head).toBe('box')
    expect(kept.look.robot.colours.body).toBe('#ffd166')

    // What kelve can score, on Your agent: Rust, to start a skill for, and two that are coming.
    await page.goto(`${fresh.base}/#/agent`)
    const areas = page.getByRole('region', { name: 'What kelve can score' })
    await expect(areas.getByRole('listitem')).toHaveText(['RustStart a Rust skill', 'PythonComing', 'TypeScriptComing'])
    await expect(page.getByText('None hold yet. 3 for a verified score.')).toHaveCount(0)
    // Starting one gives it a track, and it's theirs.
    await areas.getByRole('button', { name: 'Start a Rust skill' }).click()
    await expect(areas.getByRole('listitem').first()).toHaveText('RustYours')
    await expect(page.getByText('None hold yet. 3 for a verified score.')).toBeVisible()
    await expect(areas.getByRole('button')).toHaveCount(0)
  } finally {
    await fresh.stop()
  }
})

test('the way in is the character, its look is kept as you go with Undo, and its name is typed in place', async ({ page }) => {
  await me().hello()
  await signIn(page)
  try {
    await page.goto('/#/agent')
    await expect(page.getByRole('region', { name: 'Your agent' })).toBeVisible()
    // The character itself leads to its look, and so does L.
    await expect(page.getByRole('link', { name: 'Change its look' })).toBeVisible()
    await page.keyboard.press('l')
    await expect(page).toHaveURL(/#\/agent\/look$/)
    // A focus moment: no header, only the way back to Your agent.
    await expect(page.getByRole('navigation', { name: 'kelve' })).toHaveCount(0)
    await expect(page.getByRole('link', { name: 'Your agent', exact: true })).toBeVisible()

    // Click a thing and it's on, and kept: there's no Save.
    const hats = page.getByRole('group', { name: 'Hats' })
    await hats.getByRole('button', { name: 'Crown', exact: true }).click()
    await expect(hats.getByRole('button', { name: 'Crown', exact: true })).toHaveAttribute('aria-pressed', 'true')
    await expect(page.getByText('Crown on')).toBeVisible()
    await expect.poll(async () => (await character(page)).look.robot.parts.hat).toBe('crown')
    await expect(page.getByRole('button', { name: 'Save' })).toHaveCount(0)
    await page.getByRole('button', { name: 'Body 3' }).click()
    await expect(page.getByText('Body colour changed')).toBeVisible()
    await expect.poll(async () => (await character(page)).look.robot.colours.body).toBe('#ffd166')
    // Undo, by its key and by its button, one change at a time.
    await page.keyboard.press('ControlOrMeta+z')
    await expect(page.getByText('Crown on')).toBeVisible()
    await expect.poll(async () => (await character(page)).look.robot.colours.body).not.toBe('#ffd166')
    await page.getByRole('button', { name: 'Undo' }).click()
    await expect(hats.getByRole('button', { name: 'None', exact: true })).toHaveAttribute('aria-pressed', 'true')
    await expect.poll(async () => (await character(page)).look.robot.parts.hat).toBe('none')
    await expect(page.getByRole('button', { name: 'Undo' })).toHaveCount(0)

    // Its moods, as words under it.
    await page.getByRole('group', { name: 'See it move' }).getByRole('button', { name: 'Pleased' }).click()
    await expect(page.getByRole('region', { name: 'How it looks now' }).locator('svg.a-happy').first()).toBeVisible()

    // A whole character; then a part, which is the robot's, puts the robot back on.
    await page.getByRole('group', { name: 'Whole characters' }).getByRole('button', { name: 'Cat', exact: true }).click()
    await expect.poll(async () => (await character(page)).look.character).toBe('cat')
    await hats.getByRole('button', { name: 'Beanie', exact: true }).click()
    await expect.poll(async () => (await character(page)).look).toMatchObject({ character: 'robot', robot: { parts: { hat: 'beanie' } } })
    // Surprise me, from every shelf at once.
    await page.getByRole('button', { name: 'Surprise me' }).click()
    await expect(page.getByText('Surprised')).toBeVisible()
    await page.getByRole('button', { name: 'Undo' }).click()
    await expect.poll(async () => (await character(page)).look.robot.parts.hat).toBe('beanie')

    // Esc goes back to Your agent, where its name is a heading to type into: never a field.
    await page.keyboard.press('Escape')
    await expect(page).toHaveURL(/#\/agent$/)
    const name = page.getByRole('textbox', { name: 'What it’s called' })
    await expect(page.locator('.ya-top input')).toHaveCount(0)
    await name.click()
    await page.keyboard.type('<b>Bolt</b>')
    // A name kelve won't keep says why, under it.
    await expect(page.getByRole('alert')).toContainText('markup')
    await page.keyboard.press('ControlOrMeta+a')
    await page.keyboard.type('Bolt')
    await expect.poll(async () => (await character(page)).name).toBe('Bolt')
    await expect(page.getByRole('alert')).toHaveCount(0)
    await page.keyboard.press('Enter')
    await expect(page.getByRole('heading', { level: 1, name: 'Bolt' })).toBeVisible()
    await page.reload()
    await expect(page.getByRole('heading', { level: 1, name: 'Bolt' })).toBeVisible()
  } finally {
    await asShipped(page)
  }
})

test('your agent draws three to choose from, and changes one in words', async ({ page }) => {
  await me().hello()
  await signIn(page)
  try {
    await page.goto('/#/agent/look')
    const line = page.getByRole('textbox', { name: 'Describe something new for it' })
    await expect(line).toBeFocused()
    await line.fill('a party hat')
    await line.press('Enter')
    // Asked, in the jobs session's words: nothing is doing kelve's jobs yet.
    await expect(page.getByText('Waiting for your agent. Nothing is doing kelve’s jobs.')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Copy /kelve-jobs' })).toBeVisible()
    await expect(line).toHaveValue('a party hat')
    // Your agent does kelve's jobs: it draws three, and kelve checks and keeps them.
    const given = await me().work()
    expect(given.map((j) => j.kind)).toContain('draw')
    await expect(page.getByText('Three new on the shelf. Click one to put it on.')).toBeVisible()
    // At the front of the shelf, marked New: what it drew in another browser's run is behind them.
    const made = page.getByRole('group', { name: 'Made by your agent' })
    await expect(made.getByText('New', { exact: true })).toHaveCount(3)
    await expect(made.getByRole('button').nth(0)).toHaveText('NewParty hat')
    await expect(made.getByRole('button').nth(1)).toHaveText('NewParty hat, striped')
    await expect(made.getByRole('button').nth(2)).toHaveText('NewParty hat, bent')
    // Click one and it's on, kept, and the line is about it.
    await made.getByRole('button').nth(1).click()
    await expect(page.getByText('Party hat, striped on')).toBeVisible()
    await expect(made.getByText('New', { exact: true })).toHaveCount(0)
    await expect(page.getByText('About the party hat it’s wearing. Or describe something else.')).toBeVisible()
    let kept = await character(page)
    const striped = kept.made.find((m) => m.name === 'Party hat, striped')
    expect(striped?.slot).toBe('hat')
    await expect.poll(async () => (await character(page)).look.robot.parts.hat).toBe(striped?.key)

    // In words, typed wherever the page is: your agent is given the hat it drew, to change.
    await page.keyboard.type('make it taller')
    await expect(line).toHaveValue('make it taller')
    await line.press('Enter')
    const changing = await me().work()
    expect((changing.find((j) => j.kind === 'draw')?.material.about as { name: string }).name).toBe('Party hat, striped')
    await expect(made.getByRole('button').nth(0)).toHaveText('NewParty hat, again')
    await expect(made.getByText('New', { exact: true })).toHaveCount(3)

    // A whole character is one more thing on the shelf.
    await line.fill('a cat')
    await line.press('Enter')
    await me().work()
    await expect(made.getByRole('button').nth(1)).toHaveText('NewStand-in cat, ginger')
    await made.getByRole('button').nth(1).click()
    await expect(page.getByText('About the stand-in cat it’s wearing. Or describe something else.')).toBeVisible()
    kept = await character(page)
    const cat = kept.made.find((m) => m.name === 'Stand-in cat, ginger')
    await expect.poll(async () => (await character(page)).look.character).toBe(cat?.key)
  } finally {
    await asShipped(page)
  }
})

test('a drawing that doesn’t fit kelve’s grid says so plainly, with Ask again', async ({ page }) => {
  await me().hello()
  await signIn(page)
  const caller = { agent: 'claude-code', model: 'stand-in', plan: 'pro' }
  const call = async <T>(path: string, body: unknown): Promise<T> =>
    (await (await fetch(`${world().base}${path}`, { method: 'POST', headers: { authorization: `Bearer ${secret()}`, 'content-type': 'application/json' }, body: JSON.stringify(body) })).json()) as T
  await page.goto('/#/agent/look')
  const line = page.getByRole('textbox', { name: 'Describe something new for it' })
  // The page has come in: the line is where it starts.
  await expect(line).toBeFocused()
  await line.fill('a very tall hat')
  await expect(line).toHaveValue('a very tall hat')
  await line.press('Enter')
  await expect(page.getByText(/^Waiting for your agent/)).toBeVisible()
  // Your agent draws it seven rows tall, twice: a hat has four.
  let job: { job: number; kind: string } | null = null
  await expect.poll(async () => (job = await call('/api/agent/next', caller))?.kind, { timeout: 15_000 }).toBe('draw')
  const tall = { format: 'kelve-part/1', name: 'Tall hat', slot: 'hat', at: [9, 0], colours: { a: 'light' }, pixels: ['aa', 'aa', 'aa', 'aa', 'aa', 'aa', 'aa'] }
  await expect(page.getByText('Your agent is drawing three to choose from')).toBeVisible()
  for (let go = 0; go < 2; go++) {
    const handed = await call<{ taken: string }>('/api/agent/answer', { ...caller, job: job!.job, answer: { drawings: [tall] } })
    expect(handed.taken).toBe('no')
  }
  await expect(page.getByText('That one didn’t fit: it came out 7 rows tall, and a hat has 4 on kelve’s grid.')).toBeVisible()
  await expect(page.getByRole('group', { name: 'Made by your agent' }).getByText('Tall hat')).toHaveCount(0)
  // Ask again asks for the same thing; this time what it draws fits.
  await page.getByRole('button', { name: 'Ask again' }).click()
  await expect(page.getByText(/^Waiting for your agent/)).toBeVisible()
  await me().work()
  await expect(page.getByText('Three new on the shelf. Click one to put it on.')).toBeVisible()
})
