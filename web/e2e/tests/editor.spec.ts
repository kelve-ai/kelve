// Does typing feel right? The editor in "A late fee", at the keyboard, in
// Chromium and WebKit: what's offered and only after a pause, tab and
// indentation, return, backspace, the caret, undo and redo, paste, the
// comment key, a block offered when a run stops (kept, written over, taken
// out), and the coloured layer wrapping as the textarea does. The
// prototype's own typing checks, kept.

import { expect, type Page, test } from '@playwright/test'
import { signIn } from '../world'

const FEE = '# A late fee\n# Sam: "Add a late fee to overdue invoices."\n\n'

const call = (page: Page, method: string, path: string, body?: unknown) =>
  page.evaluate(
    ([method, path, body]) => fetch(path, { method, headers: { 'content-type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) }).then((r) => r.status),
    [method, path, body] as const,
  )

/** "A late fee", opened new, with a count of every offer that's ever shown. */
async function fresh(page: Page, o: { width?: number } = {}) {
  if (o.width) await page.setViewportSize({ width: o.width, height: 800 })
  await page.addInitScript(() => {
    const w = window as unknown as { seen: number; watch: boolean }
    w.seen = 0
    new MutationObserver(() => {
      if (w.watch && document.querySelector('.ed-hl .gs:not(.tip)')) w.seen++
    }).observe(document, { childList: true, subtree: true })
  })
  await signIn(page)
  await call(page, 'PUT', '/api/tasks/a-late-fee/flow', { flow: FEE })
  await page.goto('/#/sim/a-late-fee')
  await expect(page.locator('.ed-ta')).toBeFocused()
}

/** The file, the selection, what it says after the header, and what's offered. */
const st = (page: Page) =>
  page.evaluate(() => {
    const t = document.querySelector<HTMLTextAreaElement>('.ed-ta')!
    const g = document.querySelector('.ed-hl .gs:not(.tip)')?.cloneNode(true) as HTMLElement | undefined
    g?.querySelectorAll('kbd').forEach((k) => k.remove())
    return { v: t.value, a: t.selectionStart, b: t.selectionEnd, body: t.value.split('\n').slice(3).join('\n'), gs: g?.textContent ?? '', kc: !!document.querySelector('.ed-hl .gs kbd'), gh: document.querySelectorAll('.el.gh').length }
  })
const K = (page: Page, k: string) => page.keyboard.press(k)
const T = (page: Page, t: string) => page.keyboard.type(t)
const out = (page: Page) => page.locator('.out').innerText()
/** A key pressed again and again, until something holds, or 300 times. */
async function until(page: Page, key: string, holds: () => Promise<boolean>) {
  for (let i = 0; i < 300 && !(await holds()); i++) for (let j = 0; j < 10; j++) await K(page, key)
}

test('offers wait for a pause; tab, return, backspace, the caret, undo, paste and the comment key', async ({ page }) => {
  await fresh(page)
  let s = await st(page)
  expect(s.a === s.v.length && s.body === '', 'the caret starts on the empty line at the foot').toBe(true)
  // A file with nothing written in it shows what a first line looks like at once, with its key.
  await expect.poll(async () => (await st(page)).gs).toMatch(/^think: no rate/)
  expect((await st(page)).kc).toBe(true)
  await T(page, 'r')
  expect((await st(page)).gs, 'it goes the moment a letter is typed').toBe('')
  await page.waitForTimeout(450)
  expect((await st(page)).gs, 'nor at 450 ms').toBe('')
  await expect.poll(async () => (await st(page)).gs, { timeout: 2000 }).toBe('ead ')
  await K(page, 'Tab')
  s = await st(page)
  expect(s.body).toBe('read ')
  await T(page, 'te')
  await K(page, 'Tab')
  expect((await st(page)).body, 'tab straight after typing is only an indent').toBe('read te ')
  await K(page, 'Backspace')
  await expect.poll(async () => (await st(page)).gs).toBe('rms.md')
  await K(page, 'Tab')
  expect((await st(page)).body).toBe('read terms.md')
  await K(page, 'Enter')
  expect((await st(page)).gs, 'an empty line offers nothing at once').toBe('')
  await page.waitForTimeout(1500)
  expect((await st(page)).gs, 'nor after a second and a half').toBe('')
  await expect.poll(async () => (await st(page)).gs, { timeout: 2500 }).toMatch(/^(think|search)/)
  // Typing a whole line at a person's pace: nothing is ever offered.
  await page.evaluate(() => ((window as unknown as { watch: boolean }).watch = true))
  await page.keyboard.type('ask Sam: how much, and from when?', { delay: 95 })
  await page.evaluate(() => ((window as unknown as { watch: boolean }).watch = false))
  expect(await page.evaluate(() => (window as unknown as { seen: number }).seen)).toBe(0)
  await K(page, 'Enter')
  await T(page, 'when a')
  await expect.poll(async () => (await st(page)).gs).toBe(" test I didn't write fails:")
  await K(page, 'Tab')
  await K(page, 'Enter')
  expect((await st(page)).body, 'return after a block’s first line indents').toMatch(/fails:\n {4}$/)
  await expect.poll(async () => (await st(page)).gs, { timeout: 3000 }).toMatch(/^edit tests\/statement\.rs/)
  await K(page, 'ArrowUp')
  expect((await st(page)).gs, 'it goes when the caret moves').toBe('')
  await K(page, 'ArrowDown')
  await T(page, 'read it and work out why')
  await K(page, 'Enter')
  expect((await st(page)).body, 'return keeps the indentation').toMatch(/why\n {4}$/)
  await K(page, 'Enter')
  expect((await st(page)).body, 'return on an empty indented line steps out of the block').toMatch(/why\n$/)
  await T(page, '    x')
  await K(page, 'Backspace')
  await K(page, 'Backspace')
  expect((await st(page)).body, 'backspace in the indentation takes four spaces').toMatch(/why\n$/)
  // Typing mid-line: the caret moves only by what was typed.
  const before = await page.evaluate(() => {
    const t = document.querySelector<HTMLTextAreaElement>('.ed-ta')!
    const i = t.value.indexOf('terms.md')
    t.setSelectionRange(i, i)
    return i
  })
  await T(page, 'the ')
  s = await st(page)
  expect(s.a).toBe(before + 4)
  expect(s.v).toContain('read the terms.md')
  for (let i = 0; i < 4; i++) await K(page, 'Backspace')
  s = await st(page)
  expect(s.a).toBe(before)
  expect(s.v).toContain('read terms.md')
  // Undo all the way back to the file as it opened; redo all the way.
  const full = s.v
  await until(page, 'ControlOrMeta+z', async () => (await st(page)).body === '')
  expect((await st(page)).body).toBe('')
  await until(page, 'ControlOrMeta+Shift+z', async () => (await st(page)).v === full)
  expect((await st(page)).v).toBe(full)
  // Paste: two lines at once, the caret after them, and one undo takes them out.
  await page.evaluate(() => {
    const t = document.querySelector<HTMLTextAreaElement>('.ed-ta')!
    t.setSelectionRange(t.value.length, t.value.length)
    document.execCommand('insertText', false, 'run the tests\nsay: Done.')
  })
  s = await st(page)
  expect(s.v.endsWith('run the tests\nsay: Done.') && s.a === s.v.length).toBe(true)
  await K(page, 'ControlOrMeta+z')
  expect((await st(page)).v).not.toContain('say: Done.')
  // Several lines indented and taken back; commented and back.
  await page.evaluate(() => {
    const t = document.querySelector<HTMLTextAreaElement>('.ed-ta')!
    t.setSelectionRange(t.value.indexOf('read terms.md'), t.value.indexOf('fails:') + 6)
  })
  await K(page, 'Tab')
  expect((await st(page)).v).toContain('\n    read terms.md\n    ask Sam: how much, and from when?\n    when a test')
  await K(page, 'Shift+Tab')
  expect((await st(page)).v).toContain('\nread terms.md\nask Sam: how much, and from when?\nwhen a test')
  await K(page, 'ControlOrMeta+/')
  expect((await st(page)).v).toContain('\n# read terms.md\n# ask Sam: how much, and from when?\n# when a test')
  await K(page, 'ControlOrMeta+/')
  expect((await st(page)).v).toContain('\nread terms.md\nask Sam: how much, and from when?\nwhen a test')
})

test('a block offered when a run stops: taken out, left to the standard way, written over, undone', async ({ page }) => {
  await fresh(page)
  await T(page, 'read invoice.rs')
  await K(page, 'ControlOrMeta+Enter')
  await expect.poll(async () => (await st(page)).gh).toBe(2)
  let s = await st(page)
  expect(s.v).toContain('when I find a bug beside the job:\n    think: not what was asked. Leave it.')
  expect(s.v.slice(s.a, s.b), 'its steps are selected').toBe('think: not what was asked. Leave it.')
  await K(page, 'Escape')
  s = await st(page)
  expect(s.body).toBe('read invoice.rs')
  expect(s.gh).toBe(0)
  await K(page, 'ControlOrMeta+Enter')
  await expect.poll(() => out(page)).toContain('Left to the standard way.')
  expect((await st(page)).gh).toBe(0)
  // Offered in the middle of the file, a blank line each side; typing writes over its steps.
  await page.reload()
  await expect(page.locator('.ed-ta')).toBeFocused()
  await page.evaluate(() => {
    const t = document.querySelector<HTMLTextAreaElement>('.ed-ta')!
    t.setSelectionRange(t.value.length, t.value.length)
  })
  await K(page, 'Enter')
  await T(page, 'say: Done.')
  await K(page, 'ControlOrMeta+Enter')
  await expect.poll(async () => (await st(page)).gh).toBe(2)
  expect((await st(page)).body).toMatch(/read invoice\.rs\n\nwhen I find a bug beside the job:\n {4}think: not what was asked\. Leave it\.\n\nsay: Done\.$/)
  await T(page, 'ask Sam: fix the rounding too?')
  s = await st(page)
  expect(s.body).toMatch(/when I find a bug beside the job:\n {4}ask Sam: fix the rounding too\?\n\nsay: Done\.$/)
  expect(s.gh).toBe(0)
  await until(page, 'ControlOrMeta+z', async () => (await st(page)).body === 'read invoice.rs')
  expect((await st(page)).body, 'undo, far enough, takes the block out and leaves the file as it opened').toBe('read invoice.rs')
})

test('a click elsewhere takes the block out, with the caret where the click was; tab keeps one', async ({ page }) => {
  await fresh(page)
  await T(page, 'read invoice.rs')
  await K(page, 'Enter')
  await T(page, 'say: Done.')
  await K(page, 'ControlOrMeta+Enter')
  await expect.poll(async () => (await st(page)).gh).toBe(2)
  const row = page.locator('.el', { hasText: 'say: Done.' }).locator('.tx')
  const box = (await row.boundingBox())!
  await page.mouse.click(box.x + 60, box.y + box.height / 2)
  let s = await st(page)
  expect(s.gh).toBe(0)
  expect(s.v).not.toContain('when I find')
  expect(s.v.slice(0, s.a).split('\n').pop()! + s.v.slice(s.a).split('\n')[0]).toBe('say: Done.')
  // Tab keeps one as it is, the caret at its end; the next run says the flow handled it.
  await page.reload()
  await expect(page.locator('.ed-ta')).toBeFocused()
  await page.evaluate(() => {
    const t = document.querySelector<HTMLTextAreaElement>('.ed-ta')!
    t.value = t.value.replace(/\nsay: Done\.$/, '')
    t.dispatchEvent(new Event('input'))
    t.setSelectionRange(t.value.length, t.value.length)
  })
  await K(page, 'ControlOrMeta+Enter')
  await expect.poll(async () => (await st(page)).gh).toBe(2)
  await K(page, 'Tab')
  s = await st(page)
  expect(s.gh).toBe(0)
  expect(s.v.endsWith('when I find a bug beside the job:\n    think: not what was asked. Leave it.') && s.a === s.v.length).toBe(true)
  await K(page, 'ControlOrMeta+Enter')
  await expect.poll(() => out(page)).toContain('Handled by your flow, line 6.')
})

for (const width of [1440, 1100, 820, 390, 320]) {
  test(`the coloured layer wraps as the textarea does, at ${width}`, async ({ page }) => {
    await fresh(page, { width })
    const flow = `${FEE}read terms.md\nask Sam: how much, and from when, and is it once or every month that it's late, and does it compound?\nedit invoice.rs: add the fee; pass today's date in, so a test can give it one   # a clock can't be tested\n\nwhen a test I didn't write fails:\n    read it and work out why          # never change a test to make it pass\n    fix the cause, or tell Sam which test and what I think it's telling us about the totals\n\nsay: Done. 2% once, after 30 days. I haven't checked invoices already paid late, or the statements.`
    await page.evaluate((f) => {
      const t = document.querySelector<HTMLTextAreaElement>('.ed-ta')!
      t.select()
      document.execCommand('insertText', false, f)
    }, flow)
    const r = await page.evaluate(() => {
      const t = document.querySelector<HTMLTextAreaElement>('.ed-ta')!
      const hl = document.querySelector<HTMLElement>('.ed-hl')!
      const h0 = t.style.height
      const v0 = t.value
      const cs = getComputedStyle(t)
      const lh = parseFloat(cs.lineHeight)
      const pad = parseFloat(cs.paddingTop) + parseFloat(cs.paddingBottom)
      t.style.height = '0px'
      const need = t.scrollHeight
      // Each line's rows, in the textarea holding only it, and as the layer drew it.
      const rows = v0.split('\n').map((l) => {
        t.value = l
        return Math.round((t.scrollHeight - pad) / lh)
      })
      t.value = v0
      t.style.height = h0
      const drawn = Array.from(hl.children).map((e) => Math.round((e as HTMLElement).offsetHeight / lh))
      return { need, has: hl.offsetHeight, rows: rows.join(''), drawn: drawn.join('') }
    })
    expect(r.drawn).toBe(r.rows)
    expect(Math.abs(r.need - r.has)).toBeLessThanOrEqual(1)
  })
}
