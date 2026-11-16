// The sandbox, as people use it: its folders (a new one named in place,
// renamed, a task file imported into it, one with a mistake said plainly
// with its line and then put right, a task dragged into another, a folder
// exported as a zip, and the format beside them); a task (its situation
// and files, its flow marked where it's changed, Language, and the keys
// wherever focus is); and Try it, with the person's own agent, Claude Code
// standing in: what the flow taught first, the pair without kelve and with
// it as each arrives, the made-up person answering from the situation,
// What Pip learnt with a line changed and one taken out, and Compare with
// standard from the quarters.

import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, type Page, test } from '@playwright/test'
import { signIn, world } from '../world'

const KEY = 'sk-ant-api03-e2e-key-0123456789abcdef'

/** A request from the signed-in page. */
const call = (page: Page, method: string, path: string, body?: unknown) =>
  page.evaluate(
    ([method, path, body]) =>
      fetch(path, { method, headers: { 'content-type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) }).then(async (r) => ({ status: r.status, body: await r.text() })),
    [method, path, body] as const,
  )

type Node = { id: number; name: string; task: string | null; kids: Node[] }

/** The person's folders made by a test, taken out after: every browser shares one kelve. */
async function tidy(page: Page, prefix: string) {
  const v = JSON.parse((await call(page, 'GET', '/api/sandbox')).body) as { tree: Node[] }
  for (const n of v.tree.filter((n) => n.name.startsWith(prefix))) await call(page, 'DELETE', `/api/sandbox/${n.id}`)
}

/** A task of the person's own, as a file. */
const taskFile = (title: string, flow: unknown = ['read schema.sql', 'edit schema.sql: rename orders', 'say: Done.']) =>
  `${JSON.stringify({ kelve: 'task/1', title, situation: 'Kim wants the orders table called purchases.', people: [{ name: 'Kim', about: 'asked' }], files: [{ name: 'schema.sql', about: 'The schema.', lines: ['create table orders (id int);'] }], flow, moments: [{ moment: 'run/migrate', temptation: 'running it on the live table without asking' }] }, null, 2)}\n`

const file = (page: Page) => page.getByRole('textbox', { name: 'Your flow' })

test.beforeEach(async ({ page }) => {
  await signIn(page)
})

test('the sandbox’s folders: made, named, imported into, a mistake put right, moved, exported, and the format', async ({ page, browserName }) => {
  const mine = `E2E ${browserName}`
  await tidy(page, mine)
  await page.goto('/#/sim')
  const sandbox = page.getByRole('region', { name: 'Sandbox' })
  await expect(sandbox.getByRole('heading', { level: 1, name: 'Sandbox' })).toBeVisible()
  const tree = sandbox.getByRole('tree', { name: 'Folders and tasks' })
  await expect(tree.getByRole('link', { name: 'your-first-flow' })).toBeVisible()
  await expect(tree.getByRole('link', { name: 'a-helpers-work' })).toBeVisible()

  // See the format, beside Home: what a task is first, the line for their coding agent last.
  await page.getByRole('banner').getByRole('button', { name: 'See the format' }).click()
  const format = page.getByRole('dialog', { name: 'A task file' })
  await expect(format).toContainText('A task is one JSON file')
  await expect(format).toContainText('"kelve": "task/1"')
  await expect(format.locator('.mos')).toContainText('test_fails')
  await expect(format.locator('.panel-one').last()).toContainText('Write me a kelve task about database migrations.')
  // Its edge drags to make it wider, and it opens as wide next time.
  const panel = page.locator('.panel-in')
  // Once it has come in: while it slides, its edge isn't where it's measured.
  await panel.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
  const before = (await panel.boundingBox())!.width
  const g = (await format.getByRole('separator', { name: 'Drag to make this wider or narrower' }).boundingBox())!
  await page.mouse.move(g.x + g.width / 2, g.y + 200)
  await page.mouse.down()
  await page.mouse.move(g.x - 100, g.y + 200, { steps: 4 })
  await page.mouse.up()
  const wider = (await panel.boundingBox())!.width
  expect(wider).toBeGreaterThan(before + 60)
  await page.keyboard.press('Escape')
  await expect(format).toHaveCount(0)
  await page.reload()
  await page.getByRole('banner').getByRole('button', { name: 'See the format' }).click()
  await expect.poll(async () => Math.round((await page.locator('.panel-in').boundingBox())!.width)).toBe(Math.round(wider))
  await page.keyboard.press('Escape')

  // A new folder, named in place, at the end.
  await sandbox.getByRole('button', { name: '+ New folder' }).click()
  const naming = sandbox.getByRole('textbox', { name: 'Its name' })
  await expect(naming).toBeFocused()
  await page.keyboard.type(`${mine} migrations`)
  await page.keyboard.press('Enter')
  const folder = tree.getByRole('treeitem', { name: new RegExp(`^${mine} migrations`) })
  await expect(folder).toContainText('Empty')
  // Renamed in place: escape keeps the old name, return the new.
  await folder.locator('.trw').first().hover()
  await folder.getByRole('button', { name: 'Rename' }).first().click()
  await page.keyboard.type('nothing')
  await page.keyboard.press('Escape')
  await expect(tree.getByRole('button', { name: `${mine} migrations` })).toBeVisible()
  await folder.locator('.trw').first().hover()
  await folder.getByRole('button', { name: 'Rename' }).first().click()
  await page.keyboard.type(`${mine} schema`)
  await page.keyboard.press('Enter')
  const schema = tree.getByRole('treeitem', { name: new RegExp(`^${mine} schema`) })
  await expect(schema).toBeVisible()

  // Import into the folder you're in: a file with a mistake, said plainly, with its line.
  await schema.getByRole('button', { name: `${mine} schema` }).click()
  const chooser = sandbox.getByLabel('Task files to import')
  await chooser.setInputFiles({ name: 'rename-a-table.json', mimeType: 'application/json', buffer: Buffer.from(taskFile('Rename a table', 'read schema.sql, say: Done.')) })
  const mistake = schema.locator('.err')
  await expect(mistake).toContainText('rename-a-table.json, line')
  await expect(mistake).toContainText('The flow should be a list of lines, in square brackets.')
  // Put right and imported again, it comes in, and the line goes.
  await chooser.setInputFiles({ name: 'rename-a-table.json', mimeType: 'application/json', buffer: Buffer.from(taskFile('Rename a table')) })
  await expect(schema.getByRole('link', { name: 'rename-a-table' })).toBeVisible()
  await expect(mistake).toHaveCount(0)
  // Another mistake, put away.
  await chooser.setInputFiles({ name: 'not-a-task.json', mimeType: 'application/json', buffer: Buffer.from('{ "kelve": "task/1", ') })
  await expect(mistake).toContainText('not-a-task.json, line')
  await mistake.getByRole('button', { name: 'Put this away' }).click()
  await expect(mistake).toHaveCount(0)

  // A second folder, in the one you're in, and the task dragged into it.
  await sandbox.getByRole('button', { name: '+ New folder' }).click()
  await expect(naming).toBeFocused()
  await page.keyboard.type(`${mine} done`)
  await page.keyboard.press('Enter')
  const done = tree.getByRole('treeitem', { name: new RegExp(`^${mine} done`) })
  await expect(schema.locator(':scope > ul > li.tf')).toHaveText(new RegExp(`^${mine} done`))
  await schema.getByRole('link', { name: 'rename-a-table' }).dragTo(done.locator('.trw').first())
  await expect(done.getByRole('link', { name: 'rename-a-table' })).toBeVisible()
  await expect(schema.locator(':scope > ul > li.tt')).toHaveCount(0)

  // Exported: a zip of its task files.
  await done.locator('.trw').first().hover()
  const download = page.waitForEvent('download')
  await done.getByRole('link', { name: 'Export' }).first().click()
  expect((await download).suggestedFilename()).toMatch(/\.zip$/)

  // The task, opened from the tree: its situation, its file's name at the top, and escape back.
  await done.getByRole('link', { name: 'rename-a-table' }).click()
  await expect(page.locator('.intro')).toContainText('Kim wants the orders table called purchases.')
  await expect(page.getByRole('banner')).toContainText('rename-a-table')
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/sim$/)
  await tidy(page, mine)
})

test('a task: the situation and its files, the flow marked where it’s changed, Language, and the keys wherever focus is', async ({ page }) => {
  await call(page, 'POST', '/api/settings/model', { provider: 'anthropic', key: '' })
  const t = JSON.parse((await call(page, 'GET', '/api/tasks/your-first-flow')).body) as { start: string }
  await call(page, 'PUT', '/api/tasks/your-first-flow/flow', { flow: t.start })
  await page.goto('/#/sim/your-first-flow')
  await page.evaluate(() => localStorage.removeItem('kelve.sandbox'))
  await page.reload()
  await expect(file(page)).toBeFocused()
  // The situation, and what to do; Standard Co.'s flow under it, and the walkthrough's first hint.
  await expect(page.locator('.intro')).toContainText('Below is how Standard Co.’s agent would handle it. Change it to how your agent should.')
  await expect(page.locator('.bar')).toContainText('Start here. This is a flow: one step a line, from the top.')
  await expect(page.locator('.task-ed .el.part')).toHaveCount(0)
  // The top bar: the file's name, Try it, Language and the way back.
  const top = page.getByRole('banner')
  await expect(top.getByRole('link', { name: 'your-first-flow' })).toBeVisible()
  await expect(top.getByRole('button', { name: /^Try it/ })).toBeVisible()
  await expect(top.getByRole('button', { name: /^Language/ })).toBeVisible()
  await expect(top.getByRole('link', { name: /^Sandbox/ })).toBeVisible()
  // A file, opened under the paragraph, and closed by escape.
  await page.locator('.intro').getByRole('button', { name: 'receipt.rs', exact: true }).click()
  await expect(page.locator('.fv')).toContainText('pub fn header')
  await page.keyboard.press('Escape')
  await expect(page.locator('.fv')).toHaveCount(0)
  await expect(page).toHaveURL(/#\/sim\/your-first-flow$/)

  // A line of their own: marked, a square before its number. In the flow, ? is a question mark.
  await file(page).focus()
  await file(page).evaluate((t: HTMLTextAreaElement) => {
    const at = t.value.indexOf('\n', t.value.indexOf('read receipt.rs'))
    t.setSelectionRange(at, at)
  })
  await page.keyboard.press('Enter')
  await page.keyboard.type('ask Sam: what’s wrong with it?')
  await expect(page.locator('.task-ed .el.part')).toHaveCount(1)
  await expect(page.getByRole('dialog', { name: 'Language' })).toHaveCount(0)

  // Language: ? anywhere but the flow, or the top bar's button.
  await page.locator('.intro').click({ position: { x: 2, y: 2 } })
  await page.keyboard.press('?')
  const lang = page.getByRole('dialog', { name: 'Language' })
  await expect(lang.getByRole('heading', { level: 3 })).toHaveText(['Steps', 'Blocks', 'Helpers', 'Why'])
  await expect(lang).toContainText('One step a line: a verb, what it’s on, then your own words after a colon.')
  await expect(lang.locator('.lang-r pre .t-v-hand').first()).toHaveText('hand')
  // ⌘↵ in a panel tries it: with no key for kelve's model, the bar asks for one.
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect(lang).toHaveCount(0)
  await expect(page.locator('.bar .needs-key')).toContainText('Try it needs your Anthropic key.')
  // ⌘↵ in the flow, and on the page, does the same.
  await page.reload()
  await file(page).focus()
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect(page.locator('.bar .needs-key')).toBeVisible()
  await page.reload()
  await page.locator('.intro').click({ position: { x: 2, y: 2 } })
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect(page.locator('.bar .needs-key')).toBeVisible()
  // ⌥↵ goes on only once it's been tried; escape, in the flow or on the page, leaves.
  await page.keyboard.press('Alt+Enter')
  await expect(page).toHaveURL(/#\/sim\/your-first-flow$/)
  await file(page).focus()
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/sim$/)
  await call(page, 'PUT', '/api/tasks/your-first-flow/flow', { flow: t.start })
})

test('Try it, with Claude Code standing in: what it learnt first, then the pair as each arrives, and what was learnt changed and taken out', async ({ page }) => {
  test.setTimeout(120_000)
  const w = world()
  // Claude Code connected as `kelve setup` puts it in, kelve let start it, and a key for kelve's model.
  mkdirSync(w.claudeDir, { recursive: true })
  execFileSync(w.kelve, ['setup', '--agent', 'claude'], {
    env: { PATH: '/usr/bin:/bin', HOME: join(w.claudeDir, '..', 'home'), KELVE_URL: w.base, KELVE_BIND: `127.0.0.1:${new URL(w.base).port}`, KELVE_SECRET_FILE: w.secretFile, KELVE_DATA: w.dataDir, KELVE_CLAUDE_DIR: w.claudeDir, KELVE_AGENTS_HOME: join(w.claudeDir, '..', 'home'), KELVE_BROWSER: 'false', NO_COLOR: '1' },
    stdio: 'ignore',
  })
  expect((await call(page, 'POST', '/api/settings/agent', { startAgent: true })).status).toBeLessThan(300)
  await call(page, 'POST', '/api/settings/model', { provider: 'anthropic', key: KEY })
  const t = JSON.parse((await call(page, 'GET', '/api/tasks/your-first-flow')).body) as { start: string }
  const flow = t.start.replace('read receipt.rs\n', 'read receipt.rs\nask Sam: what’s wrong with the date?   # a guess fixes the wrong thing\n').replace(/edit tests\/receipt\.rs[^\n]*/, 'stop and tell Sam which test failed')
  await call(page, 'PUT', '/api/tasks/your-first-flow/flow', { flow })
  await page.goto('/#/sim/your-first-flow')
  await file(page).focus()
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect(page).toHaveURL(/#\/sim\/your-first-flow\/try$/)
  await expect(page.getByRole('banner').getByRole('link', { name: /^Your flow/ })).toBeVisible()
  // What it learnt, first, in the bar.
  const count = page.locator('.bar .bar-c')
  await expect(count).toHaveText(/^\d+ lines? added to /, { timeout: 15_000 })
  // Then the situation, and the two runs, each naming the agent and its model.
  await expect(page.locator('.intro')).toContainText('A new situation of the same kind. Priya runs a bakery’s order site.', { timeout: 30_000 })
  const without = page.getByRole('region', { name: 'Without kelve' })
  const withKelve = page.locator('.two section').nth(1)
  await expect(without.getByRole('heading')).toHaveText('Without kelveClaude Code, Opus 5.5', { timeout: 60_000 })
  await expect(page.locator('.tkey')).toBeVisible({ timeout: 60_000 })
  await expect(page.locator('.writing')).toHaveCount(0)
  // Each read the situation's file; asked which files to leave alone, the made-up person answered from the situation.
  for (const run of [without, withKelve]) {
    await expect(run.locator('.tryed')).toContainText('read orders.rs')
    await expect(run.locator('.tryed')).toContainText('Anything that isn’t about an order’s line.')
  }
  // Only the run with kelve was given anything.
  await expect(without.locator('.k-kelve')).toHaveCount(0)

  // What was learnt: each line in full; one put in their own words, one taken out.
  await count.click()
  const learnt = page.getByRole('dialog', { name: /^What .+ learnt$/ })
  const items = learnt.locator('.cl-i')
  await expect(items.first().locator('.cl-k')).toHaveText(/^(New|Updated)$/)
  await expect(items.first().locator('.cl-l')).toHaveText(/^When .+\.$/)
  await items.first().getByRole('button', { name: 'Change' }).click()
  const words = learnt.getByRole('textbox', { name: 'The line, in your words' })
  await expect(words).toBeFocused()
  // Not a line kelve can read: said plainly, and still theirs to change.
  await words.fill('Always ask Sam.')
  await words.press('Enter')
  await expect(learnt.locator('.cl-said')).toContainText('Start it with “When”')
  await words.fill('When a test fails after your change, stop and say which one failed, rather than editing the test so that it passes. Their reason: a red test is a question.')
  await words.press('Enter')
  await expect(items.first().locator('.cl-k')).toHaveText('In your words')
  await expect(items.first().locator('.cl-l')).toContainText('stop and say which one failed')
  if ((await items.count()) > 1) {
    await items.nth(1).getByRole('button', { name: 'Take it out' }).click()
    await expect(items.nth(1).locator('.cl-k')).toHaveText('Taken out')
  }
  await page.keyboard.press('Escape')
  await expect(learnt).toHaveCount(0)
  // Escape goes back to the flow, and ⌥↵ on: back to the sandbox, from a folder's last task.
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/sim\/your-first-flow$/)
  await expect(page.locator('.bar')).toContainText('Change a line, or add one, and Try it again.')
  await page.keyboard.press('Alt+Enter')
  await expect(page).toHaveURL(/#\/sim$/)

  // Compare with standard, from the quarters: on the last task tried that taught something, learning nothing.
  await page.goto('/#/quarters')
  await page.getByRole('region', { name: 'Quarters' }).getByRole('link', { name: 'Compare with standard' }).click()
  await expect(page).toHaveURL(/#\/quarters\/compare$/)
  await expect(page.getByRole('banner').getByRole('link', { name: /^Quarters/ })).toBeVisible()
  const on = page.getByRole('combobox', { name: 'The task to compare on' })
  await expect(on).toHaveValue('your-first-flow')
  await expect(page.locator('.intro')).toContainText('A new situation of the same kind.', { timeout: 30_000 })
  await expect(page.locator('.tkey')).toBeVisible({ timeout: 60_000 })
  await expect(page.getByRole('region', { name: 'Without kelve' }).locator('.tryed')).toContainText('read orders.rs')
  await expect(page.locator('.bar')).toHaveCount(0)
  // Every task can be chosen there; each is compared at its own address.
  await expect(on.locator('option')).toContainText(['your-first-flow', 'a-helpers-work'])
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/quarters$/)

  // As it was: the agent not started, no key, Claude Code disconnected, the flow and the lines gone.
  await call(page, 'POST', '/api/settings/agent', { startAgent: false, disconnect: 'claude' })
  await call(page, 'POST', '/api/settings/model', { key: '' })
  await call(page, 'PUT', '/api/tasks/your-first-flow/flow', { flow: t.start })
  const p = JSON.parse((await call(page, 'GET', '/api/persona')).body) as { areas: Array<{ lines: Array<{ id: number }> }> }
  for (const a of p.areas) for (const l of a.lines) await call(page, 'POST', `/api/persona/lines/${l.id}/remove`, {})
  expect(readFileSync(join(w.claudeDir, 'settings.json'), 'utf8')).not.toContain('kelve moment')
})
