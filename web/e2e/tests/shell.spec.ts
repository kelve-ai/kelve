// kelve's header and its screens (board Shell): kelve's name, which leads
// home, Settings and its sections, and light or dark, one click away, each a
// quiet word. There are no other places: an older kelve's addresses lead home.

import { expect, test } from '@playwright/test'
import { me, signIn } from '../world'

test('the header has kelve’s name, Settings and light or dark, and nothing else', async ({ page }) => {
  await me().hello()
  await signIn(page)
  await page.goto('/#/')
  await expect(page.getByRole('navigation', { name: 'kelve' })).toHaveCount(0)
  for (const gone of ['Skills', 'Your agent', 'Account', 'Skill checks', 'Docs']) {
    await expect(page.getByRole('banner').getByRole('link', { name: gone })).toHaveCount(0)
  }
  // S opens it too, and it's a word, never a bordered button.
  const settings = page.getByRole('link', { name: 'Settings', exact: true })
  expect(await settings.evaluate((el) => getComputedStyle(el).borderTopWidth)).toBe('0px')
  await page.keyboard.press('s')
  await expect(page).toHaveURL(/#\/settings\/model$/)
  await page.goto('/#/')
  await settings.click()
  await expect(page).toHaveURL(/#\/settings\/model$/)
  const sections = page.getByRole('navigation', { name: 'Settings' })
  await expect(sections.getByRole('link')).toHaveText(['kelve’s model', 'Agents', 'Reading', 'Privacy', 'About'])
  await sections.getByRole('link', { name: 'Agents' }).click()
  await expect(page.getByRole('region', { name: 'Agents' }).getByRole('heading', { level: 2 })).toHaveText('Agents')
  await expect(sections.getByRole('link', { name: 'Agents' })).toHaveAttribute('aria-current', 'page')
  // Home, by kelve's name.
  await page.getByRole('link', { name: 'kelve', exact: true }).click()
  await expect(page).toHaveURL(/#\/$/)
})

test('an older kelve’s addresses lead home', async ({ page }) => {
  await me().hello()
  await signIn(page)
  for (const path of ['skills', 'skills/rust', 'agent', 'agent/look', 'q/3', 'o/5', 'change/2', 'handover/2', 'teach/rust', 'welcome', 'first-run', 'settings/account', 'settings/checks', 'start']) {
    await page.goto(`/#/${path}`)
    await expect(page, path).toHaveURL(/#\/$/)
  }
})

test('light or dark, one click away, kept as chosen', async ({ page }) => {
  await me().hello()
  await signIn(page)
  await page.goto('/#/settings/reading')
  await page.getByRole('button', { name: 'Switch to the dark theme' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.getByRole('button', { name: 'Switch to the light theme' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
})

test('the docs are in Settings, About, not the header', async ({ page }) => {
  await page.goto('/#/example/settings/about')
  await expect(page.getByRole('banner').getByRole('link', { name: 'Docs' })).toHaveCount(0)
  await expect(page.getByRole('link', { name: 'kelve.ai/docs' })).toHaveAttribute('href', 'https://kelve.ai/docs/')
})

test('nothing moves between home and settings’ sections', async ({ page }) => {
  for (const width of [1440, 390]) {
    await page.setViewportSize({ width, height: 900 })
    const at = async (selector: string) => {
      const box = await page.locator(selector).first().boundingBox()
      return box && [box.x, box.y, box.width]
    }
    const header = async () => ({ logo: await at('.hd-logo'), settings: await at('.hd-set'), theme: await at('.hd .theme-switch') })
    const go = async (path: string, wait: string) => {
      await page.goto(`/#/example/${path}`)
      await expect(page.locator(wait).first()).toBeVisible()
    }
    await go('home', '.s-ps')
    const top = await header()
    await go('settings/model', '.sets-nav')
    expect(await header(), `the header on settings at ${width}`).toEqual(top)
    const nav = await at('.sets-nav')
    const heading = await at('.sets-body > h2')
    for (const section of ['agent', 'reading', 'privacy', 'about']) {
      await go(`settings/${section}`, '.sets-nav')
      expect(await at('.sets-nav'), `its sections on ${section} at ${width}`).toEqual(nav)
      expect(await at('.sets-body > h2'), `its heading on ${section} at ${width}`).toEqual(heading)
      expect(await header(), `the header on ${section} at ${width}`).toEqual(top)
    }
  }
})

test('a focus moment has no header, and Esc goes home', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/log/7')
  await expect(page.locator('main h1').first()).toBeVisible()
  await expect(page.getByRole('banner')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/example\/home$/)
  // Home is a place to look around: the header is at its top, and scrolls away.
  await expect(page.getByRole('banner')).toBeVisible()
  expect(await page.locator('.hd').evaluate((el) => getComputedStyle(el).position)).not.toMatch(/sticky|fixed/)
})
