// The one-question loop, as people use it (boards LoopHandOver, LoopGoDeeper,
// PartHintsAsk): work handed over opens on one question, its lines beside on
// a link; Tab takes the draft and ↵ makes it a part of the skill, its check
// asked for by itself; One more is the next question, never a list; Esc lets
// a question go and stops; going deeper in a skill is the same page; a part
// left hanging gets one question under it, whose answer is its next
// paragraph; and someone new starts their first skill from their latest
// work. The stand-in agent writes the debriefs, as kelve asks
// (e2e/debriefs.ts).

import { expect, type Page, test } from '@playwright/test'
import { debriefed, freshWords } from '../debriefs'
import { agent } from '../agent'
import { startKelve } from '../stack'
import { ledger, secret, signIn, world } from '../world'

const unique = (title: string) => `${title} ${Date.now().toString(36)}`

/** Every earlier debrief's questions are let go, twice, as the tests share one kelve: only this one's wait. */
async function onlyThisWaiting(page: Page, id: number) {
  for (let other = 1; other < id; other++) {
    for (let i = 0; i < 6; i++) {
      const { question } = (await (await page.request.get(`/api/q/${other}`)).json()) as { question: { debrief: number; key: string } | null }
      if (!question) break
      for (let twice = 0; twice < 2; twice++) await page.request.post('/api/teach/skip', { data: { debrief: question.debrief, key: question.key } })
    }
  }
}

/** The answer line, where you write. */
const answerOf = (page: Page) => page.locator('.qp-a').last().getByRole('textbox')

test('work handed over opens on one question: take the draft, it becomes a part, then one more or stop', async ({ page }) => {
  const title = unique('Retries, asked')
  const words = freshWords()
  const { id } = await debriefed(title, undefined, words)
  await signIn(page)
  await onlyThisWaiting(page, id)
  await page.goto(`/#/q/${id}`)

  // What the agent did, the question, and the draft, with no header: one quiet way back.
  await expect(page.getByText(`Your agent handed over ${title}`, { exact: false })).toBeVisible()
  await expect(page.locator('.qp-qq')).toHaveText(`Which libraries for ${words}?`)
  await expect(page.locator('.qp-draft')).toContainText('By hand while it')
  await expect(page.getByRole('navigation', { name: 'kelve' })).toHaveCount(0)
  await expect(page.getByRole('link', { name: 'Home', exact: true })).toBeVisible()

  // Its lines open beside; Esc closes them.
  await page.locator('.qp-ctx').getByRole('link', { name: 'a few lines' }).click()
  const code = page.getByRole('complementary', { name: 'The code' })
  await expect(code.locator('.ln.hot').first()).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(code).toHaveCount(0)

  // Tab takes the draft; ↵ makes it a part of Rust, under the agent's heading, checked unasked.
  await answerOf(page).click()
  await page.keyboard.press('Tab')
  await expect(answerOf(page)).toContainText('By hand while it')
  await page.keyboard.press('Enter')
  const part = page.locator('.qp-part')
  await expect(part.getByRole('heading', { level: 2, name: `Libraries for ${words}` })).toBeVisible()
  await expect(part.locator('.qp-fn')).toHaveText('rust/SKILL.md')
  await expect(part.locator('.qp-st')).toBeVisible()
  const skill = (await (await page.request.get('/api/skills/rust')).json()) as { markdown: string }
  expect(skill.markdown).toContain(`### Libraries for ${words}`)
  expect(skill.markdown).toContain('By hand while it')

  // One more: the next question, never counted.
  const more = page.getByRole('button', { name: /One more\?/ })
  await expect(more).toBeVisible()
  await expect(page.locator('body')).not.toContainText(/\d+ (more|questions|choices)/)
  await page.keyboard.press('Enter')
  await expect(page.locator('.qp-qq')).toHaveText(`What pause for ${words.split(' ').map((w) => [...w].reverse().join('')).join(' ')}?`)
  // Esc lets it go, and stops: what was added stays, and nothing waits.
  await answerOf(page).click()
  await page.keyboard.press('Escape')
  await expect(page.locator('.qp-qq')).toHaveCount(0)
  await expect(more).toHaveCount(0)
  await expect(part.getByRole('heading', { level: 2, name: `Libraries for ${words}` })).toBeVisible()
  // Esc again is home.
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/$/)
})

test('Esc on a first question lets it go, offers the next if there is one, and Esc again goes home', async ({ page }) => {
  const { id } = await debriefed(unique('Retries, let go'), undefined, freshWords())
  await signIn(page)
  await onlyThisWaiting(page, id)
  await page.goto(`/#/q/${id}`)
  const first = await page.locator('.qp-qq').textContent()
  await expect(answerOf(page)).toBeFocused()
  // The first Esc lets the question go: it stays on the page, never home in one press.
  await page.keyboard.press('Escape')
  await expect(page.locator('.qp-qq')).toHaveCount(0)
  await expect(page).toHaveURL(new RegExp(`#/q/${id}`))
  const more = page.getByRole('button', { name: /One more\?/ })
  await expect(more).toBeVisible()
  // One more is the next, never the one let go.
  await page.keyboard.press('Enter')
  await expect(page.locator('.qp-qq')).toBeVisible()
  expect(await page.locator('.qp-qq').textContent()).not.toBe(first)
  await page.keyboard.press('Escape')
  await expect(page.locator('.qp-qq')).toHaveCount(0)
  // Esc again is home.
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/$/)
})

test('going deeper is the same page: your own words, and one question under a part left hanging', async ({ page }) => {
  const { id } = await debriefed(unique('Retries, deeper'), undefined, freshWords())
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
  await expect(next.getByRole('link', { name: /Open Rust’s questions/ })).toBeVisible()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/teach\/rust/)
  await expect(page.locator('.qp-wk')).toContainText('Rust')
  const question = await page.locator('.qp-qq').textContent()
  expect(question).toBeTruthy()

  // Typing writes over the draft; left hanging, kelve asks one question under it.
  await answerOf(page).click()
  await page.keyboard.type('A crate once two callers need it, because')
  await page.keyboard.press('Enter')
  const part = page.locator('.qp-part')
  await expect(part.locator('.qp-body')).toContainText('A crate once two callers need it, because')
  await expect(part.locator('.qp-uq')).toHaveText('It ends on “because”. What comes after it?')
  await expect(page.getByRole('button', { name: /One more\?/ })).toHaveCount(0)
  // The answer is the part's next paragraph; nothing rewrites the part.
  await answerOf(page).click()
  await page.keyboard.type('Before that, a few lines are easier to read than a dependency.')
  await page.keyboard.press('Enter')
  await expect(part.locator('.qp-uq')).toHaveCount(0)
  await expect(part.locator('.qp-body')).toContainText('easier to read than a dependency')
  const skill = (await (await page.request.get('/api/skills/rust')).json()) as { markdown: string }
  expect(skill.markdown).toContain('A crate once two callers need it, because\n\nBefore that, a few lines are easier to read than a dependency.')
})

test('someone new starts on their first question, from their latest work, with nothing to pick', async ({ page, browserName }) => {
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
    await page.goto(`${fresh.base}/#/first-run`)
    await expect(page).toHaveURL(/#\/q\/\d+/)
    // Which work it's from, the question, and where the answer goes.
    await expect(page.locator('.fr-wk')).toBeVisible()
    await expect(page.locator('.qp-qq')).toBeVisible()
    await expect(page.locator('.fr-into')).toContainText('It goes into Rust, your agent’s first skill.')
    // Taken, it starts the skill.
    await answerOf(page).click()
    await page.keyboard.press('Tab')
    await page.keyboard.press('Enter')
    const heading = (await page.locator('.qp-part h2').textContent()) ?? ''
    expect(heading).toBeTruthy()
    const skill = (await (await page.request.get(`${fresh.base}/api/skills/rust`)).json()) as { markdown: string }
    expect(skill.markdown).toContain(`### ${heading}`)
  } finally {
    fresh.stop()
  }
})
