// The art: every scene in its gallery (src/art/gallery), drawn on a stopped
// clock at a moment of its own, light and dark, compared with the
// screenshot taken of it. Nothing in the pictures is random, so a scene at a
// moment is the same every time. Also drawn as reduced motion draws them.

import { expect, test } from '@playwright/test'

/** Each scene, and the moment it is drawn at, in milliseconds on its clock. */
const SCENES: Array<[string, number]> = [
  ['card', 2000],
  ['card-day', 2000],
  ['card-kept', 3000],
  ['card-tour', 2000],
  // half-way down the lift
  ['card-walk', 1700],
  ['characters', 2000],
  ['quarters', 2000],
  // the shutter going up
  ['outside-room', 1000],
  ['log', 2000],
  ['sandbox', 2500],
  // half put together
  ['sandbox-forming', 700],
  ['skins', 2000],
  // reading what kelve sent
  ['session', 9000],
  ['session-late', 2400],
  // along the street, the queue at the host's stand
  ['street', 3000],
  // each verb at its key moment
  ['verbs', 0],
  // home, with the four rooms named under the card
  ['move', 1000],
]

for (const [scene, t] of SCENES) {
  for (const theme of ['light', 'dark'] as const) {
    test(`art: ${scene}, ${theme}`, async ({ page }, info) => {
      test.skip(info.project.name === 'phone', 'drawn at a desktop’s width only')
      await page.emulateMedia({ colorScheme: theme, reducedMotion: 'no-preference' })
      await page.goto(`/#/example/art/${scene}?t=${t}&theme=${theme}`)
      await page.waitForFunction(() => window.__art?.ready === true)
      await page.evaluate(async () => { await document.fonts.ready })
      // a frame for anything the clock was asked to draw again
      await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))))
      await expect(page.locator('.ag-scene').first()).toHaveScreenshot(`art-${scene}-${theme}.png`)
    })
  }
}

for (const scene of ['card', 'session']) {
  test(`art: ${scene}, reduced motion`, async ({ page }, info) => {
    test.skip(info.project.name === 'phone', 'drawn at a desktop’s width only')
    await page.emulateMedia({ colorScheme: 'light', reducedMotion: 'reduce' })
    await page.goto(`/#/example/art/${scene}?theme=light`)
    await page.waitForFunction(() => window.__art?.ready === true)
    await page.evaluate(async () => { await document.fonts.ready })
    // held still: nothing moves by itself, however long it's left
    const now = await page.evaluate(() => window.__art!.clock.now)
    await page.waitForTimeout(500)
    expect(await page.evaluate(() => window.__art!.clock.now)).toBe(now)
    await expect(page.locator('.ag-scene').first()).toHaveScreenshot(`art-${scene}-still.png`)
  })
}
