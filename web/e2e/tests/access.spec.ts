// Every screen scanned with axe for what keeps people out: missing names,
// poor contrast, broken roles.

import { AxeBuilder } from '@axe-core/playwright'
import { expect, type Page, test } from '@playwright/test'
import { me, signIn, signInHome } from '../world'

async function scan(page: Page) {
  const found = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']).analyze()
  const said = found.violations.map((v) => `${v.id}: ${v.help} (${v.nodes.map((n) => `${n.target.join(' ')}: ${n.any.map((a) => a.message).join(' ')}`).join('; ')})`)
  expect(said, said.join('\n')).toEqual([])
}

test('kelve’s screens, and every control they’re built from', async ({ page }) => {
  await me().starts()
  await signInHome(page)
  // Still, so nothing is read half way through coming in.
  await page.emulateMedia({ reducedMotion: 'reduce' })
  for (const path of ['', 'arrive', 'tour', 'quarters', 'quarters/who', 'quarters/look', 'log', 'port', 'settings/account', 'settings/model', 'settings/agents', 'settings/appearance', 'settings/about']) {
    await page.goto(`/#/${path}`)
    await expect(page.locator('main h1, main .ship-places, main .say, main .tl').filter({ visible: true }).first()).toBeVisible()
    await scan(page)
  }
  for (const theme of ['light', 'dark']) {
    await page.goto(`/?${theme}#/example/kit?theme=${theme}`)
    await expect(page.getByRole('heading', { level: 1, name: 'Controls' })).toBeVisible()
    await scan(page)
  }
  await page.goto('/?toast#/example/kit?as=toast')
  await expect(page.getByRole('heading', { level: 1, name: 'Controls' })).toBeVisible()
  await scan(page)
})

test('home and settings in the example, light and dark', async ({ page }) => {
  await signIn(page)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  for (const theme of ['light', 'dark']) {
    for (const path of ['home', 'home?as=opening', 'arrive', 'arrive?as=name', 'quarters', 'quarters?open=2', 'quarters/who?told=1', 'quarters/compare', 'log', 'log/vat', 'log/vat?write=5', 'log/totals', 'port', 'settings/account?as=signed-in', 'settings/model?as=no-key', 'settings/about?as=update']) {
      await page.goto(`/?${theme}#/example/${path}${path.includes('?') ? '&' : '?'}theme=${theme}`)
      await expect(page.locator('main h1, main .ship-places, main p').filter({ visible: true }).first()).toBeVisible()
      await scan(page)
    }
  }
})
