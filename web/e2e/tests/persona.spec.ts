// The loop, as people use it (boards Ways, LogA, AskA and DecideA): with no
// key for kelve's model, home asks for one; with one, work is handed over,
// and its decision log appears
// on home; a decision is corrected with the keyboard alone; the rule kelve's
// model writes from it shows on the persona's page with those words beneath it;
// a question is answered; and a rule is changed by typing over it. The
// person's agent is the stand-in (agent.ts), and kelve's model the stand-in
// model (model.ts), whose rule is always the same sentence.

import { expect, type Page, test } from '@playwright/test'
import { answer, type Job } from '../agent'
import { me, repo, secret, signIn, world } from '../world'

const KEY = 'sk-ant-api03-e2e-key-0123456789abcdef'
const caller = { agent: 'claude-code', model: 'stand-in', plan: 'pro' }
/** The stand-in model's rule, whatever it's given. */
const RULE = 'Ask before adding a dependency, and say what it saves.'

async function model(page: Page, key: string) {
  await page.request.post('/api/settings/model', { data: { provider: 'anthropic', key } })
}

/** The agent that handed the work over writes its account of it, as kelve asks. */
async function account(opened: number) {
  const w = world()
  const call = async <T,>(path: string, body: unknown): Promise<T> => {
    const res = await fetch(`${w.base}${path}`, {
      method: 'POST',
      headers: { authorization: `Bearer ${secret(w)}`, 'content-type': 'application/json' },
      body: JSON.stringify(body),
    })
    if (!res.ok) throw new Error(`kelve said no to ${path}: ${await res.text()}`)
    return (await res.json()) as T
  }
  for (let i = 0; i < 200; i++) {
    const job = await call<Job | { preparing: true } | null>('/api/agent/next', { ...caller, for: opened })
    if (!job || 'preparing' in job) {
      await new Promise((done) => setTimeout(done, 250))
      continue
    }
    await call('/api/agent/answer', { ...caller, for: opened, job: job.job, answer: answer(job), more: false })
    if (job.kind === 'account') return
  }
  throw new Error('kelve never asked for the account.')
}

test.afterEach(async ({ page }) => {
  // Every spec shares one kelve: the next starts with no key, as kelve was.
  await model(page, '')
})

test('the loop: the log appears, a correction becomes a rule, a question is answered, and a rule is changed by typing', async ({ page }) => {
  await signIn(page)
  await model(page, KEY)
  await page.goto('/#/')
  await page.reload()
  // Home is the one page: the header has no places, only kelve's name, Docs and Settings.
  await expect(page.getByRole('navigation', { name: 'kelve' })).toHaveCount(0)
  await expect(page.getByRole('link', { name: 'Settings', exact: true })).toBeVisible()
  await expect(page.getByRole('banner').getByRole('link', { name: 'Docs' })).toHaveCount(0)
  await expect(page.getByRole('region', { name: 'Personas' })).toBeVisible()

  // The agent hands its work over, and writes its account.
  const agent = me()
  await agent.hello()
  const opened = await agent.open({ what: 'change', path: repo(), title: 'Retries that back off', said: 'Each retry now waits twice as long as the last.' })
  await account(opened.id)

  // Home: the work, and the way into its log and its questions.
  await page.goto('/#/')
  await expect(page.getByRole('heading', { name: 'Your agent handed over retries that back off' })).toBeVisible({ timeout: 30_000 })
  await expect(page.getByRole('link', { name: /Look over what it decided/ })).toBeVisible({ timeout: 30_000 })

  // The log, by the keyboard alone: ↵ opens it, ↵ opens the decision in focus, typing corrects it.
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/log\/\d+$/)
  const handover = Number(/#\/log\/(\d+)/.exec(page.url())![1])
  await expect(page.getByText('Built it on the server')).toBeVisible()
  await page.keyboard.press('Enter')
  const line = page.getByRole('textbox', { name: 'What would you have done?' })
  await expect(line).toBeFocused()
  const words = `Ask me first. A server route is a dependency of its own, ${Date.now().toString(36)}.`
  await page.keyboard.type(words)
  await page.keyboard.press('Enter')
  await expect(page.getByText(words)).toBeVisible()
  // What the agent will now be told, once kelve's model has written the rule.
  await expect(page.getByText(`Your agent will now be told: ${RULE}`)).toBeVisible({ timeout: 30_000 })
  // Esc closes it, then goes home.
  await page.keyboard.press('Escape')
  await expect(page.getByText(words)).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/$/)

  // The persona that's on, opened from home by its key: the rule, and opened, the words that made it.
  await expect(page.getByLabel('Personas')).toContainText(/\d+ rules?, on/)
  await page.keyboard.press('1')
  await expect(page).toHaveURL(/#\/persona\/\d+$/)
  // The newest: every spec shares one kelve, whose model always writes this rule.
  const rule = page.locator('.s-rule', { hasText: RULE }).last()
  await expect(rule).toBeVisible()
  await rule.click()
  await expect(rule.getByText(`“${words}”`)).toBeVisible()

  // A question, answered.
  await page.goto(`/#/log/${handover}/questions`)
  const answerLine = page.getByRole('textbox', { name: /Would you have built it on the server too\?/ })
  await expect(answerLine).toBeFocused()
  await page.keyboard.type('Yes. The list is paged, so only the server has all of it.')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Yes. The list is paged, so only the server has all of it.')).toBeVisible()
  await expect(page.locator('.s-follow')).toBeVisible()

  // A rule changed by typing over it, and what the agent is now told.
  await page.goto('/#/decide')
  await expect(page.locator('.s-rule').first()).toBeVisible()
  // Up to the name and back down: the first rule, whatever was in focus.
  await page.keyboard.press('k')
  await page.keyboard.press('j')
  const changed = `Never add a dependency without asking first, ${Date.now().toString(36)}.`
  await page.keyboard.type(changed)
  await page.keyboard.press('Enter')
  await expect(page.locator('.s-rule', { hasText: changed })).toBeVisible()
  await expect(page.getByText(/^Updated\. Your agent is told this/)).toBeVisible()
  const view = await (await page.request.get('/api/persona')).json() as { records: Array<{ rule: string; state: { kind: string } }> }
  expect(view.records.some((r) => r.rule === changed && r.state.kind === 'active')).toBe(true)
})

test('with no key, home says one thing: kelve needs a key for its model, and ↵ goes to Settings to add one', async ({ page }) => {
  await signIn(page)
  await model(page, '')
  await page.goto('/#/')
  await page.reload()
  await expect(page.getByRole('heading', { level: 1, name: 'kelve needs a key for its model' })).toBeVisible()
  await expect(page.getByRole('region', { name: 'Personas' })).toHaveCount(0)
  await expect(page.getByRole('navigation', { name: 'kelve' })).toHaveCount(0)
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/settings\/model$/)
  // With one, home is the loop's.
  await model(page, KEY)
  await page.goto('/#/')
  await page.reload()
  await expect(page.getByRole('region', { name: 'Personas' })).toBeVisible()
})

test('work handed over again is the same work in kelve, and a folder or a file is never opened', async ({ page }) => {
  await signIn(page)
  await model(page, KEY)
  const agent = me()
  await agent.hello()
  const root = repo()
  const first = await agent.open({ what: 'worktree', base: 'main', path: root, title: 'Retries' }) as { id: number; shown: boolean; log?: { work: number; again: boolean } }
  expect(first.shown).toBe(false)
  expect(first.log?.again).toBe(false)
  const again = await agent.open({ what: 'worktree', base: 'main', path: root, title: 'Retries' }) as typeof first
  expect(again.id).toBe(first.id)
  // Nothing changed since: it's the same work, and kelve asks for nothing and reads nothing again.
  expect(again.log).toEqual({ ...first.log, again: true, ready: true, unchanged: true })
  for (const what of ['folder', 'file']) {
    await expect(agent.open({ what, path: root })).rejects.toThrow(/It doesn't open folders or files/)
  }
})

test('how you decide: adding a rule with A, and removing it with ⌫, asked once in the page', async ({ page }) => {
  await signIn(page)
  await model(page, KEY)
  await page.goto('/#/decide')
  await page.reload()
  await expect(page.getByRole('button', { name: /Add a rule/ })).toBeVisible()
  await page.keyboard.press('a')
  await expect(page.getByRole('textbox', { name: 'A new rule' })).toBeFocused()
  const text = `Prefer deleting code to adding a setting ${Date.now().toString(36)}.`
  await page.keyboard.type(text)
  await page.keyboard.press('Enter')
  const added = page.locator('.s-rule', { hasText: text })
  await expect(added).toBeVisible()
  await expect(page.getByText(/^Added\. Your agent is told this/)).toBeVisible()
  // ⌫ asks first; Esc keeps it; ⌫ and ↵ remove it.
  await page.keyboard.press('Backspace')
  await expect(page.getByText('Remove this rule?')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByText('Remove this rule?')).toHaveCount(0)
  await page.keyboard.press('Backspace')
  await page.keyboard.press('Enter')
  await expect(added).toHaveCount(0)
})

test('comparing opens from how you decide, and says plainly what it would redo, or why it can’t', async ({ page }) => {
  await signIn(page)
  await model(page, KEY)
  await page.goto('/#/decide')
  await page.reload()
  const tasks = await (await page.request.get('/api/comparisons')).json() as { tasks: unknown[]; none: string | null; comparisons: unknown[] }
  if (tasks.tasks.length === 0 && tasks.comparisons.length === 0) {
    // Nothing to compare yet: the persona's page says nothing of it.
    await expect(page.getByRole('link', { name: /past task|comparison/ })).toHaveCount(0)
    await page.goto('/#/compare')
    await expect(page.getByRole('heading', { name: 'Try how you decide on a past task' })).toBeVisible()
    await expect(page.getByText(tasks.none ?? 'There’s no past task to try it on yet.')).toBeVisible()
  } else {
    await page.getByRole('link', { name: /past task|comparison/ }).click()
    await expect(page).toHaveURL(/#\/compare$/)
  }
  // Esc goes back to the persona that's on.
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/decide$/)
})

test('personas on home: a new one named in place, opened by its key, renamed by typing over its name, turned on, and Esc home', async ({ page }) => {
  await signIn(page)
  await model(page, KEY)
  await page.goto('/#/')
  await page.reload()
  const personas = page.getByRole('region', { name: 'Personas' })
  await expect(personas).toBeVisible()
  // N, then its name, in place.
  await page.keyboard.press('n')
  const name = `Side projects ${Date.now().toString(36)}`
  await expect(page.getByRole('textbox', { name: 'The new persona’s name' })).toBeFocused()
  await page.keyboard.type(name)
  await page.keyboard.press('Enter')
  const line = personas.getByRole('paragraph').filter({ has: page.getByRole('link', { name }) })
  await expect(line).toContainText('no rules yet')
  // Opened by its key.
  const n = (await personas.getByRole('link').allTextContents()).indexOf(name) + 1
  expect(n).toBeGreaterThan(1)
  expect(n).toBeLessThan(10)
  await page.keyboard.press(String(n))
  await expect(page.getByRole('heading', { name, level: 1 })).toBeVisible()
  // Its name, typed over from the line above its rules.
  const renamed = `${name} again`
  await page.locator('.s-title').click()
  await expect(page.getByRole('textbox', { name: 'Its name' })).toBeFocused()
  await page.keyboard.press('End')
  await page.keyboard.type(' again')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { name: renamed, level: 1 })).toBeVisible()
  // On, with one key.
  await page.keyboard.press('o')
  await expect(page.getByRole('button', { name: /Turn it on/ })).toHaveCount(0)
  // Esc, home, where it's the one on.
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/$/)
  await expect(personas.getByRole('paragraph').filter({ has: page.getByRole('link', { name: renamed }) })).toContainText(', on')
  // The rest of the specs share this kelve: its work persona goes back on.
  const all = (await (await page.request.get('/api/persona/personas')).json()) as { personas: Array<{ id: number; kind: string }> }
  const work = all.personas.find((p) => p.kind === 'work')
  if (work) await page.request.post(`/api/persona/personas/${work.id}/on`)
})

test('the log stays a page to take in: the message cut to two lines with no markup, nothing touching the line, and a long session at a glance', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/?example#/example/log/7?as=pasted')
  const said = page.locator('.lg-said').first()
  await expect(said).toBeVisible()
  // Plain words only: the harness's tag is gone, its contents too.
  await expect(said).not.toContainText('pasted_content')
  await expect(said).not.toContainText('INV-0042')
  // Two lines at most until asked for all of it.
  const lines = await said.evaluate((el) => Math.round(el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight)))
  expect(lines).toBeLessThanOrEqual(2)
  await page.getByRole('button', { name: 'All of it' }).click()
  expect(await said.evaluate((el) => Math.round(el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight)))).toBeGreaterThan(2)
  // No words cross the joining line: every line of words starts right of the rail.
  const clear = await page.evaluate(() => {
    const rail = document.querySelector('.lg-rail')!.getBoundingClientRect()
    return [...document.querySelectorAll('.lg-c')].every((c) => c.getBoundingClientRect().left >= rail.right)
  })
  expect(clear).toBe(true)
  // Where you are is a soft band, never a red ring.
  const cur = page.locator('.lg-row.cur').first()
  expect(await cur.evaluate((el) => getComputedStyle(el).backgroundColor)).not.toBe('rgba(0, 0, 0, 0)')
  // Opened: what it did, in the code face, first; a subagent's decision one step in, with its few words.
  await page.keyboard.press('j')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('list', { name: 'What it did' }).getByText('Edited src/routes/invoices.rs')).toBeVisible()
  await expect(page.locator('.lg-sub .lg-by')).toHaveText('Wire up the button')
  // Twenty requests and sixty decisions: a page you can take in at a glance.
  await page.goto('/?example#/example/log/7?as=twenty')
  await expect(page.locator('.lg-row').first()).toBeVisible()
  expect(await page.locator('.lg-d').count()).toBeLessThanOrEqual(12)
  expect(await page.locator('.lg-r.faint').count()).toBeGreaterThan(8)
})

test('a question shows only the decision it’s about, never the person’s message', async ({ page }) => {
  await page.goto('/?example#/example/log/7/questions')
  await expect(page.locator('.qa-chose')).toContainText('csv')
  await expect(page.getByText('Add a CSV export to the invoices page.')).toHaveCount(0)
  await expect(page.getByRole('textbox', { name: 'Where should a new crate’s version come from?' })).toBeFocused()
})
