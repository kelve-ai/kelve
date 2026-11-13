// Every state of every screen (src/example/states.ts), as it looked when
// its screenshot was taken: light and dark, and at a phone's width those
// that say so.

import { expect, test } from '@playwright/test'
import { states } from '../../src/example/states'

/** The evening the example was recorded, after its last session: what "Today" and the room's hour are measured from. */
const now = new Date('2026-11-05T18:17:41.143Z')

for (const s of states()) {
  for (const theme of ['light', 'dark'] as const) {
    test(`${s.name}, ${theme}`, async ({ page }, info) => {
      test.skip(info.project.name === 'phone' && !s.phone, 'drawn at a desktop’s width only')
      await page.clock.setFixedTime(now)
      await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
      await page.goto(`/${s.path}${s.path.includes('?') ? '&' : '?'}theme=${theme}`)
      await expect(page.locator('main').first()).toBeVisible()
      // Waited for in the page: the font set itself can't come back.
      await page.evaluate(async () => { await document.fonts.ready })
      await page.waitForTimeout(400)
      await expect(page).toHaveScreenshot(`${s.name}-${theme}${info.project.name === 'phone' ? '-phone' : ''}.png`)
    })
  }
}
