// kelve's header and its addresses (board Shell): kelve's name, which leads
// home, and one quiet way on at the right: Settings at home, the way back
// with its key everywhere else. Each settings section has its own address,
// and an older kelve's addresses lead home.

import { expect, test } from '@playwright/test'
import { me, signInHome } from '../world'

test('the header: kelve’s name, Settings at home, and the way back with its key elsewhere', async ({ page }) => {
  await me().starts()
  await signInHome(page)
  const banner = page.getByRole('banner')
  await expect(banner.getByRole('link')).toHaveText(['kelve', 'Settings'])
  // It's a word, never a bordered button.
  const settings = banner.getByRole('link', { name: 'Settings', exact: true })
  expect(await settings.evaluate((el) => getComputedStyle(el).borderTopWidth)).toBe('0px')
  await settings.click()
  await expect(page).toHaveURL(/#\/settings\/account$/)
  await expect(banner.getByRole('link', { name: 'Home' })).toContainText('esc')
  const sections = page.getByRole('navigation', { name: 'Settings' })
  await expect(sections.getByRole('link')).toHaveText(['Account', 'kelve’s model', 'Agents', 'Appearance', 'About'])
  await sections.getByRole('link', { name: 'Agents' }).click()
  await expect(page).toHaveURL(/#\/settings\/agents$/)
  await expect(page.getByRole('region', { name: 'Agents' }).getByRole('heading', { level: 1 })).toHaveText('Agents')
  await expect(sections.getByRole('link', { name: 'Agents' })).toHaveAttribute('aria-current', 'page')
  // Escape goes home, and so does kelve's name.
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/$/)
  await page.goto('/#/settings/about')
  await page.getByRole('link', { name: 'kelve', exact: true }).click()
  await expect(page).toHaveURL(/#\/$/)
})

test('an older kelve’s addresses lead home', async ({ page }) => {
  await me().starts()
  await signInHome(page)
  for (const path of ['skills', 'skills/rust', 'agent', 'agent/look', 'q/3', 'o/5', 'change/2', 'handover/2', 'teach/rust', 'welcome', 'first-run', 'settings/agent', 'settings/privacy', 'settings/checks', 'settings/reading', 'start', 'log/7/questions', 'decide', 'persona/2', 'compare', 'sim/a/b/c']) {
    await page.goto(`/#/${path}`)
    await expect(page, path).toHaveURL(/#\/$/)
  }
})

test('nothing moves between settings’ sections', async ({ page }) => {
  for (const width of [1440, 390]) {
    await page.setViewportSize({ width, height: 900 })
    const at = async (selector: string) => {
      const box = await page.locator(selector).first().boundingBox()
      return box && [box.x, box.y, box.width]
    }
    const go = async (path: string) => {
      await page.goto(`/#/example/${path}`)
      await expect(page.locator('.sets-nav')).toBeVisible()
    }
    await go('settings/account')
    const logo = await at('.hd-logo')
    const nav = await at('.sets-nav')
    const heading = await at('.sets-body > h1')
    for (const section of ['model', 'agents', 'appearance', 'about']) {
      await go(`settings/${section}`)
      expect(await at('.hd-logo'), `the header on ${section} at ${width}`).toEqual(logo)
      expect(await at('.sets-nav'), `its sections on ${section} at ${width}`).toEqual(nav)
      expect(await at('.sets-body > h1'), `its heading on ${section} at ${width}`).toEqual(heading)
    }
  }
})
