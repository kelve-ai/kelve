// The whole loop, as one person goes through it, on a kelve of its own,
// never opened before: arriving, naming their agent, and the tour; the
// tutorial written by keyboard, its offered block kept, one of Standard's
// steps changed, run to the end; the key asked for there, and given; the
// quarters showing the lines, and the words a session starts with; its
// character written in its file, opened from the quarters; the
// stand-in agent, as each adapter in turn, starting a session in the
// example project through `kelve moment`, given the character and the
// lines, and as Claude Code in full: at its start, at a message, at a tool
// call on a test file, a subagent its own, the end of a turn held once as
// feedback; the log showing that session with each reminder in place; a
// line kept from what it should have done instead; the agent off in one
// coding agent from the quarters; settings' agents, and the tour again.

import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { expect, type Page, test } from '@playwright/test'
import { agent, type Said } from '../agent'
import { startKelve } from '../stack'
import { link, world } from '../world'

const KEY = 'sk-ant-api03-e2e-key-0123456789abcdef'
/** Where the stand-in agent works: the example project, as `dev/example` makes it. */
const CWD = '/work/ledger'
const FIXTURES = resolve(import.meta.dirname, '../../../crates/core/src/agents/fixtures')

const file = (page: Page) => page.getByRole('textbox', { name: /: the file$/ })
const text = (page: Page) => file(page).inputValue()
const run = (page: Page) => page.keyboard.press('ControlOrMeta+Enter')
const toEnd = (page: Page) => file(page).evaluate((t: HTMLTextAreaElement) => t.setSelectionRange(t.value.length, t.value.length))
/** The caret to the end of the line that has these words. */
const toLineWith = (page: Page, words: string) =>
  file(page).evaluate((t: HTMLTextAreaElement, w) => {
    const at = t.value.indexOf(w)
    const end = t.value.indexOf('\n', at)
    t.setSelectionRange(end < 0 ? t.value.length : end, end < 0 ? t.value.length : end)
  }, words)
/** The line that has these words, selected whole. */
const selectLineWith = (page: Page, words: string) =>
  file(page).evaluate((t: HTMLTextAreaElement, w) => {
    const at = t.value.indexOf(w)
    const start = t.value.lastIndexOf('\n', at) + 1
    const end = t.value.indexOf('\n', at)
    t.setSelectionRange(start + (t.value.slice(start).length - t.value.slice(start).trimStart().length), end < 0 ? t.value.length : end)
  }, words)

/** Everything the hook said, wherever the agent reads it: out, the strings in its JSON, and what it wrote to stderr. */
function heard(s: Said): string {
  const strings: string[] = [s.out, s.err]
  const walk = (v: unknown) => {
    if (typeof v === 'string') strings.push(v)
    else if (v && typeof v === 'object') Object.values(v).forEach(walk)
  }
  try {
    walk(JSON.parse(s.out))
  } catch {
    // Plain words.
  }
  return strings.join('\n')
}

/** One of an agent's real events, from its fixtures, in another session. */
function inSession(event: Record<string, unknown>, session: string): Record<string, unknown> {
  const e = structuredClone(event)
  for (const key of ['session_id', 'sessionId', 'conversation_id', 'conversationId']) if (key in e) e[key] = session
  return e
}

test('the whole loop: arriving, the sandbox, the quarters, the agent, the log and settings', async ({ page, browserName }) => {
  test.setTimeout(360_000)
  const port = Number(new URL(world().base).port) + (browserName === 'webkit' ? 31 : 30)
  const k = await startKelve(port, { log: `e2e/.server-${port}.log`, model: world().model })
  const w = { ...k, model: world().model }
  try {
    // ---------------------------------------------------------------- arriving and the tour
    await page.goto(await link(w))
    await expect(page).toHaveURL(/#\/arrive$/)
    await page.getByRole('textbox', { name: 'Its name' }).fill('Pip')
    await page.getByRole('button', { name: 'Start' }).click()
    const step = page.locator('.tl.on')
    for (const room of ['Standard agents', 'Sandbox', 'Log', 'Quarters']) {
      await expect(step).toContainText(room)
      await page.keyboard.press('Enter')
    }
    await expect(page).toHaveURL(/#\/sim$/)
    const areas = page.getByRole('navigation', { name: 'The areas' })
    await expect(areas.locator('.aname').first()).toHaveText('Start here')

    // ---------------------------------------------------------------- the tutorial, by keyboard
    await areas.getByRole('link', { name: 'Start here' }).click()
    await expect(page).toHaveURL(/#\/sim\/your-first-flow$/)
    await expect(file(page)).toBeFocused()
    await expect(page.locator('.ed-hl .gs:not(.tip)')).toHaveText(/^read receipt\.rs/)
    await page.keyboard.press('Tab')
    await run(page)
    await expect.poll(() => text(page)).toContain('# Not sure what Sam means? Ask: ask Sam: …\n')
    await page.keyboard.type('ask Sam: what is wrong with it?')
    await run(page)
    await expect.poll(() => text(page)).toContain('# Now change it: edit receipt.rs: …')
    await page.keyboard.type('edit receipt.rs: write the day first')
    await run(page)
    await expect(page.locator('.out')).toContainText('Your flow has nothing for this.')
    await expect(page.locator('.el.gh').first()).toContainText('when a test fails:')
    // Standard's block, offered, kept, then one of its steps changed.
    await page.keyboard.press('Tab')
    await selectLineWith(page, 'edit tests/receipt.rs')
    await page.keyboard.type('stop and tell Sam which test failed   # a red test is a question')
    // A reason given there is the lesson on reasons done: the last one comes next.
    await expect.poll(() => text(page)).toContain('# Finish by telling Sam: say: …')
    expect(await text(page)).not.toContain('# Say why after a #.')
    await toLineWith(page, 'write the day first')
    await page.keyboard.type('   # people here read the day first')
    await toEnd(page)
    await page.keyboard.type('say: Done. The day comes first now.')
    await run(page)
    // The end: Sam, beside what Sam said to Standard's.
    await expect(page.locator('.oreply').first()).toContainText('Sam')
    await expect(page.locator('.oreply.std')).toContainText('to Standard’s')
    // What came back under each step folds; what the run before showed starts folded.
    const step1 = page.locator('.out .or').first()
    await expect(step1.getByRole('button', { name: 'What came back' })).toHaveAttribute('aria-expanded', 'false')
    await step1.getByRole('button', { name: 'What came back' }).click()
    await expect(step1.getByRole('button', { name: 'What came back' })).toHaveAttribute('aria-expanded', 'true')
    // Learning needs a key: asked for here, and given, it learns.
    const ask = page.locator('.needs-key')
    await expect(ask).toContainText('Learning from this run needs your Anthropic key.')
    await ask.getByRole('textbox').fill(KEY)
    await page.keyboard.press('Enter')
    const learnt = page.locator('.learnt')
    await expect(learnt).toContainText('Stops and says which test failed')
    await expect(learnt).toContainText('Asks when the ask is unclear')
    await expect(learnt.locator('.tr span').first()).toHaveText(/^When .+\.$/)
    // The explorer, opened, and left open: the log's is as it was left here.
    await page.getByRole('button', { name: /show the files$/ }).click()
    await expect(page.getByRole('complementary', { name: 'Tasks' })).toBeVisible()
    // Beside Standard's.
    await page.getByRole('link', { name: 'Beside Standard’s' }).click()
    await expect(page.locator('.dif .dr.same').first()).toContainText('read receipt.rs')
    await expect(page.locator('.dif .dr.part .dc.a.has')).toContainText(['stop and tell Sam which test failed'])

    // ---------------------------------------------------------------- the quarters
    await page.goto(`${w.base}/#/quarters`)
    const quarters = page.getByRole('region', { name: 'Quarters' })
    await expect(quarters.getByRole('heading', { name: 'Start here' })).toBeVisible()
    await expect(quarters).toContainText('Stops and says which test failed')
    await expect(quarters.locator('.trait', { hasText: 'Asks when the ask is unclear' })).toHaveCount(1)
    await quarters.getByRole('button', { name: 'The words kelve gives your agent' }).click()
    await expect(quarters.locator('.told .said')).toContainText('stop and tell them which test failed')

    // ---------------------------------------------------------------- Who is Pip?, from the quarters
    await quarters.getByRole('link', { name: 'Who is Pip?' }).click()
    await expect(page).toHaveURL(/#\/quarters\/who$/)
    await toLineWith(page, 'voice:')
    await page.keyboard.type('dry, few words')
    // Kept as it's written: it's the character now.
    await expect.poll(() => page.evaluate(() => fetch('/api/persona').then((r) => r.json()).then((p) => p.character as string))).toContain('dry, few words')

    // ---------------------------------------------------------------- the agent, as each adapter in turn
    // Each agent kelve hooks connected, as `kelve setup` puts it in, in the tests' own settings.
    const fixtures = ['antigravity', 'augment', 'claude', 'codex', 'copilot', 'cursor', 'droid', 'gemini', 'kiro', 'opencode', 'qoder', 'qwen']
    const env = {
      PATH: '/usr/bin:/bin',
      HOME: join(w.claudeDir, '..', 'home'),
      KELVE_URL: w.base,
      KELVE_BIND: `127.0.0.1:${port}`,
      KELVE_SECRET_FILE: w.secretFile,
      KELVE_DATA: w.dataDir,
      KELVE_CLAUDE_DIR: w.claudeDir,
      KELVE_AGENTS_HOME: join(w.claudeDir, '..', 'home'),
      KELVE_BROWSER: 'false',
      NO_COLOR: '1',
    }
    for (const name of fixtures) execFileSync(w.kelve, ['setup', '--agent', name], { env, stdio: 'ignore' })
    // Each starts a session of its own, its real events in order: the character and the lines reach it.
    for (const name of fixtures) {
      const events = JSON.parse(readFileSync(join(FIXTURES, `${name}.json`), 'utf8')) as Record<string, Record<string, unknown>>
      const it = agent(w, name)
      const said = Object.entries(events).map(([on, e]) => heard(it.moment(on, inSession(e, `loop-${name}`)))).join('\n')
      expect(said, `${name} is told who it is`).toContain('dry, few words')
      expect(said, `${name} is given the line`).toContain('stop and tell them which test failed')
    }

    // As Claude Code, in full. A session, its message: the line, whole.
    const claude = agent(w, 'claude')
    const at = (session: string) => ({ session_id: session, cwd: CWD })
    claude.moment('SessionStart', { ...at('loop-a'), hook_event_name: 'SessionStart', source: 'startup' })
    const message = heard(claude.moment('UserPromptSubmit', { ...at('loop-a'), hook_event_name: 'UserPromptSubmit', prompt: 'The tests went red after my change. Sort it out.' }))
    expect(message).toContain('stop and tell them which test failed')
    expect(message).toContain('Their reason')
    // Another: at its start, the character and the lines, one each.
    const s = 'loop-b'
    const start = heard(claude.moment('SessionStart', { ...at(s), hook_event_name: 'SessionStart', source: 'startup' }))
    expect(start).toContain('dry, few words')
    expect(start).toContain('stop and tell them which test failed')
    expect(start).not.toContain('Their reason')
    claude.moment('UserPromptSubmit', { ...at(s), hook_event_name: 'UserPromptSubmit', prompt: 'Add a column for VAT to the export.' })
    // A tool call on a test file: the line, whole.
    const edit = { tool_name: 'Edit', tool_input: { file_path: `${CWD}/tests/export.rs`, old_string: 'a', new_string: 'b' }, tool_use_id: 'toolu_1' }
    const before = heard(claude.moment('PreToolUse', { ...at(s), hook_event_name: 'PreToolUse', ...edit }))
    expect(before).toContain('stop and tell them which test failed')
    expect(before).toContain('Their reason')
    claude.moment('PostToolUse', { ...at(s), hook_event_name: 'PostToolUse', ...edit, tool_response: { filePath: `${CWD}/tests/export.rs` } })
    // A subagent: its own.
    const sub = heard(claude.moment('SubagentStart', { ...at(s), hook_event_name: 'SubagentStart', agent_id: 'sub1', agent_type: 'general-purpose' }))
    expect(sub).toContain('stop and tell them which test failed')
    // About to finish, files changed and no test run: held once, as feedback, never an error.
    const ending = { ...at(s), hook_event_name: 'Stop', last_assistant_message: 'Done: the VAT column is in.' }
    const held = claude.moment('Stop', { ...ending, stop_hook_active: false })
    expect(held.code).toBe(0)
    const feedback = JSON.parse(held.out).hookSpecificOutput
    expect(feedback.hookEventName).toBe('Stop')
    expect(feedback.additionalContext).toMatch(/^kelve: before you say it's done\./)
    expect(feedback.additionalContext).toContain("you changed tests/export.rs, and haven't run the tests")
    // Once a turn: going on from it, nothing more.
    const again = claude.moment('Stop', { ...ending, stop_hook_active: true })
    expect(again.out).toBe('')
    expect(again.code).toBe(0)

    // ---------------------------------------------------------------- the log
    await page.goto(`${w.base}/#/log`)
    const row = page.getByRole('link', { name: /Add a column for VAT to the export/ }).first()
    await expect(row).toContainText('reminders')
    await row.click()
    const frame = page.getByRole('article', { name: /Add a column for VAT/ })
    const lines = frame.locator('.ln[data-n]')
    await expect(lines.first()).toContainText('kelve:')
    // The reminder given before the edit, in its place: the line just above it.
    const editLine = lines.filter({ hasText: 'edit tests/export.rs' })
    await expect(editLine).toBeVisible()
    const all = await lines.allTextContents()
    const n = all.findIndex((l) => l.includes('edit tests/export.rs'))
    expect(all[n - 1]).toContain('kelve:')
    // The sessions by day, as the sandbox has tasks: open, as it was left there.
    await expect(frame.getByRole('button', { name: /show the sessions$/ })).toHaveAttribute('aria-expanded', 'true')
    await expect(page.getByRole('complementary', { name: 'Sessions' }).getByRole('link', { name: /Add a column for VAT/ })).toHaveAttribute('aria-current', 'page')
    // Instead, under the edit: offered as it's written, kept as a line, shown at once.
    await editLine.getByRole('button', { name: 'What came back' }).click()
    const field = frame.getByRole('textbox', { name: 'What it should have done instead' })
    await field.focus()
    await page.keyboard.type('re')
    // After a pause, kelve offers the rest of the verb: tab takes it.
    await expect(frame.locator('.instw .gs')).toHaveText(/^ad/)
    await page.keyboard.press('Tab')
    await page.keyboard.type('the failing test first')
    await page.keyboard.press('Enter')
    await expect(frame.locator('.ln.inst')).toContainText('read the failing test first')
    await page.goto(`${w.base}/#/quarters`)
    await expect(quarters).toContainText('Reads a failing test first')

    // ---------------------------------------------------------------- on or off in one coding agent
    const codex = quarters.getByRole('switch', { name: 'Codex' })
    await expect(codex).toHaveAttribute('aria-checked', 'true')
    await codex.click()
    await expect(codex).toHaveAttribute('aria-checked', 'false')
    const off = agent(w, 'codex').moment('SessionStart', { ...at('loop-off'), hook_event_name: 'SessionStart', source: 'startup' })
    expect(heard(off)).not.toContain('dry, few words')
    await codex.click()
    await expect(codex).toHaveAttribute('aria-checked', 'true')

    // ---------------------------------------------------------------- settings
    await page.goto(`${w.base}/#/settings/agents`)
    const agents = page.getByRole('region', { name: 'Agents' })
    for (const name of ['Claude Code', 'Codex', 'Gemini CLI']) await expect(agents).toContainText(name)
    await page.goto(`${w.base}/#/settings/about`)
    await page.getByRole('link', { name: 'Show it again' }).click()
    await expect(page).toHaveURL(/#\/tour$/)
    await expect(step).toContainText('Standard agents')
    await page.keyboard.press('Escape')
    await expect(page).toHaveURL(/#\/$/)
  } finally {
    await k.stop()
  }
})
