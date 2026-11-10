// Work handed over, as people see it (boards LoopHandOver, ChangeView and
// LoopFirstRun): the tab goes to its one question, an old address for its
// change leads there too, the viewer shows a change file by file, and someone
// new starts on their first question. The stand-in agent writes the debriefs
// kelve asks for (e2e/debriefs.ts).

import { expect, test } from '@playwright/test'
import { debriefed, handOver } from '../debriefs'
import { startKelve } from '../stack'
import { agent } from '../agent'
import { ledger, secret, signIn, world } from '../world'

/** A title no other test, or run, has. */
const unique = (title: string) => `${title} ${Date.now().toString(36)}`

test('a small change adds to no pile, and work with a question opens on it, from any address', async ({ page }) => {
  const small = unique('A typo in the README')
  await handOver(small)
  await signIn(page)
  await page.goto('/#/')
  await expect(page.locator('.hm-tl')).toBeVisible()
  await expect(page.locator('.hm-row').filter({ hasText: small })).toHaveCount(0)

  const title = unique('Retries, file by file')
  const { id } = await debriefed(title)
  // Handed over, the tab you have goes to its question by itself.
  await expect(page).toHaveURL(new RegExp(`#/q/${id}`))
  // An old address for its change leads there too.
  await page.goto(`/#/change/${id}?file=src%2Fretry.rs`)
  await expect(page).toHaveURL(new RegExp(`#/q/${id}$`))
  // And home's line for it opens it.
  await page.goto('/#/')
  const row = page.locator('.hm-row').filter({ hasText: title })
  await expect(row.getByRole('link', { name: 'Open' })).toHaveAttribute('href', `#/q/${id}`)
})

test('a change’s files sit inside their folders, and [ and ] step down them', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/handover/1?file=src%2Fargs.rs')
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

test('the list of files shares a row between folders that hold only a folder, keeps a long name’s end, and its width is yours', async ({ page }) => {
  await signIn(page)
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/?example#/example/handover/1')
  const code = page.getByRole('complementary', { name: 'The code' })
  const files = code.getByRole('navigation', { name: 'Files' })
  // .github holds only workflows: one row, saying its whole path on hover.
  const folder = files.getByRole('button', { name: /\.github\/workflows/ })
  await expect(folder).toHaveAttribute('title', '.github/workflows')
  await expect(files.getByRole('button', { name: /^\.github\s/ })).toHaveCount(0)
  await folder.click()
  await expect(files.getByRole('button', { name: /test\.yml/ })).toHaveAttribute('title', '.github/workflows/test.yml')
  // Wide enough by default to read every name whole.
  const width = async () => (await files.boundingBox())?.width ?? 0
  const start = await width()
  expect(start).toBeGreaterThanOrEqual(320)
  const long = files.getByRole('button', { name: /retry_gives_up\.rs/ }).locator('.ft-n')
  const whole = async () => long.locator('.ft-n-a').evaluate((el) => el.scrollWidth <= el.clientWidth)
  expect(await whole()).toBe(true)
  // Its edge moves with the arrow keys, as it drags: narrower, the long name loses its middle, never its end.
  const edge = code.getByRole('separator', { name: 'The width of the list of files' })
  await edge.focus()
  for (let i = 0; i < 6; i++) await page.keyboard.press('ArrowLeft')
  await expect.poll(width).toBeLessThan(start - 100)
  expect(await whole()).toBe(false)
  const end = long.locator('.ft-n-z span')
  await expect(end).toHaveText('es_up.rs')
  const [box, row] = [await end.boundingBox(), await long.boundingBox()]
  // Its end is inside its row, to within a pixel of rounding.
  expect(box!.x + box!.width).toBeLessThanOrEqual(row!.x + row!.width + 1.5)
  // And it's kept: the same after a reload.
  const narrow = await width()
  await page.reload()
  await expect(files).toBeVisible()
  await expect.poll(width).toBe(narrow)
  await edge.focus()
  await page.keyboard.press('ArrowRight')
  await expect.poll(width).toBeGreaterThan(narrow)
})

test('every line of a file is coloured, the lines it took out as well as those it kept', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/handover/1?file=README.md')
  const code = page.getByRole('complementary', { name: 'The code' })
  await expect(code.locator('.ln.ctx .hljs-section')).toHaveText('## Options')
  await expect(code.locator('.ln.del .tx.code')).toHaveText('fetch gives up on the first failure.')
  await expect(code.locator('.ln .tx:not(.code)')).toHaveCount(0)
})

test('the first run opens on the first question, on the latest work kelve can score', async ({ page, browserName }) => {
  const port = Number(process.env.E2E_EARLIER_PORT ?? 4687) + (browserName === 'webkit' ? 2 : 0)
  const fresh = await startKelve(port, world().graph, { log: `e2e/.earlier-${browserName}.log` })
  try {
    // The example project, its change the last commit, in Rust: work the
    // agent did before kelve. "Open kelve", from there: the first question
    // starts at once, with nothing to pick first.
    const root = ledger()
    const res = await fetch(`${fresh.base}/api/agent/first`, {
      method: 'POST',
      headers: { authorization: `Bearer ${secret(fresh)}`, 'content-type': 'application/json' },
      body: JSON.stringify({ path: root }),
    })
    const { text, opened } = (await res.json()) as { text: string; opened: number | null }
    expect(text).toContain('kelve has started their first question')
    expect(text).toContain('“Calls to the bank that are safe to retry”')
    expect(opened).toBeGreaterThan(0)
    await signIn(page, fresh)
    // Home goes to it, by the first run, as kelve opens.
    await page.goto(`${fresh.base}/?opened#/`)
    await expect(page).toHaveURL(/#\/q\/\d+/)
    // A focus moment: no header, only the way home.
    await expect(page.getByRole('navigation', { name: 'kelve' })).toHaveCount(0)
    await agent(fresh.base, secret(fresh)).work()
    // Its one question, under the work kelve chose for it.
    await expect(page.locator('.qp-qq')).toBeVisible({ timeout: 10_000 })
    await expect(page.getByText(/^Your latest commit, Calls to the bank that are safe to retry, /)).toBeVisible()
    await expect(page.getByText('It goes into Rust, your agent’s first skill.')).toBeVisible()
    // Left, home stays home, and opens it again from its top line.
    await page.getByRole('link', { name: 'Home', exact: true }).click()
    const next = page.getByRole('region', { name: 'What’s new' })
    await expect(next.getByRole('heading', { name: 'Your first question' })).toBeVisible()
    await expect(next).toContainText('It goes into Rust.')
  } finally {
    await fresh.stop()
  }
})

test('with none of the recent work in a language kelve can score, the first run says so plainly', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/first-run?as=none')
  await expect(page.getByRole('heading', { level: 1, name: 'Hand over some Rust, Python or TypeScript' })).toBeVisible()
  await expect(page.getByText('Next time your agent hands over work in one of those three, kelve asks its first question.')).toBeVisible()
  await expect(page.getByRole('navigation', { name: 'kelve' })).toHaveCount(0)
})

test('once the first question is answered, the jobs step ticks over as the session starts', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/q/1?as=first-answered')
  await expect(page.getByText('kelve checks it by redoing past work with your answer and without.')).toBeVisible()
  await expect(page.locator('.js-step .js-cmd')).toHaveText('/kelve-jobs')
  await expect(page.getByText('Waiting for it to start')).toBeVisible()
  await page.goto('/?example#/example/q/1?as=first-checking')
  await expect(page.getByText('Claude Code is doing kelve’s jobs')).toBeVisible()
  await expect(page.getByText('Opus 4.7')).toBeVisible()
})
