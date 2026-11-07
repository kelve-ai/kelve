// Work your agent hands over: it opens as its debrief, or file by file while
// there's none, its code coloured as Highlighting says. kelve opens nothing
// else. And a tab out of sight lets its stream go, and catches up.

import { execFileSync } from 'node:child_process'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, type Page, test } from '@playwright/test'
import { handOver } from '../debriefs'
import { me, open, repo, signIn } from '../world'

test('work handed over opens as its debrief, or file by file while there’s none', async ({ page }) => {
  await open(page, { what: 'change', path: repo(), title: 'Retries that back off', said: 'Each retry now waits twice as long as the last.' }, { work: false })
  // Never a reader: the debrief, or the change as it was handed over.
  await expect(page).toHaveURL(/#\/(debrief|handover)\/\d+/)
  await expect(page.getByText('Retries that back off').first()).toBeVisible()
  if (/#\/handover\//.test(page.url())) {
    await expect(page.getByRole('link', { name: '← Back to home' })).toBeVisible()
    await expect(page.getByRole('navigation', { name: 'Files' })).toContainText('retry.rs')
  }
})

test('your agent can’t open a folder or a file, and is told what to do instead', async () => {
  const agent = me()
  await agent.hello()
  for (const what of [{ what: 'folder', path: repo() }, { what: 'file', path: join(repo(), 'src/retry.rs') }]) {
    await expect(agent.open(what)).rejects.toThrow(/doesn't open folders or files/)
  }
})

/** The colour each of these is drawn in. */
const coloursOf = (page: Page, of: Record<string, string>) =>
  page.evaluate((of) => Object.fromEntries(Object.entries(of).map(([k, sel]) => [k, getComputedStyle(document.querySelector(sel)!).color])), of)

test('code is coloured as Highlighting says, in any language', async ({ page }) => {
  const root = repo()
  writeFileSync(join(root, 'main.tf'), 'resource "aws_s3_bucket" "logs" {\n  bucket = "logs"\n}\n')
  writeFileSync(join(root, 'index.php'), '<?php\nfunction greet() { return "hello"; }\n')
  writeFileSync(join(root, 'init.lua'), 'local name = "world"\n')
  execFileSync('git', ['add', '.'], { cwd: root })
  const opened = await open(page, { what: 'change', path: root, title: 'Three languages', said: 'Greets in three languages.' }, { work: false })
  // File by file, whether a debrief is due or not.
  const { handover } = (await (await page.request.get(`/api/opened/${opened.id}`)).json()) as { handover: number }
  for (const [file, keyword, string] of [['main.tf', 'resource', '"aws_s3_bucket"'], ['index.php', 'function', '"hello"'], ['init.lua', 'local', '"world"']]) {
    await page.goto(`/#/handover/${handover}?file=${encodeURIComponent(file)}`)
    await page.reload()
    await expect(page.locator('.ln .tx.code span', { hasText: string })).toHaveCount(1)
    for (const mode of ['full', 'quiet', 'none']) {
      await page.evaluate((mode) => (document.documentElement.dataset.highlighting = mode), mode)
      const c = await coloursOf(page, { code: '.ln .tx.code' })
      const drawn = await page.evaluate(([keyword, string]) => {
        const spans = [...document.querySelectorAll<HTMLElement>('.ln .tx.code span')]
        const colour = (text: string) => getComputedStyle(spans.find((s) => s.textContent === text)!).color
        return { keyword: colour(keyword), string: colour(string) }
      }, [keyword, string])
      const why = `${file}, ${mode}`
      // Full colours keywords too; quiet, strings and the like alone; none, nothing.
      expect(drawn.keyword === c.code, why).toBe(mode !== 'full')
      expect(drawn.string === c.code, why).toBe(mode === 'none')
    }
  }
})

test('a tab out of sight lets its stream go, and catches up once it is back', async ({ page }) => {
  await me().hello()
  await signIn(page)
  await page.goto('/#/')
  await expect(page.getByRole('region', { name: 'What happened' })).toBeVisible()
  // As the browser says a tab is in sight, or not.
  const sight = (hidden: boolean) =>
    page.evaluate((h) => {
      Object.defineProperty(document, 'hidden', { configurable: true, get: () => h })
      Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => (h ? 'hidden' : 'visible') })
      document.dispatchEvent(new Event('visibilitychange'))
    }, hidden)
  await sight(true)
  // Work handed over while it's out of sight.
  const title = `Fixed a typo out of sight ${Date.now().toString(36)}`
  await handOver(title)
  // Out of sight, it hears nothing: it shows what it had.
  await page.waitForTimeout(1_000)
  await expect(page.getByText(title)).toHaveCount(0)
  // Back in sight, it listens again and fetches what it missed.
  await sight(false)
  await expect(page.getByText(title).first()).toBeVisible({ timeout: 30_000 })
})
