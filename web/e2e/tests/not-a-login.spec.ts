// No field in kelve sets off a password manager: every input, text area and
// editable text on every screen of the states gallery carries the attributes
// the common managers honour (ui/kit.tsx, NOT_A_LOGIN).

import { expect, test } from '@playwright/test'
import { states } from '../../src/example/states'
import { signIn } from '../world'

const NEEDED = { autocomplete: 'off', 'data-1p-ignore': '', 'data-lpignore': 'true', 'data-bwignore': '', 'data-form-type': 'other' }

test('no input on any screen is taken for a login', async ({ page }, info) => {
  test.skip(info.project.name !== 'desktop', 'the same screens in every browser')
  test.setTimeout(10 * 60_000)
  await signIn(page)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  const wrong: string[] = []
  for (const s of states()) {
    // A fresh page for each, so what it asks for is asked afresh.
    await page.goto(`/?${s.name}${s.path}`)
    await expect(page.locator('main').first()).toBeVisible()
    for (const words of s.clicks ?? []) await page.getByText(words, { exact: true }).first().click()
    // The editor comes a moment after the page: wait for it where there's one.
    await expect(page.locator('.wr-coming')).toHaveCount(0)
    const fields = await page.locator('input:not([type=hidden]):not([type=checkbox]):not([type=radio]), textarea, [contenteditable="true"]').evaluateAll((els, needed) =>
      els.map((el) => ({
        what: `${el.tagName.toLowerCase()} ${el.getAttribute('aria-label') ?? el.getAttribute('placeholder') ?? el.id}`,
        missing: Object.entries(needed).filter(([k, v]) => el.getAttribute(k) !== v).map(([k]) => k),
      })),
    NEEDED)
    for (const f of fields) if (f.missing.length > 0) wrong.push(`${s.name}: ${f.what} lacks ${f.missing.join(', ')}`)
  }
  expect(wrong, wrong.join('\n')).toEqual([])
})
