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
import { debriefed } from '../debriefs'
import { agent } from '../agent'
import { startKelve } from '../stack'
import { ledger, secret, signIn, world } from '../world'

const unique = (title: string) => `${title} ${Date.now().toString(36)}`

/** Every earlier debrief is sent, as the tests share one kelve: only this one's questions wait. */
async function onlyThisWaiting(page: Page, id: number) {
  for (let other = 1; other < id; other++) await page.request.post(`/api/debriefs/${other}/send`)
}

/** The answer line, where you write. */
const answerOf = (page: Page) => page.locator('.qp-a').last().getByRole('textbox')

test('work handed over opens on one question: take the draft, it becomes a part, then one more or stop', async ({ page }) => {
  const title = unique('Retries, asked')
  const { id } = await debriefed(title)
  await signIn(page)
  await onlyThisWaiting(page, id)
  await page.goto(`/#/q/${id}`)

  // What the agent did, the question, and the draft, with no header: one quiet way back.
  await expect(page.getByText(`Your agent handed over ${title}`, { exact: false })).toBeVisible()
  await expect(page.locator('.qp-qq')).toHaveText('When is a crate worth it, rather than a few lines by hand?')
  await expect(page.locator('.qp-draft')).toContainText('By hand while it')
  await expect(page.getByRole('navigation', { name: 'kelve' })).toHaveCount(0)
  await expect(page.locator('.qp-fx').getByRole('link', { name: 'Home' })).toBeVisible()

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
  await expect(part.getByRole('heading', { level: 2, name: 'Crates or code by hand' })).toBeVisible()
  await expect(part.locator('.qp-fn')).toHaveText('rust/SKILL.md')
  await expect(part.locator('.qp-st')).toBeVisible()
  const skill = (await (await page.request.get('/api/skills/rust')).json()) as { markdown: string }
  expect(skill.markdown).toContain('### Crates or code by hand')
  expect(skill.markdown).toContain('By hand while it')

  // One more: the next question, never counted.
  const more = page.getByRole('button', { name: /One more\?/ })
  await expect(more).toBeVisible()
  await expect(page.locator('body')).not.toContainText(/\d+ (more|questions|choices)/)
  await page.keyboard.press('Enter')
  await expect(page.locator('.qp-qq')).toHaveText('How soon should something try again?')
  // Esc lets it go, and stops: what was added stays, and nothing waits.
  await answerOf(page).click()
  await page.keyboard.press('Escape')
  await expect(page.locator('.qp-qq')).toHaveCount(0)
  await expect(more).toHaveCount(0)
  await expect(part.getByRole('heading', { level: 2, name: 'Crates or code by hand' })).toBeVisible()
  // Esc again is home.
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/$/)
})

test('going deeper is the same page: your own words, and one question under a part left hanging', async ({ page }) => {
  const { id } = await debriefed(unique('Retries, deeper'))
  await signIn(page)
  await onlyThisWaiting(page, id)
  await page.goto('/#/')
  const next = page.getByRole('region', { name: 'Next' })
  await expect(next.getByRole('link', { name: /Rust/ })).toBeVisible()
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

test('someone new picks what their agent gets better at first, and starts that skill from their latest work', async ({ page, browserName }) => {
  const port = Number(process.env.E2E_PICK_PORT ?? 4665) + (browserName === 'webkit' ? 2 : 0)
  const fresh = await startKelve(port, world().graph, { log: `e2e/.pick-${browserName}.log` })
  try {
    // Work the agent did before kelve, found as "Open kelve" is said there.
    const root = ledger()
    await fetch(`${fresh.base}/api/agent/first`, {
      method: 'POST',
      headers: { authorization: `Bearer ${secret(fresh)}`, 'content-type': 'application/json' },
      body: JSON.stringify({ path: root }),
    })
    await signIn(page, fresh)
    await page.goto(`${fresh.base}/#/`)
    const next = page.getByRole('region', { name: 'Next' })
    await expect(next.getByRole('button', { name: 'What should I get better at first?' })).toBeVisible()
    // Picked: the first debrief is of that, from the latest work, at once.
    await next.getByRole('button', { name: /Rust/ }).first().click()
    await expect(next.getByText('Rust, first.')).toBeVisible()
    await agent(fresh.base, secret(fresh)).work()
    await expect(next.getByRole('link', { name: /Start your Rust skill/ })).toBeVisible({ timeout: 10_000 })
    await page.keyboard.press('Enter')
    await expect(page).toHaveURL(/#\/teach\/rust/)
    // One question, with the agent's draft: taken, it starts the skill.
    await expect(page.locator('.qp-qq')).toBeVisible()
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
