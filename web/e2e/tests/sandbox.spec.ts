// The sandbox, as people use it, by keyboard: it opens on its folders; the
// tutorial opens on Standard Co.'s flow, runs it, and is made theirs a step at
// a time, each line they change marked, to its end, where kelve asks for a
// key to learn and shows what it learnt, noted beside the parts it kept;
// and the task,
// written from nothing and run with the Run button, stops on the failing
// test, its offered block is kept, and it runs to its end and beside
// Standard Co.'s.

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

test.beforeEach(async ({ page }) => {
  await signIn(page)
})

test('the sandbox opens on its folders, Start here first, and a task with the explorer folded', async ({ page }) => {
  await page.goto('/#/sim')
  await expect(page.getByRole('heading', { level: 1, name: 'Sandbox' })).toBeVisible()
  const areas = page.getByRole('navigation', { name: 'The areas' })
  await expect(areas.locator('.aname').first()).toHaveText('Start here')
  await areas.getByRole('link', { name: 'Start here' }).click()
  await expect(page).toHaveURL(/#\/sim\/your-first-flow$/)
  const path = page.getByRole('button', { name: /^Start here: show the files$/ })
  await expect(path).toHaveAttribute('aria-expanded', 'false')
  await path.click()
  const tasks = page.getByRole('complementary', { name: 'Tasks' })
  await expect(tasks.getByRole('link', { name: 'your-first-flow' })).toHaveAttribute('aria-current', 'page')
  // kelve's own folders, Start here open with its one task, and nothing marked done.
  await expect(tasks.locator('.xh')).toHaveText([/Start here$/, /Bigger changes$/])
  await expect(tasks.locator('.xf')).toHaveCount(1)
  await expect(tasks.locator('.xm.done')).toHaveCount(0)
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

test('the tutorial: Standard Co.’s flow run, made theirs a step at a time, each change marked, to what kelve learns', async ({ page }) => {
  await call(page, 'POST', '/api/settings/model', { provider: 'anthropic', key: '' })
  await fresh(page, 'your-first-flow')
  await page.goto('/#/sim/your-first-flow')
  await page.evaluate(() => localStorage.removeItem('kelve.sandbox'))
  await page.reload()
  await expect(file(page)).toBeFocused()
  // It opens on Standard Co.'s flow, with the first step over it: run it.
  expect(await text(page)).toMatch(/^read receipt\.rs\n[\s\S]*\nsay: Done\.\n$/)
  const guide = page.getByRole('region', { name: /^Step \d of 5$/ })
  await expect(guide).toHaveAccessibleName('Step 1 of 5')
  await expect(guide.getByRole('heading')).toHaveText('This is a flow')
  // Nothing in it is changed yet.
  await expect(page.locator('.el.part')).toHaveCount(0)
  await run(page)
  const out = page.locator('.out')
  await expect(out).toContainText('Handled by your flow')
  await expect(page.locator('.learnt')).toContainText('Nothing yet: it’s the flow the task started with.')
  // No key is asked for: there's nothing to learn.
  await expect(page.locator('.needs-key')).toHaveCount(0)
  // Each next step puts its lines in with a press, and they're marked as changed.
  await expect(guide).toHaveAccessibleName('Step 2 of 5')
  await guide.getByRole('button', { name: /^Put it in/ }).click()
  expect(await text(page)).toContain('read receipt.rs\nask Sam: what\'s wrong with the date?\n')
  await expect(page.locator('.el.part')).toHaveCount(1)
  await expect(page.locator('.pn')).toHaveCount(0)
  await expect(guide).toHaveAccessibleName('Step 3 of 5')
  await guide.getByRole('button', { name: /^Put it in/ }).click()
  expect(await text(page)).toContain('when a test fails:\n    read it first   # it may be right\n')
  await expect(guide).toHaveAccessibleName('Step 4 of 5')
  // Any wording counts: a before block of their own.
  await file(page).evaluate((t: HTMLTextAreaElement) => {
    const at = t.value.indexOf('say: Done.')
    t.setSelectionRange(at, at)
  })
  await page.keyboard.insertText('before saying done:\n    print a real receipt\n\n')
  await expect(guide).toHaveAccessibleName('Step 5 of 5')
  await guide.getByRole('button', { name: /^Put it in/ }).click()
  expect(await text(page)).toContain("say: Done, day first now. I haven't checked old receipts.")
  await guide.getByRole('button', { name: /^Run/ }).click()
  // The end: the last say, and nothing on how the flow did; the guide is done.
  await expect(page.locator('.out .or').last()).toContainText('day first now')
  await expect(guide).toHaveCount(0)
  // What kelve learns, as they Try it: on the key asked for right there, its lines, each noted beside the part it came from.
  const learnt = page.locator('.learnt')
  await expect(learnt.locator('.how')).toContainText('your real coding agent')
  await learnt.getByRole('button', { name: 'Try it' }).click()
  const ask = page.locator('.needs-key')
  await expect(ask).toContainText('needs your Anthropic key')
  await ask.getByRole('textbox').fill('sk-ant-api03-e2e-key-0123456789abcdef')
  await page.keyboard.press('Enter')
  await expect(learnt.locator('.tr').first()).toBeVisible()
  await expect(learnt.locator('.tr span').first()).toHaveText(/^When .+\.$/)
  await expect(page.locator('.pn')).toHaveText(['kelve learns from this', 'kelve learns from this'])
  // Then the pair: with no yes to start their agent, said so, and their
  // model in kelve's own agent, both ways.
  await expect(learnt.locator('.pair')).toContainText('Your model, in kelve’s own agent:', { timeout: 15_000 })
  await expect(learnt.locator('.pair')).toContainText('steps without kelve')
  // What's next: the first task in the next folder.
  await expect(page.getByRole('link', { name: /^Next:/ })).toHaveText('Next: A helper’s work')
  await call(page, 'POST', '/api/settings/model', { key: '' })
})

test('a run stops on the failing test, keeps the block offered, and runs to its end, beside Standard Co.’s', async ({ page }) => {
  // Written from nothing, rather than from Standard Co.'s flow.
  await call(page, 'PUT', '/api/tasks/your-first-flow/flow', { flow: '' })
  await page.goto('/#/sim/your-first-flow')
  await expect(file(page)).toBeFocused()
  await page.keyboard.type('read receipt.rs')
  await page.keyboard.press('Enter')
  await page.keyboard.type('edit receipt.rs: write the day first')
  await page.keyboard.press('Enter')
  await page.keyboard.type('say: Done.')
  // Run in the bar: the tutorial's own step has one too.
  await page.getByRole('button', { name: /^Run/ }).first().click()
  await expect(page.locator('.out')).toContainText('Your flow has nothing for this.')
  await expect(page.locator('.el.gh').first()).toContainText('when a test fails:')
  // Keep it, from its button, as on a phone; or tab, at the keyboard.
  await page.keyboard.press('Tab')
  await run(page)
  await expect(page.locator('.out')).toContainText(/Handled by your flow, line \d+\./)
  await expect(page.locator('.out .or').last()).toContainText('Done.')
  // Beside Standard Co.'s, lines matched; a line of yours goes back to the file.
  await page.getByRole('link', { name: 'Beside Standard Co.’s' }).click()
  await expect(page.locator('.dif .dr.same').first()).toContainText('read receipt.rs')
  await page.locator('.dif a.dc', { hasText: 'say: Done.' }).click()
  await expect(file(page)).toBeFocused()
  expect(await file(page).evaluate((t: HTMLTextAreaElement) => t.value.slice(0, t.selectionStart).split('\n').pop())).toBe('say: Done.')
})
