// Home and the debrief, as people use them (boards Home, DebriefTeach and its
// states): the agent hands its work over and writes its debrief; home asks you
// to read it; you accept or change what it did, look into how it went about it,
// have an idea explained, teach it in your own words, and send it, which keeps
// your agent a job to redo it and to place what you taught. A small change can
// be debriefed anyway. The viewer shows each file, each decision beside its
// lines. The stand-in agent writes the debriefs, the
// research and the explanations, as kelve asks (e2e/debriefs.ts).

import { expect, test } from '@playwright/test'
import { debriefed, explained, handOver, researched } from '../debriefs'
import { startKelve } from '../stack'
import { me, signIn, world } from '../world'

/** A title no other test, or run, has. */
const unique = (title: string) => `${title} ${Date.now().toString(36)}`

test('home asks you to read the debrief: you accept or change what it did, and teach it from how it did it', async ({ page }) => {
  const title = unique('Retries that back off')
  const { id } = await debriefed(title)
  await signIn(page)
  await page.goto('/#/')
  const bubble = page.getByRole('region', { name: 'From your agent' })
  await bubble.locator('.hm-ask').filter({ hasText: title }).getByRole('link', { name: 'Read the debrief' }).click()
  await expect(page).toHaveURL(new RegExp(`#/debrief/${id}`))
  await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible()
  await expect(page.getByText('2 decisions to accept or change')).toBeVisible()

  // A phrase leads to its lines, on the facing page.
  const code = page.getByRole('complementary', { name: 'The code' })
  await page.getByRole('link', { name: 'waits before trying again' }).click()
  await expect(code.locator('.ln.hot').first()).toContainText('wait')

  // Accepting it makes no skill: it goes quiet, and can be taken back.
  const wait = page.locator('[data-item="d1"]')
  await wait.getByRole('button', { name: 'Accept' }).click()
  await expect(page.locator('.dn[data-item="d1"]')).toBeVisible()

  // Another way: you write it in the page, and your agent redoes it.
  const start = page.locator('[data-item="d2"]')
  await start.getByRole('button', { name: 'Change' }).click()
  const change = start.getByRole('textbox', { name: /How you want it/ })
  await expect(change).toBeFocused()
  await expect(change).toHaveCSS('outline-style', 'none')
  await change.pressSequentially('Start from half a second.')
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect(start.getByText('I’ll redo this next time you message me.')).toBeVisible()

  // How it went about it: the term opens its explanation where it's said.
  const how = page.locator('[data-item="a3"]')
  await how.getByRole('button', { name: 'Exponential backoff' }).click()
  await expect(how.getByText('I’ll explain Exponential backoff next time I work')).toBeVisible()
  await explained(id, 'Exponential backoff', 'In this change, `wait()` doubles each wait: 200, 400, 800 milliseconds.')
  await page.reload()
  await how.getByRole('button', { name: 'Exponential backoff' }).click()
  await expect(how.getByText('doubles each wait')).toBeVisible()
  await how.getByRole('button', { name: 'I know this' }).click()
  const known = (await (await page.request.get('/api/known')).json()) as string[]
  expect(known).toContain('Exponential backoff')

  // Teaching: straight in the page, with no box, and it says where it goes.
  await how.getByRole('button', { name: 'Teach your agent' }).click()
  const teach = how.getByRole('textbox', { name: 'What you’re teaching your agent' })
  await expect(teach).toBeFocused()
  await expect(teach).toHaveCSS('outline-style', 'none')
  await expect(how.getByRole('button', { name: 'Teach it' })).toHaveCount(0)
  await teach.pressSequentially('Use a crate for this once it needs more than a loop.')
  await expect(how.getByText('Goes in your')).toBeVisible()
  // A draft keeps itself.
  await expect.poll(async () => {
    const v = (await (await page.request.get(`/api/debriefs/${id}`)).json()) as { approach: Array<{ teaching: { words: string } }> }
    return v.approach[0].teaching.words
  }).toContain('Use a crate')
  await how.getByRole('button', { name: 'Teach it' }).click()
  await expect(how.getByText('I’ll do this from now on.')).toBeVisible()

  // What happens when it's sent, then sent.
  const fin = page.locator('#fin')
  await expect(fin.getByText('I’ll redo decision 2 next time you message me.')).toBeVisible()
  await expect(fin.getByText(/What you taught me goes into/)).toBeVisible()
  await expect(fin.getByText('That’s 1 thing a standard agent was never told.')).toBeVisible()
  await page.getByRole('button', { name: 'Send to your agent' }).click()
  await expect(page.getByText('You taught me 1 thing a standard agent was never told.')).toBeVisible()

  // What to redo waits for your agent, as a job of its own, with what you said.
  await expect
    .poll(async () => (await me().kept()).filter((k) => k.kind === 'redo').length, { timeout: 20_000 })
    .toBe(1)
  const redo = (await me().work()).find((j) => j.kind === 'redo')
  expect(JSON.stringify(redo?.material)).toContain('Start from half a second.')

  // Home: done, a line on the timeline.
  await page.getByRole('link', { name: 'Back to home' }).click()
  const line = page.locator('.hm-row').filter({ hasText: title })
  await expect(line.getByRole('link', { name: 'Open' })).toBeVisible()
  await expect(page.locator('.hm-ask').filter({ hasText: title })).toHaveCount(0)
})

test('your agent looks into how it went about it, and you start teaching from what it found', async ({ page }) => {
  const title = unique('Retries, looked into')
  const { id } = await debriefed(title)
  await signIn(page)
  await page.goto(`/#/debrief/${id}`)
  const how = page.locator('[data-item="a3"]')
  await how.getByRole('button', { name: 'Look into it' }).click()
  await expect(how.getByText('I’ll look into it next time I work')).toBeVisible()
  // Home says what waits for your agent.
  await page.goto('/#/')
  await expect(page.getByRole('main').getByText(/I’ll look into your/)).toBeVisible()

  await researched(id, 3, '#### What your agent found\n\nStart from **half a second**: a blip passes, and nobody waits long.\n\n| Option | For | Against |\n|---|---|---|\n| **Half a second** | Rides out a blip | A little slower |\n| A second | Kinder to the server | Feels slow |\n\n**It suggests** starting from half a second.\n\nSources: [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110)\n')
  await page.goto(`/#/debrief/${id}`)
  await expect(how.getByRole('table')).toContainText('Rides out a blip')
  await how.getByRole('button', { name: 'Start from what I’d do' }).click()
  const teach = how.getByRole('textbox', { name: 'What you’re teaching your agent' })
  await expect(teach).toContainText(/half a second/)
  // Its words aren't yours until you change them.
  await expect(how.getByText('Change it to your own words to teach it.')).toBeVisible()
  await expect(how.getByRole('button', { name: 'Teach it' })).toHaveCount(0)
  await teach.pressSequentially(' Always.')
  await expect(how.getByRole('button', { name: 'Teach it' })).toBeVisible()
})

test('a small change can be debriefed anyway, and the viewer shows each decision beside its lines', async ({ page }) => {
  const small = unique('A typo in the README')
  await handOver(small)
  await signIn(page)
  await page.goto('/#/')
  const row = page.locator('.hm-row').filter({ hasText: small })
  await row.getByRole('button', { name: 'Debrief it' }).click()
  await expect(page.getByRole('heading', { level: 1, name: small })).toBeVisible()
  await expect(page.getByText('Waiting for your agent')).toBeVisible()
  await expect(page.getByText('It’ll be on home when it’s ready.')).toBeVisible()

  const title = unique('Retries, file by file')
  const { id } = await debriefed(title)
  // Handed over, the tab you have goes to it by itself.
  await expect(page).toHaveURL(new RegExp(`#/debrief/${id}`))
  const code = page.getByRole('complementary', { name: 'The code' })
  const files = code.getByRole('navigation', { name: 'Files' })
  await files.getByRole('button', { name: /retry\.rs/ }).click()
  await expect(code.getByRole('button', { name: 'Whole file' })).toHaveAttribute('aria-pressed', 'true')
  await expect(code.locator('.ln').filter({ hasText: '200 * 2u64.pow(attempt)' })).toBeVisible()
  const note = code.locator('.nt').filter({ hasText: '1. Wait twice as long each time' })
  await expect(note).toBeVisible()
  await note.getByRole('button', { name: 'Accept' }).click()
  await expect(note.getByText('Accepted')).toBeVisible()
  // The old address leads here, at full width.
  await page.goto(`/#/change/${id}?file=src%2Fretry.rs`)
  await expect(page).toHaveURL(/wide=1/)
  await expect(code.getByRole('button', { name: 'Back to reading' })).toBeVisible()
  await expect(code.getByRole('navigation', { name: 'Files' }).getByRole('button', { name: /retry\.rs/ })).toHaveAttribute('aria-current', 'true')
})

test('a change’s files sit inside their folders, and [ and ] step down them', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1?wide=1&file=src%2Fargs.rs')
  const code = page.getByRole('complementary', { name: 'The code' })
  const files = code.getByRole('navigation', { name: 'Files' })
  await expect(files).toBeVisible()
  await expect(files).not.toContainText('src/')
  const name = () => page.locator('.vw-t .path').textContent()
  const before = await name()
  await page.keyboard.press(']')
  await expect.poll(name).not.toBe(before)
  await page.keyboard.press('[')
  await expect.poll(name).toBe(before)
  await files.getByRole('textbox', { name: 'Find a file' }).fill('clock')
  await expect(files.getByRole('button', { name: /clock\.rs/ })).toBeVisible()
  await expect(files.getByRole('button', { name: /fetch\.rs/ })).toHaveCount(0)
})

test('what you write shows no ring, and a correction can be taught as it stands or left', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1')
  const caught = page.locator('[data-item="c41"]')
  await caught.getByRole('button', { name: 'Teach your agent' }).click()
  const teach = caught.getByRole('textbox', { name: 'What you’re teaching your agent' })
  await expect(teach).toBeFocused()
  await expect(teach).toHaveCSS('outline-style', 'none')
  await expect(teach).toHaveCSS('border-top-style', 'none')
  await caught.getByRole('button', { name: 'Teach it' }).click()
  await expect(caught.getByText('I’ll do this from now on.')).toBeVisible()
  await expect(page.locator('#fin').getByText('That’s 1 thing a standard agent was never told.')).toBeVisible()
})

test('home offers the example until you’ve opened it', async ({ page, browserName }) => {
  const port = Number(process.env.E2E_EXAMPLE_PORT ?? 4679) + (browserName === 'webkit' ? 2 : 0)
  const fresh = await startKelve(port, world().graph, { log: `e2e/.example-${browserName}.log` })
  try {
    await signIn(page, fresh)
    await page.goto(`${fresh.base}/#/`)
    await page.getByRole('link', { name: 'Try the example' }).click()
    await expect(page.getByText('An example to try. Nothing here changes your skills.')).toBeVisible()
    await page.goto(`${fresh.base}/#/`)
    await page.reload()
    await expect(page.getByText(/^Hello\. I’m /)).toBeVisible()
    await expect(page.getByRole('link', { name: 'Try the example' })).toHaveCount(0)
  } finally {
    fresh.stop()
  }
})

test('the example debrief, to try, changes nothing', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/home?as=empty')
  await expect(page.getByText('Hello. I’m Sam’s agent.')).toBeVisible()
  await page.getByRole('link', { name: 'Try the example' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Retry failed downloads with a growing wait' })).toBeVisible()
  // In kelve, the same, saying it's an example.
  await page.goto('/#/debrief/example')
  await expect(page.getByText('An example to try. Nothing here changes your skills.')).toBeVisible()
  await page.getByRole('button', { name: /Accept the rest|Accept all/ }).first().click()
  await expect(page.getByText(/accepted/).first()).toBeVisible()
  await page.getByRole('button', { name: 'Send to your agent' }).click()
  await expect(page.getByText('Sent. I’ve got it from here.')).toBeVisible()
})
