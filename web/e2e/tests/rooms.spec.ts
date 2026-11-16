// The quarters and the log, as people use them, with the stand-in agent
// working sessions through kelve's hook (session.ts) and the stand-in model
// (model.ts). The log, a session from the session log with its reminders in
// place, and instead kept once a key is given there; another filled out
// from the agent's own file; the quarters, its name, its character written
// in its file, which only the quarters open, a look tried on, put back and
// kept, and a line taken out.

import { expect, type Page, test } from '@playwright/test'
import { play, TOTALS, VAT } from '../session'
import { me, signInHome } from '../world'

const KEY = 'sk-ant-api03-e2e-key-0123456789abcdef'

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

/** Every browser shares one kelve: each test starts with no key, no character and no lines, its agent called Pip. */
async function fresh(page: Page) {
  await signInHome(page)
  await api(page, 'POST', '/api/settings/model', { provider: 'anthropic', key: '' })
  await api(page, 'PUT', '/api/persona/character', { character: '' })
  await api(page, 'PUT', '/api/persona/name', { name: 'Pip' })
  await api(page, 'PUT', '/api/persona/look', { look: null, described: '' })
  const p = await api(page, 'GET', '/api/persona')
  for (const a of p.areas) for (const l of a.lines) await api(page, 'POST', `/api/persona/lines/${l.id}/remove`, {})
}

test.describe.configure({ mode: 'serial' })

test('the log: a session with its reminders in place, and instead kept once there is a key', async ({ page, browserName }) => {
  await fresh(page)
  await api(page, 'PUT', '/api/persona/character', { character: 'voice: dry, few words' })
  const totals = `totals-${browserName}-${Date.now()}`
  play(me(), totals, TOTALS)
  await page.goto('/#/log')
  const row = page.getByRole('link', { name: /The CSV export’s totals are off by a penny/ }).first()
  await expect(row).toContainText('2 reminders')
  await row.click()
  const frame = page.getByRole('article', { name: /The CSV export’s totals/ })
  const lines = frame.locator('.ln[data-n]')
  // Who it is, as it started; then the person's words, its voice at them, and the agent's steps as a flow.
  await expect(lines.nth(0)).toContainText('kelve: who Pip is, in your words.')
  await expect(lines.nth(1)).toContainText('you: The CSV export’s totals are off by a penny. Fix it.')
  await expect(lines.nth(2)).toContainText('kelve: who Pip is, in your words.')
  await expect(lines.nth(3)).toContainText('read src/export/csv.rs')
  await expect(lines.nth(5)).toContainText('run cargo test')
  await expect(lines.nth(5)).toContainText('failed')
  await expect(frame).toContainText('Only what kelve saw of it.')
  // What came back, folded under the run.
  await lines.nth(5).locator('.fx').click()
  await expect(frame.locator('.raw pre')).toContainText('$ cargo test')
  await lines.nth(5).locator('.fx').click()

  // Instead, under the edit to the test: kelve asks for a key there, and carries on once it's given.
  const edit = lines.filter({ hasText: 'edit tests/export.rs' })
  await edit.locator('.fx').click()
  const field = frame.getByRole('textbox', { name: 'What it should have done instead' })
  // The editor's offers, after a pause: the rest of a verb.
  await field.fill('rea')
  await expect(frame.locator('.instw .gs')).toContainText(/^d/)
  await field.fill('find out why the test fails before touching it')
  await field.press('Enter')
  await expect(frame.getByText('Keeping what it should have done needs your Anthropic key.')).toBeVisible()
  await frame.getByRole('textbox', { name: 'Your Anthropic API key' }).fill(KEY)
  await frame.getByRole('button', { name: /Keep it/ }).click()
  const kept = frame.locator('.ln.inst')
  await expect(kept).toContainText('instead: find out why the test fails before touching it')
  await expect(kept).toContainText('When a test fails after your change and you are about to edit the test')

  // The next session, with that line: written under a step that's no moment of its own, it's found by words, so the session starts with it; filled out from the agent's own file.
  const vat = `vat-${browserName}-${Date.now()}`
  play(me(), vat, VAT, { file: true })
  await page.goto('/#/log')
  await page.getByRole('link', { name: /Add a column for VAT/ }).first().click()
  const second = page.getByRole('article', { name: /Add a column for VAT/ })
  await expect(second.locator('.tab.note')).toContainText('2 reminders')
  const all = second.locator('.ln[data-n]')
  const texts = await all.locator('.c').allInnerTexts()
  expect(texts[0]).toMatch(/^kelve: When a test fails after your change/)
  expect(texts.some((t) => t.startsWith('think: The test I didn’t write expects two columns.'))).toBe(true)
  await expect(second).not.toContainText('Only what kelve saw of it.')
  await second.getByRole('button', { name: 'Only the reminders' }).click()
  await expect(all.first()).toContainText('kelve:')
  expect(await all.count()).toBeLessThan(texts.length)
  // Play and pause, on the picture.
  await second.getByRole('button', { name: 'Play' }).click()
  await expect(second.getByRole('button', { name: 'Pause' })).toBeVisible()
  await second.getByRole('button', { name: 'Pause' }).click()
  await expect(second.getByRole('button', { name: 'Play' })).toBeVisible()
  await api(page, 'POST', '/api/settings/model', { key: '' })
})

test('the quarters: its name, who it is, a look tried on and kept, and a line taken out', async ({ page }) => {
  await signInHome(page)
  await api(page, 'POST', '/api/settings/model', { key: '' })
  await api(page, 'PUT', '/api/persona/character', { character: '' })
  await page.goto('/#/quarters')
  let room = page.getByRole('region', { name: 'Quarters' })
  // Its name, written in place.
  const name = room.getByRole('textbox', { name: 'Its name' })
  await name.fill('Kit')
  await name.press('Enter')
  await expect(room.getByRole('button', { name: 'Change how Kit looks' })).toBeVisible()
  expect((await api(page, 'GET', '/api/persona')).name).toBe('Kit')

  // Who is Kit? Its file opens from the quarters, and only there: the sandbox has none.
  const areas = await api(page, 'GET', '/api/areas')
  expect(areas.map((a: { title: string }) => a.title)).toEqual(['Start here', 'Bigger changes'])
  await room.getByRole('link', { name: 'Who is Kit?' }).click()
  await expect(page).toHaveURL(/#\/quarters\/who$/)
  const file = page.getByRole('article', { name: 'Who is Kit?' })
  await expect(file.getByRole('link', { name: 'character.txt' })).toBeVisible()
  await expect(file.getByRole('button', { name: /Run/ })).toHaveCount(0)
  await expect(page.locator('.ed-ta')).toBeFocused()
  expect(await page.locator('.ed-ta').inputValue()).toMatch(/^# Who is Kit\? Answer any, skip any\.\nvoice: \n/)
  await page.keyboard.type('Right then.')
  // Kept as it's written: it's the character now.
  await expect.poll(async () => (await api(page, 'GET', '/api/persona')).character).toContain('a thing it always says: Right then.')
  await page.getByRole('banner').getByRole('link', { name: 'Quarters' }).click()
  await expect(page).toHaveURL(/#\/quarters$/)
  room = page.getByRole('region', { name: 'Quarters' })

  // Its voice shows here, and the words a session starts with carry it.
  await api(page, 'PUT', '/api/persona/character', { character: '# Who is Kit? Answer any, skip any.\nvoice: dry, few words\nhumour: deadpan' })
  await expect(room.locator('.whois')).toContainText('dry, few words; deadpan')
  await room.getByRole('button', { name: 'The words kelve gives your agent' }).click()
  await expect(room.locator('.told pre')).toContainText('humour: deadpan')

  // A look: the key asked for there, then drawn, put back by escape, and kept.
  await room.getByRole('button', { name: 'Change how Kit looks' }).click()
  await expect(room.getByText('Drawing Kit needs your Anthropic key.')).toBeVisible()
  await room.getByRole('textbox', { name: 'Your Anthropic API key' }).fill(KEY)
  await room.getByRole('button', { name: /Keep it/ }).click()
  const what = room.getByRole('textbox', { name: 'How it should look' })
  await what.fill('a small blue robot with round eyes')
  await what.press('Enter')
  await expect(room.getByRole('button', { name: /Put it back/ })).toBeVisible()
  expect((await api(page, 'GET', '/api/persona')).look.colours[0]).toBe('#4d8fe0')
  await page.keyboard.press('Escape')
  await expect(what).toHaveCount(0)
  await expect.poll(async () => (await api(page, 'GET', '/api/persona')).look).toBeNull()
  // A click outside closes it too.
  await room.getByRole('button', { name: 'Change how Kit looks' }).click()
  await page.mouse.click(5, 600)
  await expect(what).toHaveCount(0)
  await room.getByRole('button', { name: 'Change how Kit looks' }).click()
  await what.fill('a small blue robot with round eyes')
  await what.press('Enter')
  await room.getByRole('button', { name: /Keep it/ }).click()
  await expect(what).toHaveCount(0)
  expect((await api(page, 'GET', '/api/persona')).look.colours[0]).toBe('#4d8fe0')

  // The line instead made: its trait, opened to the sentence, where it came from and their words; then taken out.
  await room.getByRole('button', { name: 'Reads a failing test first' }).click()
  await expect(room.locator('.found')).toContainText('find out why the test fails before touching it')
  await expect(room.locator('.found').getByRole('link', { name: 'The log' })).toBeVisible()
  await room.getByRole('button', { name: 'Take it out' }).click()
  await expect(room.getByText('Nothing learnt yet.')).toBeVisible()
  await api(page, 'PUT', '/api/persona/name', { name: 'Pip' })
  await api(page, 'PUT', '/api/persona/look', { look: null, described: '' })
  await api(page, 'PUT', '/api/persona/character', { character: '' })
})
