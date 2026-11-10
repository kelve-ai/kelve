// kelve's header and its screens (board Shell): Home, Skills and Your agent,
// Settings and its sections, and light or dark, one click away. Each screen
// still being built says what it will show; the old start page and settings
// lead to where they went.

import { expect, test } from '@playwright/test'
import { me, signIn } from '../world'

test('the header leads to each place, and says which one you’re in', async ({ page }) => {
  await me().hello()
  await signIn(page)
  await page.goto('/#/')
  const nav = page.getByRole('navigation', { name: 'kelve' })
  await expect(nav.getByRole('link', { name: 'Home' })).toHaveAttribute('aria-current', 'page')
  await expect(page.getByRole('region', { name: 'What happened' })).toBeVisible()
  await expect(page.getByRole('img', { name: 'Your agent' })).toBeVisible()

  await nav.getByRole('link', { name: 'Skills' }).click()
  await expect(page).toHaveURL(/#\/skills$/)
  // Whether there are skills yet depends on what ran before: only the page.
  await expect(page.getByRole('main').getByRole('heading', { level: 1 })).toBeVisible()
  await expect(nav.getByRole('link', { name: 'Skills' })).toHaveAttribute('aria-current', 'page')

  await nav.getByRole('link', { name: 'Your agent' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Your agent' })).toBeVisible()

  await page.getByRole('link', { name: 'Settings' }).click()
  await expect(page).toHaveURL(/#\/settings\/agent$/)
  const sections = page.getByRole('navigation', { name: 'Settings' })
  await sections.getByRole('link', { name: 'Skill checks' }).click()
  await expect(page.getByRole('region', { name: 'Skill checks' }).getByRole('heading', { level: 2 })).toHaveText('Skill checks')
  await expect(sections.getByRole('link', { name: 'Skill checks' })).toHaveAttribute('aria-current', 'page')

  // Home, by kelve's name; and the old start page leads home.
  await page.getByRole('link', { name: 'kelve', exact: true }).click()
  await expect(page.getByRole('region', { name: 'What happened' })).toBeVisible()
  await page.goto('/#/start')
  await expect(page).toHaveURL(/#\/$/)
})

test('light or dark, one click away, kept as chosen', async ({ page }) => {
  await me().hello()
  await signIn(page)
  await page.goto('/#/skills')
  await page.getByRole('button', { name: 'Switch to the dark theme' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.getByRole('button', { name: 'Switch to the light theme' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
})

test('every screen still being built says what it will show', async ({ page }) => {
  await me().hello()
  await signIn(page)
  const screens: Array<[string, string]> = [
  ]
  for (const [path, name] of screens) {
    await page.goto(`/#/${path}`)
    await expect(page.getByRole('heading', { level: 1, name, exact: true })).toBeVisible()
    await expect(page.getByText('This page is still being built.')).toBeVisible()
  }
  // Meeting your agent is a focus moment: no header, only the way home.
  await page.goto('/#/welcome')
  await expect(page.getByRole('heading', { level: 1, name: 'Meet your agent' })).toBeVisible()
  await expect(page.getByRole('navigation', { name: 'kelve' })).toHaveCount(0)
  await page.getByRole('link', { name: 'Home', exact: true }).click()
  await expect(page.getByRole('region', { name: 'What happened' })).toBeVisible()
  // Anywhere else, there's no page.
  await page.goto('/#/nowhere')
  await expect(page.getByRole('heading', { name: 'There’s no page here.' })).toBeVisible()
  // The old settings lead to the new.
  await page.goto('/#/you/reading')
  await expect(page).toHaveURL(/#\/settings\/reading$/)
  await expect(page.getByRole('region', { name: 'Reading' })).toBeVisible()
})

test('the header leads to the docs, in a new tab', async ({ page }) => {
  await page.goto('/#/example/home')
  const docs = page.getByRole('banner').getByRole('link', { name: 'Docs' })
  await expect(docs).toHaveAttribute('href', 'https://kelve.ai/docs/')
  await expect(docs).toHaveAttribute('target', '_blank')
})

test('nothing moves between the places and between settings’ sections', async ({ page }) => {
  for (const width of [1440, 390]) {
    await page.setViewportSize({ width, height: 900 })
    const at = async (selector: string) => {
      const box = await page.locator(selector).first().boundingBox()
      return box && [box.x, box.y, box.width]
    }
    const header = async () => ({ logo: await at('.hd-logo'), home: await at('.hd-nav a:nth-child(1)'), skills: await at('.hd-nav a:nth-child(2)'), agent: await at('.hd-nav a:nth-child(3)'), docs: await at('.hd-docs'), settings: await at('.hd-set'), theme: await at('.hd .theme-switch') })
    const go = async (path: string, wait: string) => {
      await page.goto(`/#/example/${path}`)
      await expect(page.locator(wait).first()).toBeVisible()
    }
    // Home is one column in the middle of the page, so only the header has to stay put.
    await go('home', '.hm-who')
    const top = await header()
    for (const [path, wait] of [['skills', '.sk-item'], ['agent', '.ya-top']] as const) {
      await go(path, wait)
      expect(await header(), `the header on ${path} at ${width}`).toEqual(top)
    }
    await go('settings/agent', '.sets-nav')
    expect(await header(), `the header on settings at ${width}`).toEqual(top)
    const nav = await at('.sets-nav')
    const heading = await at('.sets-body > h2')
    for (const section of ['account', 'checks', 'reading', 'privacy', 'about']) {
      await go(`settings/${section}`, '.sets-nav')
      expect(await at('.sets-nav'), `its sections on ${section} at ${width}`).toEqual(nav)
      expect(await at('.sets-body > h2'), `its heading on ${section} at ${width}`).toEqual(heading)
      expect(await header(), `the header on ${section} at ${width}`).toEqual(top)
    }
  }
})

test('on home, ↵ opens what the top line says, even after a click, and nothing is done there', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/home?as=flat')
  const next = page.getByRole('region', { name: 'What’s new' })
  await expect(next.getByRole('heading', { name: 'Your agent already does this' })).toBeVisible()
  await expect(next.getByRole('link', { name: /Open the part and its question/ })).toBeVisible()
  await expect(next.getByRole('button')).toHaveCount(0)
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/example\/skills\/rust\?part=2/)
  // Clicking the Home tab leaves it focused: ↵ is still the top line's.
  await page.locator('.hd-nav a').first().click()
  await expect(next.getByRole('heading', { name: 'Teach Rust' })).toBeVisible()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/example\/teach\/rust/)
  // Reached by keyboard, a link does what it says.
  await page.goto('/?example#/example/home?as=flat')
  await expect(next).toBeVisible()
  await page.keyboard.press('Tab')
  await page.locator('.hd-nav a').nth(1).focus()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/example\/skills$/)
})

test('on home with nothing new, ↵ does nothing', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/home?as=many')
  await expect(page.getByRole('region', { name: 'What’s new' })).toHaveCount(0)
  await page.locator('.hm-tl').click()
  const was = new URL(page.url()).hash
  await page.keyboard.press('Enter')
  await page.waitForTimeout(300)
  expect(new URL(page.url()).hash).toBe(was)
})

test('on home, a track opens its skill’s questions, or the skill when none waits, by a click or its key', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/home?as=many')
  const skills = page.getByRole('region', { name: 'Your skills' })
  // Each says its key, quietly, beside it.
  await expect(skills.locator('.hm-trk kbd')).toHaveText(['1', '2', '3'])
  // Rust has questions waiting: its track opens them, by a click.
  await skills.getByRole('link', { name: /^Rust/ }).click()
  await expect(page).toHaveURL(/#\/example\/teach\/rust$/)
  await expect(page.locator('.qp-qq')).toBeVisible()
  // And by its key; Esc comes back, and the question's kept.
  await page.goto('/?example#/example/home?as=many')
  await expect(skills).toBeVisible()
  await page.keyboard.press('1')
  await expect(page).toHaveURL(/#\/example\/teach\/rust$/)
  await expect(page.locator('.qp-qq')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/example\/home$/)
  // Python has nothing to ask: its track opens the skill.
  await page.goto('/?example#/example/home?as=many')
  await expect(skills.getByRole('link', { name: /^Python/ })).toHaveAttribute('href', '#/example/skills/python')
  await page.keyboard.press('2')
  await expect(page).toHaveURL(/#\/example\/skills\/python$/)
})

test('on home, up to three tracks have room, and the other skills are one quiet line that opens Your agent', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/home?as=many')
  const skills = page.getByRole('region', { name: 'Your skills' })
  await expect(skills.locator('.hm-tn b')).toHaveText(['Rust', 'Python', 'TypeScript'])
  await expect(skills.getByRole('img', { name: '2 of 3 parts hold' })).toBeVisible()
  await expect(skills.locator('.hm-bar i.h')).toHaveCount(3)
  await expect(skills.getByText('2 parts hold on Sonnet 5.5. 1 more for a verified score.')).toBeVisible()
  await skills.getByRole('link', { name: 'Also SQL, Writing and Shell' }).click()
  await expect(page).toHaveURL(/#\/example\/agent$/)
})

test('the jobs session is one line under the agent’s name, and never wraps', async ({ page }) => {
  await signIn(page)
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('/?example#/example/home?as=no-session')
  const who = page.getByRole('region', { name: 'Your agent' })
  await expect(who.getByText('Nothing is doing kelve’s jobs, so your “Walk folders with walkdir” part waits to be checked.')).toBeVisible()
  await expect(who.locator('.js-cmd')).toHaveText('/kelve-jobs')
  await expect(who.getByRole('button', { name: 'Copy /kelve-jobs' })).toBeVisible()
  for (const line of await who.locator('.js-line').all()) {
    const box = (await line.boundingBox())!
    expect(box.height, 'one line').toBeLessThan(30)
  }
  await page.goto('/?example#/example/home')
  // kelve is checking, not an agent: with how far its runs have got.
  await expect(who.getByText('kelve is checking “Walk folders with walkdir” on past work, 1 of 2 runs done')).toBeVisible()
  await page.goto('/?example#/example/home?as=held')
  await expect(who.getByText('Ready for the next job')).toBeVisible()
})

test('a focus moment has no header: Esc lets a field go first, then goes home', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/welcome')
  await expect(page.getByRole('heading', { level: 1, name: 'Meet your agent' })).toBeVisible()
  await expect(page.getByRole('banner')).toHaveCount(0)
  const name = page.getByLabel('Its name')
  await expect(name).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(name).not.toBeFocused()
  await expect(page).toHaveURL(/#\/example\/welcome$/)
  await page.keyboard.press('Escape')
  await expect(page).toHaveURL(/#\/example\/home$/)
  // Home is a place to look around: the header is at its top, and scrolls away.
  await expect(page.getByRole('banner')).toBeVisible()
  expect(await page.locator('.hd').evaluate((el) => getComputedStyle(el).position)).not.toMatch(/sticky|fixed/)
})
