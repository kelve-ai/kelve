// The sandbox, as people use it, by keyboard: it opens on its areas; the
// tutorial is written through every lesson, each one's comments coming
// into the file as the last is done, to its end, where kelve asks for a key
// to learn and shows what the agent learnt; and the task, run with the Run
// button, stops on the failing test, its offered block is kept, and it runs
// to its end and beside Standard's.

import { expect, type Page, test } from '@playwright/test'
import { signIn } from '../world'

/** A request from the signed-in page. */
const call = (page: Page, method: string, path: string, body?: unknown) =>
  page.evaluate(
    ([method, path, body]) =>
      fetch(path, { method, headers: { 'content-type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) }).then(async (r) => ({ status: r.status, body: await r.text() })),
    [method, path, body] as const,
  )

/** A task's file as it opens new: every browser shares one kelve. */
async function fresh(page: Page, id: string) {
  const t = JSON.parse((await call(page, 'GET', `/api/tasks/${id}`)).body) as { start: string }
  await call(page, 'PUT', `/api/tasks/${id}/flow`, { flow: t.start })
}

const file = (page: Page) => page.getByRole('textbox', { name: /: the file$/ })
const text = (page: Page) => file(page).inputValue()
const run = (page: Page) => page.keyboard.press('ControlOrMeta+Enter')
/** The caret to the end of the file. */
const toEnd = (page: Page) => file(page).evaluate((t: HTMLTextAreaElement) => t.setSelectionRange(t.value.length, t.value.length))
/** The caret to the end of the line that has these words. */
const toLineWith = (page: Page, words: string) =>
  file(page).evaluate((t: HTMLTextAreaElement, w) => {
    const at = t.value.indexOf(w)
    const end = t.value.indexOf('\n', at)
    t.setSelectionRange(end, end)
  }, words)

test.beforeEach(async ({ page }) => {
  await signIn(page)
})

test('the sandbox opens on its areas, Start here first, and a task with the explorer folded', async ({ page }) => {
  await page.goto('/#/sim')
  await expect(page.getByRole('heading', { level: 1, name: 'Sandbox' })).toBeVisible()
  const areas = page.getByRole('navigation', { name: 'The areas' })
  await expect(areas.locator('.aname').first()).toHaveText('Start here')
  await areas.getByRole('link', { name: 'Start here' }).click()
  await expect(page).toHaveURL(/#\/sim\/your-first-flow$/)
  const path = page.getByRole('button', { name: /^Start here, first steps: show the files$/ })
  await expect(path).toHaveAttribute('aria-expanded', 'false')
  await path.click()
  const tasks = page.getByRole('complementary', { name: 'Tasks' })
  await expect(tasks.getByRole('link', { name: 'your-first-flow' })).toHaveAttribute('aria-current', 'page')
  // One area, Start here, and its one task.
  await expect(tasks.locator('.xh')).toHaveText([/Start here$/])
  await expect(tasks.locator('.xf')).toHaveCount(1)
  // Find a task, across every folder.
  await tasks.getByRole('textbox', { name: 'Find a task' }).fill('receipts')
  await expect(tasks.locator('.xf').first()).toContainText('your-first-flow')
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/sim\/your-first-flow$/)
  // As left: open.
  await expect(page.getByRole('button', { name: /show the files$/ })).toHaveAttribute('aria-expanded', 'true')
  await page.getByRole('button', { name: /show the files$/ }).click()
  // Escape leaves the file, then the task.
  await file(page).focus()
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/sim$/)
})

test('the tutorial, written by keyboard, a lesson at a time, to its end and what the agent learnt', async ({ page }) => {
  await call(page, 'POST', '/api/settings/model', { provider: 'anthropic', key: '' })
  await fresh(page, 'your-first-flow')
  await page.goto('/#/sim/your-first-flow')
  await expect(file(page)).toBeFocused()
  expect(await text(page)).toContain('# Dot does what you write, a step a line. Start with: read receipt.rs')
  // A file with nothing in it offers Standard's first step at once: tab takes it.
  await expect(page.locator('.ed-hl .gs:not(.tip)')).toHaveText(/^read receipt\.rs/)
  await page.keyboard.press('Tab')
  await run(page)
  const out = page.locator('.out')
  await expect(out).toContainText('read')
  // The next lesson comes in under it, and the caret goes below.
  await expect.poll(() => text(page)).toContain('# Not sure what Sam means? Ask: ask Sam: …\n')
  await page.keyboard.type('ask Sam: what is wrong with it?')
  await run(page)
  await expect(out).toContainText('It shows the month first')
  await expect.poll(() => text(page)).toContain('# Now change it: edit receipt.rs: …')
  await page.keyboard.type('edit receipt.rs: write the day first')
  await run(page)
  // It stops on the failing test, and offers Standard's block, with the lesson for it.
  await expect(out).toContainText('Your flow has nothing for this.')
  await expect(page.locator('.el.gh')).toHaveCount(3)
  await expect.poll(() => text(page)).toContain('# Something happened your flow didn')
  await page.keyboard.press('Tab')
  await expect(page.locator('.el.gh')).toHaveCount(0)
  expect(await text(page)).toContain('when a test fails:\n    edit tests/receipt.rs: expect the new date\n    run the tests')
  await expect.poll(() => text(page)).toContain('# Say why after a #. kelve keeps your reasons.')
  await toLineWith(page, 'write the day first')
  await page.keyboard.type('   # people here read the day first')
  await expect.poll(() => text(page)).toContain('# Finish by telling Sam: say: …')
  await toEnd(page)
  await page.keyboard.type('say: Done. The day comes first now.')
  await run(page)
  // The end: Sam, and Sam to Standard's.
  await expect(page.locator('.oreply').first()).toContainText('Sam')
  await expect(page.locator('.oreply.std')).toContainText('to Standard’s')
  // Learning needs the key, asked for right there; given, it learns.
  const ask = page.locator('.needs-key')
  await expect(ask).toContainText('needs your Anthropic key')
  await ask.getByRole('textbox').fill('sk-ant-api03-e2e-key-0123456789abcdef')
  await page.keyboard.press('Enter')
  const learnt = page.locator('.learnt')
  await expect(learnt.locator('.tr').first()).toBeVisible()
  await expect(learnt.locator('.tr span').first()).toHaveText(/^When .+\.$/)
  // Start here is the only task: there's no next.
  await expect(page.getByRole('link', { name: /^Next:/ })).toHaveCount(0)
  await call(page, 'POST', '/api/settings/model', { key: '' })
})

test('a run stops on the failing test, keeps the block offered, and runs to its end, beside Standard’s', async ({ page }) => {
  await fresh(page, 'your-first-flow')
  await page.goto('/#/sim/your-first-flow')
  await expect(file(page)).toBeFocused()
  await page.keyboard.type('read receipt.rs')
  await page.keyboard.press('Enter')
  await page.keyboard.type('edit receipt.rs: write the day first')
  await page.keyboard.press('Enter')
  await page.keyboard.type('say: Done.')
  await page.getByRole('button', { name: /^Run/ }).click()
  await expect(page.locator('.out')).toContainText('Your flow has nothing for this.')
  await expect(page.locator('.el.gh').first()).toContainText('when a test fails:')
  // Keep it, from its button, as on a phone; or tab, at the keyboard.
  await page.keyboard.press('Tab')
  await run(page)
  await expect(page.locator('.out')).toContainText(/Handled by your flow, line \d+\./)
  await expect(page.locator('.oreply').first()).toContainText('Sam')
  // Beside Standard's, lines matched; a line of yours goes back to the file.
  await page.getByRole('link', { name: 'Beside Standard’s' }).click()
  await expect(page.locator('.dif .dr.same').first()).toContainText('read receipt.rs')
  await page.locator('.dif a.dc', { hasText: 'say: Done.' }).click()
  await expect(file(page)).toBeFocused()
  expect(await file(page).evaluate((t: HTMLTextAreaElement) => t.value.slice(0, t.selectionStart).split('\n').pop())).toBe('say: Done.')
})
