// The quarters and the log, as people use them, with the stand-in agent
// working sessions through kelve's hook (session.ts) and the stand-in model
// (model.ts). The quarters: its lines by the moment each is about, with how
// each has been used; one opened, put in the person's words, and one taken
// out; its name in place; Change look; and Who is it?, its file with an
// example on each empty key, kept and compiled, and what kelve tells it. The
// log: a session in the editor's look, what it should have done written
// under a step with + and kept once a key is given; then a session where it
// did it their way, each time one step away.

import { expect, type Page, test } from '@playwright/test'
import { play, TOTALS, VAT } from '../session'
import { me, signInHome } from '../world'

const KEY = 'sk-ant-api03-e2e-key-0123456789abcdef'
const TASK = 'your-first-flow'

/** A call from the signed-in page. */
async function api(page: Page, method: string, path: string, body?: unknown) {
  const [status, text] = await page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path, { method, headers: { 'content-type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) })
      return [r.status, await r.text()] as const
    },
    [method, path, body] as const,
  )
  expect(status, `${method} ${path}: ${text}`).toBeLessThan(300)
  return text ? JSON.parse(text) : undefined
}

type Persona = { name: string; character: string; start: string; look: { colours: string[] } | null; areas: Array<{ title: string; lines: Array<{ id: number; trait: string; count: string }> }> }

/** Every browser shares one kelve: each test starts with no key, no character and no lines, its agent called Pip. */
async function fresh(page: Page) {
  await signInHome(page)
  await api(page, 'POST', '/api/settings/model', { provider: 'anthropic', key: '' })
  await api(page, 'PUT', '/api/persona/character', { character: '' })
  await api(page, 'PUT', '/api/persona/name', { name: 'Pip' })
  await api(page, 'PUT', '/api/persona/look', { look: null, described: '' })
  const p: Persona = await api(page, 'GET', '/api/persona')
  for (const a of p.areas) for (const l of a.lines) await api(page, 'POST', `/api/persona/lines/${l.id}/remove`, {})
}

/** As it was: no key, and no lines, for the tests after, which share this kelve. */
async function tidy(page: Page) {
  await api(page, 'POST', '/api/settings/model', { key: '' })
  const p: Persona = await api(page, 'GET', '/api/persona')
  for (const a of p.areas) for (const l of a.lines) await api(page, 'POST', `/api/persona/lines/${l.id}/remove`, {})
}

/** Lines learnt from the first task's flow, as Try it learns them: a failing test read first, and asking when the date is unclear. */
async function learn(page: Page) {
  await api(page, 'POST', '/api/settings/model', { provider: 'anthropic', key: KEY })
  const t = await api(page, 'GET', `/api/tasks/${TASK}`)
  const flow = (t.start as string)
    .replace('read receipt.rs\n', 'read receipt.rs\nask Sam: what’s wrong with the date?   # a guess fixes the wrong thing\n')
    .replace(/when a test fails:\n/, 'when a test fails:\n    read it first   # it may be right\n')
  await api(page, 'PUT', `/api/tasks/${TASK}/flow`, { flow })
  await api(page, 'POST', `/api/tasks/${TASK}/learn`)
  await api(page, 'PUT', `/api/tasks/${TASK}/flow`, { flow: t.start })
}

test.describe.configure({ mode: 'serial' })
test.afterEach(async ({ page }) => tidy(page))

test('the quarters: lines by moment with how each is used, one put in your words and one taken out, its name, and Change look', async ({ page }) => {
  await fresh(page)
  await page.goto('/#/quarters')
  const room = page.getByRole('region', { name: 'Quarters' })
  await expect(room.getByText('Nothing learnt yet.')).toBeVisible()
  // Nothing to compare until it has learnt something.
  await expect(room.getByRole('link', { name: 'Compare with standard' })).toHaveCount(0)
  await learn(page)
  await page.reload()

  // The rail: its name, where it's on, then what the quarters do.
  await expect(room.getByRole('navigation', { name: 'Pip' }).getByRole('link')).toHaveText(['Who is Pip?', 'Compare with standard', 'Change look'])
  // Its lines, under the moment each is about, in the order work goes, each with how it's been used.
  const p: Persona = await api(page, 'GET', '/api/persona')
  const order = ['When you ask it something', 'Starting work', 'When tests fail', 'Someone else’s code', 'Working with helpers', 'Before saying it’s done', 'Anywhere']
  const titles = p.areas.map((a) => a.title)
  expect(titles.length).toBeGreaterThan(1)
  expect(titles).toEqual(order.filter((t) => titles.includes(t)))
  await expect(room.locator('.how')).toHaveText(titles)
  const failing = p.areas.find((a) => a.title === 'When tests fail')!.lines[0]
  const trait = room.getByRole('button', { name: new RegExp(`^${failing.trait}`) })
  await expect(trait.locator('.cnt')).toHaveText('Not given yet')

  // Opened: in full, the person's own words, where it was taught, Change and Take it out.
  await trait.click()
  const found = room.locator('.found')
  await expect(found.locator('.f-sentence')).toHaveText(/^When a test fails after your change, .+/)
  await expect(found.locator('.codeb')).toContainText('read it first')
  await expect(found.getByRole('link', { name: /^Your first flow, line \d+$/ })).toBeVisible()
  await found.getByRole('button', { name: 'Change' }).click()
  const words = found.getByRole('textbox', { name: 'The line, in your words' })
  await expect(words).toBeFocused()
  await words.fill('When a test fails after your change, read the failing test first and find out what it checks, rather than editing the test so that it passes. Their reason: it may be right.')
  await words.press('Enter')
  await expect(found.locator('.cl-k')).toHaveText('In your words')
  await expect(found.locator('.f-sentence')).toContainText('read the failing test first and find out what it checks')
  // Escape folds it.
  await page.locator('body').click({ position: { x: 5, y: 600 } })
  await page.keyboard.press('Escape')
  await expect(found).toHaveCount(0)

  // Another taken out: gone from the quarters.
  const other = p.areas.find((a) => a.title !== 'When tests fail')!.lines[0]
  await room.getByRole('button', { name: new RegExp(`^${other.trait}`) }).click()
  await room.locator('.found').getByRole('button', { name: 'Take it out' }).click()
  await expect(room.getByRole('button', { name: new RegExp(`^${other.trait}`) })).toHaveCount(0)

  // Its name, written in place.
  const name = room.getByRole('textbox', { name: 'Its name' })
  await name.fill('Kit')
  await name.press('Enter')
  await expect(room.getByRole('link', { name: 'Who is Kit?' })).toBeVisible()
  expect((await api(page, 'GET', '/api/persona')).name).toBe('Kit')

  // Change look: the naming screen, kept, and back to the quarters; escape leaves it as it was.
  await room.getByRole('link', { name: 'Change look' }).click()
  await expect(page).toHaveURL(/#\/quarters\/look$/)
  await expect(page.getByRole('heading', { name: 'Name it.' })).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Its name' })).toHaveValue('Kit')
  await page.getByRole('radio', { name: 'Colour 4' }).click()
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/quarters$/)
  expect((await api(page, 'GET', '/api/persona')).look).toBeNull()
  await room.getByRole('link', { name: 'Change look' }).click()
  await page.getByRole('radio', { name: 'Colour 4' }).click()
  await page.getByRole('button', { name: 'Keep' }).click()
  await expect(page).toHaveURL(/#\/quarters$/)
  expect((await api(page, 'GET', '/api/persona')).look.colours[0]).toBe('#4d8fe0')
  await api(page, 'PUT', '/api/persona/name', { name: 'Pip' })
  await api(page, 'PUT', '/api/persona/look', { look: null, described: '' })
})

test('who it is: its keys with an example on each, kept as written and compiled, and what kelve tells it', async ({ page }) => {
  // kelve compiles the character a little after the file last changes.
  test.setTimeout(90_000)
  await signInHome(page)
  await api(page, 'PUT', '/api/persona/character', { character: '' })
  await api(page, 'POST', '/api/settings/model', { provider: 'anthropic', key: KEY })
  await page.goto('/#/quarters')
  await page.getByRole('region', { name: 'Quarters' }).getByRole('link', { name: 'Who is Pip?' }).click()
  await expect(page).toHaveURL(/#\/quarters\/who$/)
  const who = page.getByRole('region', { name: 'Who is Pip?' })
  await expect(who.getByRole('heading', { level: 1 })).toHaveText('Who is Pip?')
  await expect(who).toContainText('Write who Pip is. Fill in any, leave the rest.')
  const file = who.getByRole('textbox', { name: 'Who is Pip?' })
  expect(await file.inputValue()).toBe("voice: \nhumour: \nlikes: \ncan't stand: \nwhen praised: \nwhen it's wrong: \na thing it always says: ")
  // An example, faint, on each key with nothing after it.
  await expect(who.locator('.gs.eg')).toHaveCount(7)
  await expect(who.locator('.gs.eg').first()).toHaveText('dry, few words')
  await expect(file).toBeFocused()
  await page.keyboard.type('dry, few words')
  await expect(who.locator('.gs.eg')).toHaveCount(6)
  // Kept as it's written, and compiled once it settles: what kelve tells Pip, at the foot.
  await expect.poll(async () => (await api(page, 'GET', '/api/persona')).character).toContain('voice: dry, few words')
  await who.getByRole('button', { name: 'What kelve tells Pip' }).click()
  await expect(who.locator('.told pre')).toContainText('You talk like this', { timeout: 45_000 })
  // Escape leaves, even from the file.
  await file.focus()
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/quarters$/)
  await api(page, 'PUT', '/api/persona/character', { character: '' })
  await api(page, 'POST', '/api/settings/model', { key: '' })
})

test('the log: a session in the editor’s look, what it should have done written under a step, and the times it did it your way', async ({ page, browserName }) => {
  await fresh(page)
  const totals = `totals-${browserName}-${Date.now()}`
  play(me(), totals, TOTALS)
  await page.goto('/#/log')
  const log = page.getByRole('region', { name: 'Log' })
  const row = log.getByRole('link', { name: /The CSV export’s totals are off by a penny/ }).first()
  await expect(row).toContainText(/Today, \d\d:\d\d, \d+ minutes?, Claude Code/)
  await expect(row.locator('.way')).toHaveCount(0)
  await row.click()
  const session = page.getByRole('region', { name: /The CSV export’s totals/ })
  await expect(session.getByRole('heading', { level: 1 })).toHaveText('The CSV export’s totals are off by a penny. Fix it.')
  const lines = session.locator('.ed.log .el[data-n]')
  // What was asked, and every say, are there; the steps between them fold.
  await expect(lines.filter({ hasText: 'you: The CSV export’s totals are off by a penny. Fix it.' })).toHaveCount(1)
  await expect(lines.filter({ hasText: 'say: Fixed: the totals round once now' })).toHaveCount(1)
  const fold = session.locator('.fold')
  await expect(fold.first()).toHaveText(/^⋯ \d+ lines$/)
  while (await fold.count()) await fold.first().click()
  const run = lines.filter({ hasText: 'run cargo test' }).first()
  await expect(run.locator('.res.bad')).toContainText('1 failed')
  // Real line numbers.
  const numbers = await lines.locator('.no').allTextContents()
  expect(numbers.map(Number)).toEqual(numbers.map((_, i) => i + 1))

  // + under the edit to the test: what it should have done, kept once there's a key.
  const edit = lines.filter({ hasText: 'edit tests/export.rs' })
  await edit.hover()
  await edit.getByRole('button', { name: /^Write what it should have done/ }).click()
  const field = session.getByRole('textbox', { name: 'What it should have done' })
  await expect(field).toBeFocused()
  await page.keyboard.type('find out why the test fails before touching it')
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect(session.getByText('Keeping what it should have done needs your Anthropic key.')).toBeVisible()
  await session.getByRole('textbox', { name: 'Your Anthropic API key' }).fill(KEY)
  await session.getByRole('button', { name: /Keep it/ }).click()
  const kept = session.locator('.el.mine')
  await expect(kept).toContainText('find out why the test fails before touching it')
  await expect(kept.locator('.res.lrn')).toHaveText('kelve learnt this')
  await expect(field).toHaveCount(0)

  // A line it can be seen to follow, at a moment of its own: learnt from a flow, on its own (the line just kept has the same cue, and would take it in), put in their words as reading the test first. In the next session it's given as a test fails, and it reads the test.
  await tidy(page)
  await learn(page)
  const p: Persona = await api(page, 'GET', '/api/persona')
  const line = p.areas.find((a) => a.title === 'When tests fail')!.lines[0]
  await api(page, 'PUT', `/api/persona/lines/${line.id}`, { sentence: 'When a test fails after your change, read the failing test first and find out what it checks, rather than editing the test so that it passes.' })
  const vat = `vat-${browserName}-${Date.now()}`
  play(me(), vat, VAT, { file: true })
  await page.goto('/#/log')
  const second = log.getByRole('link', { name: /Add a column for VAT/ }).first()
  await expect(second.locator('.way')).toHaveText('Did it your way once')
  await second.click()
  const vatSession = page.getByRole('region', { name: /Add a column for VAT/ })
  const way = vatSession.locator('.el', { has: page.locator('.res.yw') })
  await expect(way).toHaveCount(1)
  await expect(way).toContainText('read tests/export.rs')
  await expect(way.locator('.res.yw')).toHaveText('your way')
  // kelve's lines, marked.
  await expect(vatSession.locator('.el.k-kelve').first()).toContainText('kelve:')
  // Each time, one step away from the rail.
  await vatSession.getByRole('button', { name: 'Did it your way once' }).click()
  await expect(vatSession.locator('.wayb')).toHaveText('Did it your way: 1 of 1')
  await expect(way).toHaveClass(/hit/)
  // And the quarters count it.
  await page.goto('/#/quarters')
  await expect(page.getByRole('button', { name: new RegExp(`^${line.trait}`) }).locator('.cnt')).toHaveText('Followed 1 of 1 time')
})
