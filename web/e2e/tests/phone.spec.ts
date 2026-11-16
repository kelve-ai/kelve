// kelve on a phone: everything fits, with nothing to scroll sideways.

import { expect, test } from '@playwright/test'
import { me, signInHome } from '../world'

const sideways = (page: import('@playwright/test').Page) => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)

for (const path of ['/#/', '/#/arrive', '/#/quarters', '/#/quarters/who', '/#/log', '/#/port', '/#/sim', '/#/settings/account', '/#/settings/model', '/#/settings/agents']) {
  test(`${path} fits a phone`, async ({ page }) => {
    await me().starts()
    await signInHome(page)
    await page.goto(path)
    await expect(page.locator('main .ship-places, main .say, main h1').filter({ visible: true }).first()).toBeVisible()
    expect(await sideways(page)).toBeLessThanOrEqual(0)
  })
}
