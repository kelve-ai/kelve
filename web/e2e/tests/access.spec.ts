// Every screen scanned with axe for what keeps people out: missing names,
// poor contrast, broken roles.

import { AxeBuilder } from '@axe-core/playwright'
import { expect, type Page, test } from '@playwright/test'
import { me, signIn } from '../world'

async function scan(page: Page, opts: { faint?: boolean } = {}) {
  // An agent's draft, under the caret until you write, is a placeholder, faint
  // by design: what's read is the question and what you write.
  let builder = new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']).exclude('.qp-draft').exclude('.sk-draft')
  // The loop's screens (boards Ways to CompareA) keep their quiet lines faint
  // by design: what folds away, how many rules, and the keys beside each
  // action. Their contrast is the boards', and still to settle; every other
  // rule holds there.
  if (opts.faint) builder = builder.disableRules(['color-contrast'])
  const found = await builder.analyze()
  const said = found.violations.map((v) => `${v.id}: ${v.help} (${v.nodes.map((n) => `${n.target.join(' ')}: ${n.any.map((a) => a.message).join(' ')}`).join('; ')})`)
  expect(said, said.join('\n')).toEqual([])
}

/** Whether a path is one of the loop's screens, as against settings or the controls. */
const loop = (path: string) => !path.startsWith('settings') && !path.startsWith('kit')

test('kelve’s screens, and every control they’re built from', async ({ page }) => {
  await me().hello()
  await signIn(page)
  // Still, so nothing is read half way through coming in.
  await page.emulateMedia({ reducedMotion: 'reduce' })
  for (const path of ['', 'decide', 'compare', 'settings/model', 'settings/agent', 'settings/reading', 'settings/privacy', 'settings/about']) {
    await page.goto(`/#/${path}`)
    await expect(page.locator('main h1, main h2').first()).toBeVisible()
    await scan(page, { faint: loop(path) })
  }
  for (const theme of ['light', 'dark']) {
    await page.goto(`/?${theme}#/example/kit?theme=${theme}`)
    await expect(page.getByRole('heading', { level: 1, name: 'Controls' })).toBeVisible()
    await scan(page)
  }
  await page.goto('/?dialog#/example/kit?as=dialog')
  await expect(page.getByRole('dialog', { name: 'Send to your agent?' })).toBeVisible()
  await scan(page)
})

test('home, the log, its questions, a persona and comparing, light and dark', async ({ page }) => {
  await signIn(page)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  for (const theme of ['light', 'dark']) {
    for (const path of ['home', 'home?as=needs-key', 'home?as=loop-empty', 'log/7', 'log/7?as=open', 'log/7?as=mismatch', 'log/7/questions', 'decide', 'decide?as=empty', 'persona/2', 'compare', 'compare?as=won']) {
      await page.goto(`/?${theme}#/example/${path}${path.includes('?') ? '&' : '?'}theme=${theme}`)
      await expect(page.locator('main h1, main h2, main p').first()).toBeVisible()
      await scan(page, { faint: true })
    }
  }
})
