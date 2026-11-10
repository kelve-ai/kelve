// The one-question loop, as people use it (boards LoopHandOver, LoopGoDeeper,
// PartHintsAsk): work handed over opens on one question, its lines beside on
// a link; Tab takes the draft and ↵ makes it a part of the skill, its check
// asked for by itself; One more is the next question, never a list; Skip,
// beside the answer's keys, lets a question go, and Esc never does: it goes
// home, and the question stays; going deeper in a skill is the same page; a part
// left hanging gets one question under it, whose answer is its next
// paragraph; a `?` line asks the agent, and what it finds lands faint under
// it; and someone new starts their first skill from their latest work. The stand-in agent writes the debriefs, as kelve asks
// (e2e/debriefs.ts).

import { expect, type Page, test } from '@playwright/test'
import { debriefed, freshWords, researched, writeDebriefAs } from '../debriefs'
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
  await expect(page.locator('.qp-draft')).toContainText('Write it by hand while it')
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
  await expect(answerOf(page)).toContainText('Write it by hand while it')
  await page.keyboard.press('Enter')
  const part = page.locator('.qp-part')
  await expect(part.getByRole('heading', { level: 2, name: `Libraries for ${words}` })).toBeVisible()
  await expect(part.locator('.qp-fn')).toHaveText('rust/SKILL.md')
  await expect(part.locator('.qp-st')).toBeVisible()
  const skill = (await (await page.request.get('/api/skills/rust')).json()) as { markdown: string }
  expect(skill.markdown).toContain(`### Libraries for ${words}`)
  expect(skill.markdown).toContain('Write it by hand while it')

  // One more: the next question, never counted.
  const more = page.getByRole('button', { name: /One more\?/ })
  await expect(more).toBeVisible()
  await expect(page.locator('body')).not.toContainText(/\d+ (more|questions|choices)/)
  await page.keyboard.press('Enter')
  await expect(page.locator('.qp-qq')).toHaveText(`What pause for ${words.split(' ').map((w) => [...w].reverse().join('')).join(' ')}?`)
  // Skip's own key lets it go, and stops: what was added stays, and nothing waits.
  await answerOf(page).click()
  await page.keyboard.press('Alt+KeyS')
  await expect(page.locator('.qp-qq')).toHaveCount(0)
  await expect(more).toHaveCount(0)
  await expect(part.getByRole('heading', { level: 2, name: `Libraries for ${words}` })).toBeVisible()
  // Esc is home.
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/$/)
})

test('Esc goes home and keeps the question; Skip, beside the answer’s keys, lets it go and offers the next', async ({ page }) => {
  const { id } = await debriefed(unique('Retries, let go'), undefined, freshWords())
  await signIn(page)
  await onlyThisWaiting(page, id)
  const skips: string[] = []
  page.on('request', (r) => {
    if (r.url().endsWith('/api/teach/skip')) skips.push(r.postData() ?? '')
  })
  await page.goto(`/#/q/${id}`)
  const first = await page.locator('.qp-qq').textContent()
  await expect(answerOf(page)).toBeFocused()
  // The corner says where Esc goes, and nothing else: it never lets a question go.
  await expect(page.locator('.fx')).toHaveText(/^Home\s*Esc$/)
  // Esc goes home, at once, from where you write, and the question is kept.
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/$/)
  expect(skips).toEqual([])
  await page.goto(`/#/q/${id}`)
  await expect(page.locator('.qp-qq')).toHaveText(first ?? '')
  // With the code open beside it, the first Esc closes that, and the next goes home.
  await page.locator('.qp-ctx').getByRole('link').first().click()
  const code = page.getByRole('complementary', { name: 'The code' })
  await expect(code).toBeVisible()
  // The code sits at the top of the page from the start, with nothing to scroll.
  expect((await code.boundingBox())?.y).toBe(0)
  expect(await page.evaluate(() => document.documentElement.scrollHeight <= window.innerHeight)).toBe(true)
  await page.keyboard.press('Escape')
  await expect(code).toHaveCount(0)
  await expect(page).toHaveURL(new RegExp(`#/q/${id}`))
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/$/)
  expect(skips).toEqual([])
  await page.goto(`/#/q/${id}`)
  await expect(page.locator('.qp-qq')).toHaveText(first ?? '')

  // Skip is its own action, beside the draft's Tab. A letter s is a letter.
  const skip = page.getByRole('button', { name: 'Skip' })
  await expect(page.locator('.qp-draft').getByRole('button', { name: 'Skip' })).toBeVisible()
  await answerOf(page).click()
  await page.keyboard.type('s')
  await expect(answerOf(page)).toContainText('s')
  await expect(page.locator('.qp-qq')).toBeVisible()
  expect(skips).toEqual([])
  // Written in, it's beside ↵, at the end of what you wrote: a click lets the question go.
  await skip.click()
  await expect(page.locator('.qp-qq')).toHaveCount(0)
  await expect(page).toHaveURL(new RegExp(`#/q/${id}`))
  expect(skips).toHaveLength(1)
  const more = page.getByRole('button', { name: /One more\?/ })
  await expect(more).toBeVisible()
  // One more is the next, never the one let go.
  await page.keyboard.press('Enter')
  await expect(page.locator('.qp-qq')).toBeVisible()
  expect(await page.locator('.qp-qq').textContent()).not.toBe(first)
  // Its own key, S with Option or Alt while you write, lets that one go too.
  await expect(answerOf(page)).toBeFocused()
  await page.keyboard.press('Alt+KeyS')
  await expect(page.locator('.qp-qq')).toHaveCount(0)
  expect(skips).toHaveLength(2)
  // Esc is home.
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/$/)
})

test('a ? line asks your agent: it says it’s looking, what it finds lands faint under the line, Tab takes it, and the question stays out of the skill', async ({ page }) => {
  const words = freshWords()
  const { id } = await debriefed(unique('Retries, looked into'), undefined, words)
  await signIn(page)
  await onlyThisWaiting(page, id)
  await page.goto(`/#/q/${id}`)
  const looks = () => page.request.get(`/api/q/${id}`).then(async (r) => {
    const { question } = (await r.json()) as { question: { debrief: number; key: string } }
    return (await (await page.request.get(`/api/teach/research?debrief=${question.debrief}&key=${encodeURIComponent(question.key)}`)).json()) as Array<{ question: string }>
  })

  // ↵ on a `?` line asks, rather than ending the answer; the line under it says so, faintly.
  await answerOf(page).click()
  await page.keyboard.type('By hand.')
  await page.keyboard.press('Shift+Enter')
  await page.keyboard.type('? is 5 tries too many')
  await page.keyboard.press('Enter')
  const said = page.locator('.qp-a .wr-said')
  await expect(said).toHaveText(/^(Your agent is looking into it\.|Waiting for your agent to look into it\.)$/)
  await expect(page.locator('.qp-part')).toHaveCount(0)
  // Esc lets it go: the question stays, and nothing waits for your agent.
  await page.keyboard.press('Escape')
  await expect(said).toHaveCount(0)
  await expect(page.locator('.qp-qq')).toBeVisible()
  expect(await looks()).toEqual([])

  // Asked on the line under, what the agent finds lands there, faint, with its sources, never a table.
  await page.keyboard.type('? does a crate retry 429')
  await page.keyboard.press('Enter')
  await expect(said).toBeVisible()
  await researched(id, 0, '#### What your agent found\n\nA crate retries **429** only if you ask it to.\n\n- **By hand**: no dependency, but more to look after.\n- A crate: less code, but a dependency.\n\n**It suggests** keeping it by hand.\n\nSources: [RFC 6585](https://www.rfc-editor.org/rfc/rfc6585)\n')
  const found = page.locator('.qp-a .wr-found')
  await expect(found).toContainText('A crate retries 429 only if you ask it to.')
  await expect(found).toContainText('Sources: RFC 6585')
  await expect(found.locator('table')).toHaveCount(0)
  await expect(said).toHaveCount(0)

  // Tab takes it, in place; ↵ makes the answer a part, without the `?` lines.
  await page.keyboard.press('Tab')
  await expect(found).toHaveCount(0)
  await expect(answerOf(page)).toContainText('It suggests keeping it by hand.')
  await page.keyboard.press('Enter')
  const part = page.locator('.qp-part')
  await expect(part.locator('.qp-body')).toContainText('A crate retries 429 only if you ask it to.')
  await expect(part.locator('.qp-body')).not.toContainText('does a crate retry')
  const skill = (await (await page.request.get('/api/skills/rust')).json()) as { markdown: string }
  expect(skill.markdown).toContain('By hand.')
  expect(skill.markdown).not.toContain('? does a crate retry 429')
  expect(skill.markdown).not.toContain('? is 5 tries too many')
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
    await fresh.stop()
  }
})

test('on the first run, the question asked and the first skill agree, and only your own Skip lets a question go', async ({ page, browserName }) => {
  const port = Number(process.env.E2E_PICK_PORT ?? 4665) + 1 + (browserName === 'webkit' ? 2 : 0)
  const fresh = await startKelve(port, world().graph, { log: `e2e/.first-skill-${browserName}.log` })
  try {
    // The work is in Rust, but the agent's first question is about its
    // TypeScript, as in a change across both: that's the first question.
    const res = await fetch(`${fresh.base}/api/agent/first`, {
      method: 'POST',
      headers: { authorization: `Bearer ${secret(fresh)}`, 'content-type': 'application/json' },
      body: JSON.stringify({ path: ledger() }),
    })
    const { opened } = (await res.json()) as { opened: number }
    await writeDebriefAs(opened, (d) => d.replace(/^(### .+)$/m, '$1\n- skill: typescript\n- about: Use when writing TypeScript.'), fresh)
    await signIn(page, fresh)
    const skips: string[] = []
    page.context().on('request', (r) => {
      if (r.url().endsWith('/api/teach/skip')) skips.push(r.postData() ?? '')
    })
    await page.goto(`${fresh.base}/#/first-run`)
    await expect(page).toHaveURL(/#\/q\/\d+/)
    const into = page.locator('.fr-into')
    await expect(page.locator('.qp-qq')).toHaveText('When does a library earn its place over a little code by hand?')
    await expect(into).toHaveText('It goes into TypeScript, your agent’s first skill.')
    const firstRun = async () => (await (await page.request.get(`${fresh.base}/api/first-run`)).json()) as { skill: string; answered: boolean }
    expect((await firstRun()).skill).toBe('TypeScript')

    // Neither a second tab, a reload, nor the first Esc, which closes the
    // code, lets it go.
    const second = await page.context().newPage()
    await second.goto(page.url())
    await expect(second.locator('.qp-qq')).toBeVisible()
    await second.close()
    await page.reload()
    await expect(page.locator('.qp-qq')).toHaveText('When does a library earn its place over a little code by hand?')
    await page.locator('.qp-ctx').getByRole('link').first().click()
    const code = page.getByRole('complementary', { name: 'The code' })
    await expect(code).toBeVisible()
    // Its edge drags, or steps with the arrow keys, wider.
    const wide = async () => (await code.boundingBox())?.width ?? 0
    const before = await wide()
    await code.getByRole('separator', { name: 'The width of the code' }).focus()
    await page.keyboard.press('ArrowLeft')
    await expect.poll(wide).toBeGreaterThan(before)
    await page.keyboard.press('Escape')
    await expect(code).toHaveCount(0)
    await expect(page.locator('.qp-qq')).toBeVisible()
    expect(skips).toEqual([])

    // Your own Skip lets it go, once; One more is the next, in Rust, and the
    // line under it says so.
    await answerOf(page).click()
    await page.keyboard.press('Alt+KeyS')
    await expect(page.getByRole('button', { name: /One more\?/ })).toBeVisible()
    expect(skips).toHaveLength(1)
    await page.keyboard.press('Enter')
    await expect(page.locator('.qp-qq')).toBeVisible()
    await expect(into).toHaveText('It goes into Rust, your agent’s first skill.')
    // Answered, Rust is the first skill, and the first run is over.
    await answerOf(page).click()
    await page.keyboard.press('Tab')
    await page.keyboard.press('Enter')
    await expect(page.locator('.qp-part .qp-fn')).toHaveText('rust/SKILL.md')
    await expect(into).toHaveCount(0)
    await expect.poll(async () => (await firstRun()).answered).toBe(true)
    expect((await firstRun()).skill).toBe('Rust')
    // Leaving lets nothing else go, and home no longer offers the first question.
    await page.getByRole('link', { name: 'Home', exact: true }).click()
    await expect(page).toHaveURL(/#\/$/)
    await expect(page.getByRole('heading', { name: 'Your first question' })).toHaveCount(0)
    expect(skips).toHaveLength(1)
    // A pile with nothing to ask says so, in a line, with the way home.
    await page.goto(`${fresh.base}/#/teach/python`)
    await expect(page.getByText('Nothing waits to be asked in Python for now.')).toBeVisible()
    await expect(page.getByRole('link', { name: /Home/ }).last()).toBeVisible()
  } finally {
    await fresh.stop()
  }
})
