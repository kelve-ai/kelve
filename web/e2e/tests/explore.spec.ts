// Exploring the code beside what your agent handed over: ⌘P finds a file or
// a name, in the change and in the rest of its repository as it was then; a
// name, ⌘-clicked or selected, leads to where it's defined, or the places
// it's used, as a list to step through; and b comes back.

import { execFileSync } from 'node:child_process'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, type Page, test } from '@playwright/test'
import { open, repo } from '../world'

const RETRY = `pub fn wait(attempt: u32) -> u64 {
    200 * 2u64.pow(attempt)
}

/// Holds back the most a call could cost, then waits.
pub async fn hold(tx: &mut Transaction<'_>) -> u64 {
    let held = reserve(tx, 1).await;
    wait(1)
}
`

/** The middle of a name in the code, on the line that says `on`. */
const nameAt = (page: Page, name: string, on: string) =>
  page.evaluate(([name, on]) => {
    const tx = [...document.querySelectorAll('.vw-s .ln .tx')].find((t) => t.textContent?.includes(on))
    if (!tx) throw new Error(`no line says ${on}`)
    tx.scrollIntoView({ block: 'center' })
    const walk = document.createTreeWalker(tx, NodeFilter.SHOW_TEXT)
    for (let n = walk.nextNode(); n; n = walk.nextNode()) {
      const i = (n as Text).data.search(new RegExp(`\\b${name}\\b`))
      if (i < 0) continue
      const r = document.createRange()
      r.setStart(n, i)
      r.setEnd(n, i + name.length)
      const b = r.getBoundingClientRect()
      return { x: b.left + b.width / 2, y: b.top + b.height / 2 }
    }
    throw new Error(`no ${name} on the line that says ${on}`)
  }, [name, on])

test('beside the code, ⌘P finds a file or a name, a name leads to where it’s defined and where it’s used, and b comes back', async ({ page }) => {
  const root = repo()
  writeFileSync(join(root, 'src/retry.rs'), RETRY)
  execFileSync('git', ['add', '.'], { cwd: root })
  const opened = await open(page, { what: 'change', path: root, title: 'Hold, then wait', said: 'Holds what a call could cost, then waits.' }, { work: false })
  const { handover } = (await (await page.request.get(`/api/opened/${opened.id}`)).json()) as { handover: number }
  await page.goto(`/#/handover/${handover}?file=${encodeURIComponent('src/retry.rs')}`)
  await page.reload()
  const call = page.locator('.vw-s .ln .tx', { hasText: 'reserve(tx, 1)' })
  await expect(call).toBeVisible()

  // ⌘P, a few letters and ↵: where the name is defined, in a file the work didn't change.
  await page.keyboard.press('ControlOrMeta+p')
  const finder = page.getByRole('dialog', { name: 'Find a file or a name' })
  await expect(finder).toBeVisible()
  await expect(finder.getByRole('option').first()).toContainText('retry.rs')
  await page.keyboard.type('reser')
  await expect(finder.getByRole('option').first()).toContainText('reserve')
  await expect(finder.getByRole('option').first()).toContainText('function in src/ledger.rs')
  await page.keyboard.press('Enter')
  await expect(finder).toHaveCount(0)
  await expect(page.locator('.ln.hot')).toContainText('pub async fn reserve')
  await expect(page.getByText('Not in this change')).toBeVisible()

  // b: back where it was.
  await page.keyboard.press('b')
  await expect(call).toBeVisible()

  // ⌘-click a name: where it's defined.
  const reserve = await nameAt(page, 'reserve', 'reserve(tx, 1)')
  await page.keyboard.down('ControlOrMeta')
  await page.mouse.click(reserve.x, reserve.y)
  await page.keyboard.up('ControlOrMeta')
  await expect(page.locator('.ln.hot')).toContainText('pub async fn reserve')
  await page.getByRole('button', { name: /Back to retry\.rs, line 7/ }).click()
  await expect(call).toBeVisible()

  // A name selected: where it's used, as a list, and each place in turn.
  const wait = await nameAt(page, 'wait', 'wait(1)')
  await page.mouse.dblclick(wait.x, wait.y)
  const acts = page.getByRole('group', { name: 'This name' })
  await expect(acts).toBeVisible()
  await expect(acts.getByRole('button', { name: /Where it’s defined/ })).toBeVisible()
  await page.keyboard.press('u')
  await expect(page.locator('.ul-h')).toHaveText('wait is in 2 places')
  await expect(page.locator('.ul-r')).toHaveCount(2)
  await expect(page.locator('.ul-r').first()).toContainText('defined here')
  // The line it came from is chosen to start.
  await expect(page.locator('.ul-r.on')).toContainText('wait(1)')
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('Enter')
  await expect(page.locator('.ln.hot')).toContainText('pub fn wait')
  await expect(page.getByText('1 of 2')).toBeVisible()
  await page.keyboard.press(']')
  await expect(page.locator('.ln.hot')).toContainText('wait(1)')
  await page.keyboard.press('b')
  await expect(page.locator('.ul-h')).toHaveText('wait is in 2 places')

  // A name that leads nowhere says so.
  await page.keyboard.press('b')
  const pow = await nameAt(page, 'pow', '2u64.pow')
  await page.keyboard.down('ControlOrMeta')
  await page.mouse.click(pow.x, pow.y)
  await page.keyboard.up('ControlOrMeta')
  await expect(page.getByRole('status').filter({ hasText: 'kelve can’t find where pow is defined' })).toBeVisible()
})
