// kelve.ai from the app, against the stand-in service (board LoopYourAgent):
// three Rust parts that hold make Rust ready; signing in from Your agent;
// the run's step, what pays first, only what kelve.ai runs, then the model,
// the agent following, what it costs and exactly what goes, only the parts
// that held; the run going, with Cancel, and its score arriving as a
// percentage with its agent, model and month; "Not now", and the page
// offered again; giving the agent a page, its address chosen in place; each
// score's row with its image and whether it's on the page; a run that
// stopped, and trying again; another model's score; and the account in
// settings, down to deleting it.

import { execFileSync } from 'node:child_process'
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { me, noSkills, signIn, world } from '../world'

/** Tells the stand-in service something, as a test can. */
async function standIn(what: Record<string, unknown>) {
  const res = await fetch(`${world().graph}/stand-in/v2`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(what) })
  expect(res.ok).toBeTruthy()
}

/** Runs SQL on the test kelve's own store, as its checks would change it: what it prints. */
function sql(statement: string): string {
  const { dataDir } = world()
  const db = readdirSync(dataDir).find((f) => f.endsWith('.db'))
  if (!db) throw new Error('kelve has no store yet')
  return execFileSync('sqlite3', ['-cmd', '.timeout 5000', join(dataDir, db), statement]).toString().trim()
}

/**
 * The person's Rust skill, three parts of it holding: one the stand-in's
 * runs come out better with, and one not checked, which never goes.
 */
async function rustHolds(page: Page) {
  const dir = join(world().skillsDir, 'rust')
  mkdirSync(dir, { recursive: true })
  writeFileSync(
    join(dir, 'SKILL.md'),
    '---\nname: rust\ndescription: How Sam likes Rust. Use when writing Rust.\n---\n\n# Rust\n\n## How you like it\n\n### Errors are one enum\n\nWith a message for each.\n\n### Paths are PathBuf\n\nNever a String.\n\n### standin-expert\n\nThe way the expert does it.\n\n### Not checked yet\n\nNothing shows it holds.\n',
  )
  // kelve reads it as it's written; then its checks found three hold.
  await page.goto('/#/skills/rust')
  await expect(page.getByText('Not checked yet').first()).toBeVisible()
  await expect.poll(() => sql("select count(*) from parts p join skills s on s.id = p.skill where s.name = 'rust' and p.removed_at is null")).toBe('4')
  sql("update parts set state = 'works' where heading != 'Not checked yet' and skill = (select id from skills where name = 'rust')")
}

/** The run going now, as kelve knows it. */
async function going(page: Page): Promise<string> {
  let id = ''
  await expect.poll(async () => (id = await page.evaluate(async () => ((await (await fetch('/api/hosted')).json()) as { going: string | null }).going ?? ''))).not.toBe('')
  return id
}

// The skills it wrote go with it: other specs share this kelve.
test.afterEach(() => noSkills())

test('three parts hold, then a verified run from what pays and the model, to a score on a page', async ({ page }) => {
  await me().hello()
  await signIn(page)
  await rustHolds(page)
  // Each browser's run is the day's first.
  await standIn({ runs_a_day: 100 })

  await page.goto('/#/agent')
  const rows = page.locator('.ya-rows')
  await expect(rows.getByText('3 parts hold. Ready for a verified score.')).toBeVisible()
  await expect(page.getByText('Rust is ready for a verified score')).toBeVisible()
  await page.getByRole('button', { name: 'Get a verified score' }).click()
  const sheet = page.getByRole('dialog', { name: 'Sign in to kelve.ai' })
  await expect(sheet).toContainText('Your work never leaves')
  const tab = page.context().waitForEvent('page')
  await sheet.getByRole('button', { name: 'Continue with GitHub' }).click()
  const back = await tab
  await expect(back.getByRole('heading', { name: 'You’re signed in' })).toBeVisible()
  await back.close()

  // Signed in, the run's step: what pays first.
  const step = page.getByRole('region', { name: 'Get a verified score for Rust' })
  await expect(step).toBeVisible()
  const pays = step.getByRole('radiogroup', { name: 'What pays?' })
  for (const way of ['Your Claude subscription', 'An Anthropic key', 'An OpenAI key', 'An OpenRouter key']) await expect(pays.getByRole('radio', { name: new RegExp(way) })).toBeVisible()
  // No Google key while kelve.ai runs no Gemini.
  await expect(pays.getByRole('radio')).toHaveCount(4)
  // The stand-in runs locally, so a subscription pays too: Claude models, in Claude Code.
  await expect(pays.getByRole('radio', { name: /Your Claude subscription/ })).toHaveAttribute('aria-checked', 'true')
  const models = step.getByRole('radiogroup', { name: 'Which model?' })
  await expect(models.getByRole('radio', { name: /Sonnet 5\.6/ })).toHaveAttribute('aria-checked', 'true')
  await expect(step.getByText('Runs in Claude Code.')).toBeVisible()
  await expect(step.getByText('About 36 runs of your agent on your Claude plan')).toBeVisible()
  // OpenRouter pays for the Claude and GPT models kelve.ai runs, and nothing else; GPT runs in Codex.
  await pays.getByRole('radio', { name: /An OpenRouter key/ }).click()
  await expect(models.getByRole('radio')).toHaveCount(5)
  await models.getByRole('radio', { name: /^GPT-5\.5$/ }).click()
  await expect(step.getByText('Runs in Codex.')).toBeVisible()
  await expect(step.getByText('About $60 on your OpenRouter key')).toBeVisible()
  // An Anthropic key, on Opus.
  await pays.getByRole('radio', { name: /An Anthropic key/ }).click()
  await models.getByRole('radio', { name: /Opus 5\.5/ }).click()
  await expect(step.getByText('About $120 on your Anthropic key')).toBeVisible()
  await expect(step.getByText('12 Rust tasks, each run 3 times with your parts and without them. It takes about 20 minutes.')).toBeVisible()
  // Only the parts that held go, as one skill: exactly what goes, shown.
  await expect(step.getByText(/^Only your 3 Rust parts that hold go/)).toBeVisible()
  await step.getByRole('button', { name: 'See exactly what goes' }).click()
  const goes = step.getByLabel(/^Exactly what goes: rust\/SKILL\.md$/)
  await expect(goes).toContainText('### standin-expert')
  await expect(goes).not.toContainText('Not checked yet')

  // The key: asked for, told apart from a token, turned away when the provider won't take it.
  const start = step.getByRole('button', { name: 'Start the run' })
  await start.click()
  await expect(step.getByRole('alert')).toContainText('Paste your Anthropic key first.')
  const key = step.getByLabel('Your Anthropic API key')
  await key.fill('sk-ant-oat01-not-a-key')
  await start.click()
  await expect(step.getByRole('alert')).toContainText('That’s a subscription token, not an API key.')
  await key.fill('sk-ant-api03-wrong')
  await start.click()
  await expect(step.getByRole('alert')).toContainText('Anthropic didn’t accept that key.')
  await key.fill('sk-test-e2e')
  await key.press('Enter')

  // The key is shown masked, never as a password a browser would offer to save.
  await expect(key).toHaveAttribute('type', 'text')
  await expect(key).toHaveValue(/^sk-test-•+$/)

  // Going: real progress, and what it runs as.
  await expect(page.getByText(/^Running verified Rust tasks with Claude Code on Opus 5\.5: \d+ of 12, with your 3 parts and without them\.$/)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Cancel the run' })).toBeVisible()
  const run = await going(page)
  await standIn({ pause: { run, minutes: 90 } })
  await expect(page.getByText(/^Paused: your Claude plan reached its limit\./)).toBeVisible({ timeout: 15_000 })
  await standIn({ finish: run })

  // The score arrives: a percentage, with its agent, model and month, and only two choices.
  await expect(page.locator('.ya-score')).toHaveText('+15% on verified Rust tasks', { timeout: 15_000 })
  await expect(page.getByText(/^With Claude Code on Opus 5\.5, against the same agent and model without your Rust skill\. kelve Rust tasks v1, /)).toBeVisible()
  await expect(rows.getByText('Claude Code on Opus 5.5')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Copy image' })).toHaveCount(0)

  // Not now: the score stays a row, another model can be scored, and the page is offered beside its look.
  await page.getByRole('button', { name: 'Not now' }).click()
  await expect(page.locator('.ya-score')).toHaveCount(0)
  await expect(rows.getByRole('button', { name: 'Score Rust on another model' })).toBeVisible()
  await page.reload()
  await expect(page.locator('.ya-score')).toHaveCount(0)
  await page.locator('.ya-sub').getByRole('button', { name: 'Give your agent a page' }).click()
  await expect(page.locator('.ya-score')).toHaveText('+15% on verified Rust tasks')

  // A page: its address chosen in place, checked as it's typed.
  await page.locator('.ya-sc').getByRole('button', { name: 'Give your agent a page' }).click()
  const address = page.getByLabel('Your agent’s page’s address')
  await address.fill('alex')
  await expect(page.getByRole('status').filter({ hasText: 'Someone has that one.' })).toBeVisible()
  await address.fill('sam')
  await expect(page.getByText('You can have that one.')).toBeVisible()
  await page.getByRole('button', { name: 'Give it this page' }).click()
  await expect(page.getByRole('status').filter({ hasText: /^Your agent’s page is live at .*\/@sam$/ })).toBeVisible()
  await expect(page.getByRole('link', { name: /\/@sam$/ })).toBeVisible()

  // Live: each score a row with its image and whether it's on the page.
  const onPage = rows.getByRole('button', { name: 'On your page' })
  await expect(onPage).toHaveAttribute('aria-pressed', 'true')
  const save = rows.getByRole('link', { name: 'Save image' })
  await expect(save).toHaveAttribute('download', 'kelve-rust-opus-5-5.png')
  const href = (await save.getAttribute('href')) ?? ''
  expect(await page.evaluate(async (at) => (await fetch(at)).headers.get('content-type'), href)).toBe('image/png')
  await expect(rows.getByRole('button', { name: 'Copy image' })).toBeVisible()
  await onPage.click()
  await expect(rows.getByRole('button', { name: 'Not on your page' })).toHaveAttribute('aria-pressed', 'false')
  await rows.getByRole('button', { name: 'Not on your page' }).click()
  await expect(rows.getByRole('button', { name: 'On your page' })).toHaveAttribute('aria-pressed', 'true')

  // Another model: the same step, the key kept. A run kelve.ai can't finish says so, and why.
  await rows.getByRole('button', { name: 'Score Rust on another model' }).click()
  await expect(pays.getByRole('radio', { name: /An Anthropic key/ })).toHaveAttribute('aria-checked', 'true')
  await models.getByRole('radio', { name: /Sonnet 5\.6/ }).click()
  await expect(step.getByText('About $60 on your Anthropic key')).toBeVisible()
  await step.getByRole('button', { name: 'Start the run' }).click()
  await standIn({ fail: await going(page) })
  const stopped = page.getByRole('region', { name: 'The run stopped' })
  await expect(stopped.getByText('The verified Rust run stopped')).toBeVisible({ timeout: 15_000 })
  await expect(stopped).toContainText('kept failing on kelve.ai’s side')
  // Trying again: the same step, and this time it finishes, a row of its own.
  await stopped.getByRole('button', { name: 'Try again' }).click()
  await models.getByRole('radio', { name: /Sonnet 5\.6/ }).click()
  await step.getByRole('button', { name: 'Start the run' }).click()
  await expect(stopped).toHaveCount(0)
  await standIn({ finish: await going(page) })
  await expect(rows.getByText('Claude Code on Sonnet 5.6')).toBeVisible({ timeout: 15_000 })
  await expect(rows.getByText('Claude Code on Opus 5.5')).toBeVisible()

  // The page down; its address stays.
  await page.getByRole('button', { name: 'Take the page down' }).click()
  await expect(page.getByRole('link', { name: /\/@sam$/ })).toHaveCount(0)
  // Both runs on home's timeline: a score as its gain, one with none clear as the run.
  await page.goto('/#/')
  await expect(page.getByRole('region', { name: 'What happened' }).getByText(/^(Verified score for Rust: \+\d+% over the same model without your skill|A verified run on Rust tasks, on (Opus 5\.5|Sonnet 5\.6))/)).toHaveCount(2)

  // The account in settings: the key kept, then forgotten; then the account deleted.
  await page.goto('/#/settings/account')
  await expect(page.getByText('Signed in as @sam')).toBeVisible()
  await expect(page.getByText('Your Anthropic key')).toBeVisible()
  await page.getByRole('button', { name: 'Forget your Anthropic key' }).click()
  await expect(page.getByText('Your Anthropic key')).toHaveCount(0)
  await page.getByRole('button', { name: 'Delete', exact: true }).click()
  await page.getByRole('button', { name: 'Delete my account and page' }).click()
  await expect(page.getByRole('button', { name: 'Sign in to kelve.ai' })).toBeVisible()
  sql("update parts set state = 'unchecked' where skill = (select id from skills where name = 'rust')")
})

test('every kelve.ai screen keeps no one out', async ({ page }) => {
  // 30 screens, each read whole for what keeps people out: webkit needs longer than one test's minute.
  test.setTimeout(150_000)
  const { AxeBuilder } = await import('@axe-core/playwright')
  await page.emulateMedia({ reducedMotion: 'reduce' })
  for (const path of ['agent', 'agent?as=new', 'agent?as=three-hold', 'agent?as=pays-subscription', 'agent?as=pays-openrouter', 'agent?as=filtering', 'agent?as=running', 'agent?as=stopped', 'agent?as=score', 'agent?as=taken', 'agent?as=not-now', 'agent?as=sign-in', 'settings/account', 'settings/account?as=going', 'settings/account?as=signed-out']) {
    for (const theme of ['light', 'dark']) {
      await page.goto(`/?${theme}${path}#/example/${path}${path.includes('?') ? '&' : '?'}theme=${theme}`)
      await expect(page.locator('main h1, main h2').first()).toBeVisible()
      if (path.endsWith('as=taken')) await expect(page.getByText('Someone has that one.')).toBeVisible()
      const found = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']).analyze()
      const said = found.violations.map((v) => `${path} ${theme} ${v.id}: ${v.help} (${v.nodes.map((n) => n.target.join(' ')).join('; ')})`)
      expect(said, said.join('\n')).toEqual([])
    }
  }
})
