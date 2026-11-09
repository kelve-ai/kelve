// Teaching a skill a choice at a time, as people use it (board DebriefPerSkill):
// home's next line is the skill; its page asks one question, with ways to take
// and the code beside; what's on the sheet goes into the skill as written, with
// what you asked your agent to write; the page turns; and what was added can be
// opened from home. Someone new has nothing to pick: their first skill starts
// from their latest work, in its language. The stand-in agent writes
// the debriefs and research, as kelve asks (e2e/debriefs.ts).

import { expect, test } from '@playwright/test'
import { debriefed, researched } from '../debriefs'
import { agent } from '../agent'
import { startKelve } from '../stack'
import { ledger, secret, signIn, world } from '../world'

const unique = (title: string) => `${title} ${Date.now().toString(36)}`

/** Every earlier debrief is sent, as the tests share one kelve: only this one's choices wait. */
async function onlyThisWaiting(page: import('@playwright/test').Page, id: number) {
  for (let other = 1; other < id; other++) await page.request.post(`/api/debriefs/${other}/send`)
}

const sheetOf = (page: import('@playwright/test').Page) => page.locator('.tc-doc').getByRole('textbox')

test('home leads to teaching a skill: take a way, ask, and add it, a choice at a time', async ({ page }) => {
  const { id } = await debriefed(unique('Retries, taught'))
  await signIn(page)
  await onlyThisWaiting(page, id)
  // News from other specs, such as a score, is told first: seen, it goes.
  for (let i = 0; i < 6; i++) {
    const { next } = (await (await page.request.get('/api/home')).json()) as { next: { id: string; kind: string } | null }
    if (!next || next.kind === 'teach') break
    await page.request.post('/api/home/later', { data: { ask: next.id } })
  }
  await page.goto('/#/')
  const next = page.getByRole('region', { name: 'What’s new' })
  await expect(next.getByRole('heading', { name: 'Teach Rust' })).toBeVisible()
  await expect(next.getByRole('link', { name: /Open Rust’s questions/ })).toBeVisible()
  // The work handed over, on the timeline.
  await expect(page.locator('.hm-row').filter({ hasText: /Handed over/ }).filter({ has: page.locator('.px-pile') }).first()).toBeVisible()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/teach\/rust/)

  // Above: my question, a line of why, and my ways, what I did marked.
  await expect(page.getByRole('heading', { level: 2, name: 'When is a crate worth it, rather than a few lines by hand?' })).toBeVisible()
  const ways = page.getByRole('list', { name: 'Ways into a rule' })
  await expect(ways.getByRole('button')).toHaveCount(3)
  await expect(ways.getByText('What I did')).toBeVisible()
  // Below: the sheet, headed with the skill's file, then the part's heading.
  await expect(page.getByText('rust/SKILL.md')).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'The part’s heading' })).toHaveValue('Crates or code by hand')

  // A link opens the code beside, with the page's words as they were; Esc closes it.
  const question = page.getByRole('heading', { level: 2 })
  const width = (await question.boundingBox())!.width
  await page.locator('.tc-here').getByRole('link', { name: 'as here' }).first().click()
  const code = page.getByRole('complementary', { name: 'The code' })
  await expect(code.locator('.ln.hot').first()).toBeVisible()
  expect((await question.boundingBox())!.width).toBe(width)
  // Close sits with Full width, and ⌘P is there in the half-width pane too.
  await expect(code.getByRole('button', { name: 'Close' })).toBeVisible()
  await expect(code.getByRole('button', { name: 'Find a file or a name' })).toBeInViewport()
  // The whole file opens around the lines read, leaving them where they were,
  // or as near as the file's start allows.
  const hot = code.locator('.ln.hot').first()
  const was = Math.round((await hot.boundingBox())!.y)
  await code.locator('.hunk-h').getByRole('button', { name: 'Whole file' }).click()
  await expect(code.getByRole('button', { name: 'Whole file' }).first()).toHaveAttribute('aria-pressed', 'true')
  await expect.poll(async () => {
    const y = Math.round((await code.locator('.ln.hot').first().boundingBox())!.y)
    const top = await code.locator('.vw-s').evaluate((e) => e.scrollTop)
    return y === was || (top === 0 && y <= was)
  }).toBe(true)
  await page.keyboard.press('Escape')
  await expect(code).toHaveCount(0)

  // 2 takes the second way: it starts the sheet, in your words, with the why left for you.
  await expect(sheetOf(page)).toBeVisible()
  await page.keyboard.press('2')
  const sheet = sheetOf(page)
  await expect(sheet).toContainText('A crate whenever one does the job, because')
  await expect(page.getByText('You took')).toBeVisible()
  await page.keyboard.type('two callers need the same limit.')
  // ? asks: your agent writes it, and it lands on the sheet.
  await page.keyboard.press('Enter')
  await page.keyboard.press('Enter')
  await page.keyboard.type('? Write the example of a crate worth adding')
  await page.keyboard.press('Enter')
  await page.waitForTimeout(700)
  await researched(id, 1, '#### What your agent wrote\n\n```toml\n[dependencies]\ngovernor = "0.6"\n```\n')
  await expect(sheet).toContainText('governor', { timeout: 10_000 })

  // ⌘↵ adds it: the page turns, and says it was sent, and that it isn't checked yet.
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect(page.locator('.tc-turn')).toContainText('Sent to Rust: Crates or code by hand. Not checked yet.')
  await expect(page.getByRole('heading', { level: 2, name: 'How soon should something try again?' })).toBeVisible()
  const skill = (await (await page.request.get('/api/skills/rust')).json()) as { markdown: string }
  expect(skill.markdown).toContain('### Crates or code by hand')
  expect(skill.markdown).toContain('two callers need the same limit.')
  expect(skill.markdown).toContain('governor')
  expect(skill.markdown).not.toContain('? Write the example')

  // Not now: nothing left for Rust today.
  // Not now takes Option, so a letter typed anywhere never puts one off.
  const now = await page.locator('.tc-brief h2').textContent()
  await page.keyboard.press('l')
  await expect(page.locator('.tc-brief h2')).toHaveText(now ?? '')
  // Put off, one after another, until nothing's left for Rust today.
  const done = page.getByRole('heading', { level: 1, name: 'That’s Rust for now.' })
  for (let i = 0; i < 12 && !(await done.isVisible()); i++) {
    await page.keyboard.press('Alt+l')
    await page.waitForTimeout(300)
  }
  await expect(done).toBeVisible()

  // On home, what was added is a line on the timeline, opening the skill:
  // nothing is done on home.
  await page.goto('/#/')
  const added = page.locator('.hm-row', { hasText: 'Added to Rust: crates or code by hand' })
  await expect(added.getByRole('button', { name: 'Undo' })).toHaveCount(0)
  await added.getByRole('link', { name: 'Open' }).click()
  await expect(page).toHaveURL(/#\/skills\/rust/)
})

test('someone new starts their first skill from their latest work, with nothing to pick', async ({ page, browserName }) => {
  const port = Number(process.env.E2E_PICK_PORT ?? 4665) + (browserName === 'webkit' ? 2 : 0)
  const fresh = await startKelve(port, world().graph, { log: `e2e/.pick-${browserName}.log` })
  try {
    // Work the agent did before kelve, in Rust, found as "Open kelve" is said
    // there: its first question starts at once, and its skill is Rust.
    const root = ledger()
    await fetch(`${fresh.base}/api/agent/first`, {
      method: 'POST',
      headers: { authorization: `Bearer ${secret(fresh)}`, 'content-type': 'application/json' },
      body: JSON.stringify({ path: root }),
    })
    await agent(fresh.base, secret(fresh)).work()
    await signIn(page, fresh)
    // Left, the first run stays left: home opens its questions.
    await page.goto(`${fresh.base}/#/first-run`)
    await expect(page).toHaveURL(/#\/debrief\/\d+/)
    await page.getByRole('link', { name: 'Home', exact: true }).click()
    const next = page.getByRole('region', { name: 'What’s new' })
    await expect(next.getByRole('heading', { name: /Your first question|Teach Rust/ })).toBeVisible({ timeout: 10_000 })
    await page.goto(`${fresh.base}/#/teach/rust`)
    await expect(page).toHaveURL(/#\/teach\/rust/)
    // A skill they haven't got: the sheet starts it, saying only when it's used.
    await expect(page.getByText('New skill')).toBeVisible()
    await expect(page.getByRole('heading', { level: 1, name: 'Rust' })).toBeVisible()
    await expect(page.getByText('Use when reading, writing or reviewing Rust.')).toBeVisible()
    await expect(sheetOf(page)).toBeVisible()
    await page.keyboard.press('1')
    await expect(sheetOf(page)).toContainText(', because')
    // Left hanging on "because": it asks for the rest before it goes in.
    await page.keyboard.press('ControlOrMeta+Enter')
    await expect(page.getByRole('alert')).toContainText('It ends on “because”, with nothing after.')
    await page.keyboard.type('a little code is easier to read than a dependency.')
    await expect(page.getByRole('alert')).toHaveCount(0)
    await page.keyboard.press('ControlOrMeta+Enter')
    await expect(page.locator('.tc-turn')).toContainText('Sent to Rust')
    const skill = (await (await page.request.get(`${fresh.base}/api/skills/rust`)).json()) as { markdown: string }
    expect(skill.markdown).toContain('a little code is easier to read than a dependency.')
  } finally {
    fresh.stop()
  }
})
