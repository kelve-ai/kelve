// Your skills: none yet, then one written by hand; a skill's page, written in
// place and saved as you type, with what's wrong said before anything's
// saved; checking new parts on past work, unasked, kelve preparing each run and the
// stand-in agent doing it with each part and without, saying how far it's got. Past work is put in the
// store as kelve's agent loop keeps it.

import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { me, noSkills, signIn, world } from '../world'

/** A name no other run of these tests has used, so each starts afresh. */
const fresh = (name: string) => `${name}-${Date.now().toString(36)}`

/** Writes a skill of the person's own, as they would in their editor. */
function skill(name: string, title: string, parts: string[]) {
  const dir = join(world().skillsDir, name)
  mkdirSync(dir, { recursive: true })
  writeFileSync(
    join(dir, 'SKILL.md'),
    `---\nname: ${name}\ndescription: How Sam wants ${title} done. Use when doing ${title}.\n---\n\n# ${title}\n\nFor the tests.\n\n## How you like it\n\n${parts.join('\n\n')}\n`,
  )
}

const git = (root: string, ...args: string[]) =>
  execFileSync('git', ['-c', 'user.name=Test', '-c', 'user.email=test@example.com', '-c', 'commit.gpgsign=false', ...args], { cwd: root }).toString().trim()

/** Past work, as kelve keeps it once the person keeps what their agent handed over. */
/** Runs SQL on the test kelve's own store, as kelve's own work would change it. */
function sql(statement: string) {
  const { dataDir } = world()
  const db = readdirSync(dataDir).find((f) => f.endsWith('.db'))
  if (!db) throw new Error('kelve has no store yet')
  execFileSync('sqlite3', ['-cmd', '.timeout 5000', join(dataDir, db), statement])
}

const q = (s: string) => `'${s.replace(/'/g, "''")}'`

function pastTask(request: string) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'kelve-e2e-past-')))
  mkdirSync(join(root, 'src'))
  writeFileSync(join(root, 'src/lib.rs'), 'fn main() {}\n')
  git(root, 'init', '-q', '-b', 'main')
  git(root, 'add', '.')
  git(root, 'commit', '-q', '-m', 'start')
  const start = git(root, 'rev-parse', 'HEAD')
  writeFileSync(join(root, 'src/lib.rs'), 'fn main() {}\n// with your skills\n')
  git(root, 'commit', '-q', '-am', 'kept')
  const kept = git(root, 'rev-parse', 'HEAD')
  sql(`insert into past_tasks (request, root, start, kept, at) values (${q(request)}, ${q(root)}, ${q(start)}, ${q(kept)}, ${Date.now()})`)
}

/** Lets checks take up to `runs` runs a week, as the person would in Settings: a check takes up to 13. */
const runsAWeek = (page: Page, runs: number) =>
  page.evaluate((n) => fetch('/api/settings/agent', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ checksAWeek: n }) }).then((r) => r.json()), runs)

/** The note beside a part's heading, in the margin. */
const note = (page: Page, heading: string) => page.locator(`.sk-margin .sk-note[data-heading="${heading.toLowerCase()}"]`)

/** That a new part is saved and not checked yet: said beside it, or, while the skill's check waits for your agent, once beside the title. */
async function expectFresh(page: Page, heading: string) {
  await expect(note(page, heading)).toHaveCount(1)
  await expect(page.locator('.sk-running > .sk-st').or(note(page, heading)).first()).toContainText(/Not checked yet|Waiting for your agent/)
}

/** The skill as you'd edit it, in place: not the answer under a part's question, which sits inside it. */
const sheet = (page: Page) => page.locator('.sk-sheet .cm-content:not(.sk-qa .cm-content)')

// Others' specs share this kelve, and may leave skills behind.
test.beforeEach(() => noSkills())

/** Whether the stand-in for Claude Code says its command line is signed in. */
const signedOut = () => join(world().standInDir, 'signed-out')

test.afterEach(() => {
  // Each test's skills go with it: the next starts with none.
  rmSync(world().skillsDir, { recursive: true, force: true })
  // And the stand-in agent is signed in again.
  rmSync(signedOut(), { force: true })
})

test('with no skills, you can write one yourself, in place', async ({ page }) => {
  await me().hello()
  await signIn(page)
  await page.goto('/#/skills')
  await expect(page.getByRole('heading', { level: 1, name: 'No skills yet' })).toBeVisible()
  await page.getByRole('link', { name: 'Write one yourself' }).click()
  const title = page.getByRole('textbox', { name: 'Title' })
  await expect(title).toBeFocused()
  // Writing in it draws no ring and no border.
  await expect(title).toHaveCSS('outline-style', 'none')
  await expect(title).toHaveCSS('border-top-style', 'none')

  const words = `Words ${Date.now().toString(36)}`
  await title.fill(words)
  // Nothing's written till it's right.
  await expect(page.getByRole('alert')).toContainText('The skill has no description.')
  await page.getByRole('textbox', { name: 'What it’s for' }).fill('How Sam writes app copy. Use when writing words people see.')
  await sheet(page).click()
  await page.keyboard.type('## How you like it\n\n### Buttons say what they do\nSo nobody has to guess.')
  const name = words.toLowerCase().replace(/ /g, '-')
  await expect(page).toHaveURL(new RegExp(`#/skills/${name}$`))
  await expect(page.getByRole('alert')).toHaveCount(0)
  // Checked unasked, once there's past work to check it on.
  await expectFresh(page, 'Buttons say what they do')
  await page.reload()
  await expect(page.getByRole('textbox', { name: 'Title' })).toHaveValue(words)
  await expect(page.getByRole('navigation', { name: 'Your skills' }).getByRole('link', { name: words })).toHaveAttribute('aria-current', 'page')
  await expectFresh(page, 'Buttons say what they do')
})

test('a skill is edited in place and saved as you type, and a part that changed nothing is yours to delete', async ({ page }) => {
  await me().hello()
  const name = fresh('style')
  skill(name, 'Style', ['### Errors are one enum\nWith a message for each.', '### Never unwrap outside tests\nReturn the error instead.'])
  await signIn(page)
  await runsAWeek(page, 80)
  await page.goto('/#/skills')
  await page.getByRole('navigation', { name: 'Your skills' }).getByRole('link', { name: 'Style' }).click()
  await expect(page.getByRole('textbox', { name: 'Title' })).toHaveValue('Style')
  // Checked unasked, once there's past work to check it on.
  await expectFresh(page, 'Errors are one enum')
  // One way to edit: no Edit, no Markdown, and no Remove or Keep it anyway.
  await expect(page.getByRole('link', { name: 'Edit', exact: true })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Markdown' })).toHaveCount(0)

  sql(`update parts set state = 'no_difference', note = 'The same on both past tasks, with or without it' where key = 'never unwrap outside tests' and skill = (select id from skills where name = ${q(name)})`)
  await page.reload()
  // A finding, in the verdict's own words: the same on the question page.
  await expect(note(page, 'Never unwrap outside tests')).toContainText('Your agent already does this')
  await expect(note(page, 'Never unwrap outside tests').locator('.sk-st.finding')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Remove' })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Keep it anyway' })).toHaveCount(0)

  // A part added, and the title changed, are saved as they're typed.
  await sheet(page).click()
  await page.keyboard.press('ControlOrMeta+End')
  await page.keyboard.type('\n\n### A duration is a Duration\nA number doesn’t say which unit.')
  await page.getByRole('textbox', { name: 'Title' }).fill('Style, mostly')
  await expectFresh(page, 'A duration is a Duration')
  await page.reload()
  await expect(page.getByRole('textbox', { name: 'Title' })).toHaveValue('Style, mostly')
  await expect(sheet(page)).toContainText('A number doesn’t say which unit.')

  // What's wrong is said, and nothing's saved till it's right.
  await page.getByRole('textbox', { name: 'What it’s for' }).fill('')
  await expect(page.getByRole('alert')).toContainText('The skill has no description.')
  await page.reload()
  await expect(page.getByRole('textbox', { name: 'What it’s for' })).toHaveValue(`How Sam wants Style done. Use when doing Style.`)

  // One Check, named for the skill, never a count, with no dialog: it checks its parts again,
  // or, while they're being checked, there's that check to stop.
  await expect(page.getByRole('button', { name: /Check \d+ new parts/ })).toHaveCount(0)
  const check = page.getByRole('button', { name: 'Check Style, mostly' })
  await expect(check.or(page.getByRole('button', { name: 'Stop the check' }))).toBeVisible()
  if (await check.isVisible()) {
    await check.click()
    await expect(page.locator('.sk-running').or(page.getByRole('status').filter({ hasText: /past work|runs/ }))).toBeVisible()
  }
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

test('new parts are checked on past work unasked, as kelve redoes it with your agent, with each and without', async ({ page }) => {
  const agent = me()
  await agent.hello()
  await agent.work()
  const name = fresh('checked')
  skill(name, 'Checked', ['### Comment what the code is for\nSo the next person knows.', '### Keep functions short\nSo each does one thing.'])
  await signIn(page)
  await runsAWeek(page, 80)
  // Four tasks where the parts apply: enough to show a change.
  for (const i of [1, 2, 3, 4]) pastTask(`Add main ${i}, that does nothing yet.`)
  // New parts are checked unasked: nothing to press, no dialog.
  await page.goto(`/#/skills/${name}`)
  await expect(page.getByRole('dialog')).toHaveCount(0)
  // Asked for, and nothing's started: it waits for your agent to say what
  // to look for, and says so until a jobs session does.
  const status = page.locator('.sk-running [role=status]')
  await expect(status).toHaveText('Waiting for your agent')
  // Said once, beside the title, with how to start your agent on kelve's jobs.
  await expect(note(page, 'Keep functions short')).not.toContainText('Waiting for your agent')
  await expect(page.locator('.sk-running')).toContainText('Nothing is doing kelve’s jobs.')
  await expect(page.locator('.sk-running').getByRole('button', { name: /^Copy / })).toBeVisible()

  // The agent says what to look for; kelve then starts the runs itself,
  // each the example's stand-in for Claude Code, and says how far it's got.
  const jobs = await agent.work()
  expect(jobs.map((j) => j.kind)).not.toContain('compare')
  expect(jobs.map((j) => j.kind)).not.toContain('judge')
  expect([...new Set(jobs.filter((j) => j.kind === 'signal').map((j) => j.about))]).toEqual(expect.arrayContaining([
    'What shows “Comment what the code is for” in code',
    'What shows “Keep functions short” in code',
  ]))
  // Each run was prepared by kelve, and run by the stand-in from the skills
  // in its copy of the project, where only the run with the part has it:
  // with the part, it follows it; without, it doesn't.
  await expect(note(page, 'Keep functions short')).toContainText('Changes what your agent does', { timeout: 60_000 })
  await expect(note(page, 'Keep functions short')).toContainText(/on 4 of 4 past tasks/)
  await expect(note(page, 'Comment what the code is for')).toContainText('Changes what your agent does', { timeout: 60_000 })
  await expect(page.locator('.sk-running')).toHaveCount(0)
  // Each says what it was checked with, quietly: the model checks use unless you choose.
  await expect(note(page, 'Keep functions short')).toContainText('Checked with Claude Code on Sonnet 5.5')
})

test('a check waits while Claude Code’s command line isn’t signed in, says what to do, and carries on once it is', async ({ page }) => {
  const agent = me()
  await agent.hello()
  writeFileSync(signedOut(), '')
  const name = fresh('signin')
  skill(name, 'Signed in', ['### Keep functions short\nSo each does one thing.'])
  await signIn(page)
  await runsAWeek(page, 80)
  for (const i of [1, 2, 3, 4]) pastTask(`Add main ${i}, that does nothing yet.`)
  await page.goto(`/#/skills/${name}`)
  // kelve asks before a check's first run, and no check starts by itself
  // once it knows: Check says why at once. One begun while kelve last found
  // it signed in finds out from its first run instead.
  const check = page.getByRole('button', { name: 'Check Signed in' })
  await expect(check.or(page.getByRole('button', { name: 'Stop the check' }))).toBeVisible()
  if (await check.isVisible()) await check.click()
  await agent.work()
  const running = page.locator('.sk-running')
  await expect(running.getByRole('status')).toHaveText('Waiting for you', { timeout: 30_000 })
  await expect(running).toContainText('Claude Code’s command line isn’t signed in on this computer. Run claude in a terminal and sign in, then check again.')
  await expect(running.getByRole('button', { name: 'Copy claude' })).toBeVisible()
  // Not stopped: its part still waits to be checked.
  await expect(running.getByRole('button', { name: 'Stop the check' })).toBeVisible()
  // The same on home's line, and in Settings.
  await page.goto('/#/')
  await expect(page.getByRole('status').filter({ hasText: 'Claude Code’s command line isn’t signed in on this computer.' })).toBeVisible()
  await expect(page.getByText('in a terminal and sign in, then check again.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Copy claude' })).toBeVisible()
  await page.goto('/#/settings/checks')
  await expect(page.getByText('Checks are waiting for you')).toBeVisible()
  await expect(page.getByText('Claude Code’s command line isn’t signed in on this computer.')).toBeVisible()

  // Signed in, and Check again: the check carries on, to its verdict.
  rmSync(signedOut())
  await page.goto(`/#/skills/${name}`)
  await page.locator('.sk-running').getByRole('button', { name: 'Check again' }).click()
  await agent.work()
  await expect(note(page, 'Keep functions short')).toContainText('Changes what your agent does', { timeout: 60_000 })
  await expect(page.locator('.sk-running')).toHaveCount(0)
  await page.goto('/#/settings/checks')
  await expect(page.getByText('Check with')).toBeVisible()
  await expect(page.getByText('Checks are waiting for you')).toHaveCount(0)
})

test('while kelve checks, the line says kelve is checking, with its runs done', async ({ page }) => {
  await page.goto('/?example#/example/skills/rust?as=running')
  await expect(page.locator('.sk-running [role=status]')).toHaveText('kelve is checking, 5 of 12 runs done', { useInnerText: false })
  await page.goto('/?example#/example/skills/rust?as=no-agent')
  await page.reload()
  await expect(page.locator('.sk-running [role=status]')).toHaveText('Not started')
  await expect(page.locator('.sk-running')).toContainText('kelve doesn’t start your agent for checks, so nothing’s started.')
  // Stopped, its runs still ending: it says so, never that it's comparing, and there's nothing left to stop.
  await page.goto('/?example#/example/skills/rust?as=stopping')
  await page.reload()
  await expect(page.locator('.sk-running [role=status]')).toHaveText('Stopping the runs')
  await expect(page.locator('.sk-running').getByRole('button')).toHaveCount(0)
  await page.goto('/?example#/example/home?as=stopping')
  await page.reload()
  await expect(page.getByRole('status').filter({ hasText: 'Stopping the runs' })).toBeVisible()
  await page.goto('/?example#/example/settings/checks')
  await page.reload()
  await expect(page.getByRole('switch', { name: 'Let kelve start your agent for checks' })).toHaveAttribute('aria-checked', 'true')
  // The model checks use: Sonnet unless you choose, and why it matters.
  const models = page.getByRole('group', { name: 'Check with' })
  await expect(models.getByRole('button', { name: 'Sonnet 5.5' })).toHaveAttribute('aria-pressed', 'true')
  await models.getByRole('button', { name: 'The model my agent uses' }).click()
  await expect(models.getByRole('button', { name: 'The model my agent uses' })).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByText('A cheaper model makes checks quicker and lighter on your plan')).toBeVisible()
})

test('a check can be stopped, and its parts wait to be checked again', async ({ page }) => {
  await me().hello()
  const name = fresh('stopped')
  skill(name, 'Stopped', ['### Name tests as sentences\nSo a failing test says what broke.'])
  await signIn(page)
  pastTask('Add a test.')
  // Checked unasked as the page reads it, and stopped.
  await page.goto(`/#/skills/${name}`)
  await page.getByRole('button', { name: 'Stop the check' }).click()
  await expect(page.getByRole('status').filter({ hasText: 'Stopped. Those parts aren’t checked yet.' })).toBeVisible()
  await expect(note(page, 'Name tests as sentences')).toContainText('Not checked yet')
  // Stopped, it doesn't start again by itself: the one Check checks it again.
  await page.reload()
  await expect(page.getByRole('button', { name: 'Check Stopped' })).toBeVisible()
})

test('How you work is never checked: its page says so, with no Check and no state beside its parts', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/skills/everywhere')
  await expect(page.getByLabel('Title')).toHaveValue('How you work')
  await expect(page.getByRole('note').filter({ hasText: 'kelve doesn’t check this skill, and it can’t be scored.' })).toBeVisible()
  await expect(page.getByRole('button', { name: /^Check / })).toHaveCount(0)
  // What it was followed in, in real work, still shows: that's no check.
  const margin = page.locator('.sk-margin')
  await expect(margin.getByText('Followed 2 times this week')).toBeVisible()
  await expect(margin).not.toContainText(/checked|Checking|Changes what|Waiting/)
  // The list names it as people read it.
  await expect(page.getByRole('navigation', { name: 'Your skills' }).getByRole('link', { name: /^How you work/ })).toBeVisible()
  // A skill for a kind of work has its Check, and each part's state.
  await page.goto('/?example#/example/skills/rust')
  await expect(page.getByRole('button', { name: 'Check Rust' })).toBeVisible()
  await expect(page.locator('.sk-margin')).toContainText('Changes what your agent does')
})
