// Home and the debrief, as people use them (boards Home and OneDown): the agent
// hands its work over and writes its debrief; home asks you to read it; a short
// summary leads to the code, and then you go through how it went about the work,
// one thing at a time, down one document, writing on each in the page: teaching
// it, asking it, or going on. What's past is a line you can reopen. A small change
// can be debriefed anyway. The stand-in agent writes the debriefs, the research
// and the explanations, as kelve asks (e2e/debriefs.ts).

import { expect, test } from '@playwright/test'
import { debriefed, explained, handOver, researched } from '../debriefs'
import { startKelve } from '../stack'
import { agent } from '../agent'
import { ledger, secret, signIn, world } from '../world'

/** A title no other test, or run, has. */
const unique = (title: string) => `${title} ${Date.now().toString(36)}`

/**
 * Every other debrief waiting is sent, as the tests share one kelve: with
 * one piece of work waiting, home offers its own debrief, not the day's.
 */
async function onlyThisWaiting(page: import('@playwright/test').Page, id: number) {
  const home = (await (await page.request.get('/api/home')).json()) as { days: Array<{ items: Array<{ kind: string; to: string | null }> }> }
  for (const item of home.days.flatMap((d) => d.items)) {
    const other = /^debrief\/(\d+)$/.exec(item.to ?? '')?.[1]
    if (item.kind === 'debrief' && other && Number(other) !== id) await page.request.post(`/api/debriefs/${other}/send`)
  }
}

const toEnd = process.platform === 'darwin' ? 'Meta+ArrowDown' : 'Control+End'
const page_ = (where: import('@playwright/test').Page) => where.locator('.st.now').getByRole('textbox', { name: /Your notes on/ })

test('home’s next line is the debrief: you go through how it did the work, teach it, and send it', async ({ page }) => {
  const title = unique('Retries that back off')
  const { id } = await debriefed(title)
  await signIn(page)
  await onlyThisWaiting(page, id)
  // Home teaches a skill at a time (teach.spec.ts); the piece of work's own debrief opens from its line.
  await page.goto('/#/')
  await page.locator('.hm-row').filter({ hasText: title }).getByRole('link', { name: 'Open' }).click()
  await expect(page).toHaveURL(new RegExp(`#/debrief/${id}`))
  await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible()
  await expect(page.getByText('What I did')).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Accept' })).toHaveCount(0)

  // One thing at a time: the question, and a page to write on, with the caret in it.
  const now = page.locator('.st.now')
  await expect(now.getByRole('heading', { name: 'Write the waiting by hand, with no retry crate' })).toBeAttached()
  await expect(now.getByText('When is a crate worth it, rather than a few lines by hand?')).toBeVisible()
  await expect(page.getByText('Start from 200 milliseconds')).toHaveCount(0)
  const words = page_(page)
  await expect(words).toBeFocused()
  await expect(words).toHaveCSS('outline-style', 'none')

  // A phrase leads to its lines, on the facing page.
  const code = page.getByRole('complementary', { name: 'The code' })
  await page.getByRole('link', { name: 'waits before trying again' }).click()
  await expect(code.locator('.ln.hot').first()).toContainText('wait')

  // An idea in the words is asked about there, and explained under it.
  await now.locator('[data-term="Exponential backoff"]').click()
  await expect(words).toContainText('What’s Exponential backoff?')
  await now.locator('.nb-found').getByRole('button', { name: 'Explain it in this code' }).click()
  await expect(now.getByText('I’ll explain it in this code next time I work')).toBeVisible()
  await explained(id, 'Exponential backoff', 'Here, `wait()` **doubles each wait**.')
  await expect(now.locator('.nb-found')).toContainText('doubles each wait', { timeout: 10_000 })
  await now.locator('.nb-found').getByRole('button', { name: 'I know this' }).click()
  await expect.poll(async () => (await (await page.request.get('/api/known')).json()) as string[]).toContain('Exponential backoff')

  // Teaching: your own words, and the foot says what happens.
  await words.click()
  await page.keyboard.press(toEnd)
  await page.keyboard.press('Enter')
  await page.keyboard.type('Use a crate for this once it needs more than a loop.')
  // What's written keeps itself.
  await expect.poll(async () => {
    const v = (await (await page.request.get(`/api/debriefs/${id}`)).json()) as { approach: Array<{ notes: string }> }
    return v.approach[0].notes
  }).toContain('Use a crate')
  const foot = page.locator('.foot')
  await expect(foot.getByRole('button', { name: /Teach this/ })).toBeVisible()
  await page.keyboard.press('ControlOrMeta+Enter')

  // On to the next, with the last a line that says what you said.
  await expect(page.locator('.st.now').getByRole('heading', { name: 'Start from 200 milliseconds' })).toBeAttached()
  const past = page.locator('.st.past .colline').first()
  await expect(past).toContainText('Use a crate for this')
  await expect(foot.getByRole('button', { name: /Next/ })).toBeVisible()
  await expect(page_(page)).toBeFocused()
  // Nothing written, it just goes on.
  await page.keyboard.press('ControlOrMeta+Enter')

  // The end: what you taught, what you passed by, and one key to send.
  const fin = page.locator('.fin2')
  await expect(fin.getByRole('heading', { name: 'What you taught me' })).toBeVisible()
  await expect(fin.locator('.endr').first()).toContainText('Use a crate for this')
  await expect(fin.locator('.endr.quietly')).toContainText('No view, so I carry on as I am.')
  await expect(fin.getByText('That’s one thing a standard agent was never told.')).toBeVisible()
  await expect(fin.getByText(/What you taught me goes into/)).toBeVisible()
  await page.keyboard.press('s')
  await expect(page.getByRole('heading', { level: 1, name: 'Sent to your agent' })).toBeVisible()
  // The line that flies to its place has landed.
  await expect(page.locator('.flyer')).toHaveCount(0)
  await expect(page.getByText('Use a crate for this')).toBeVisible()
  // Before your agent puts it in a skill, there's nothing to check yet.
  await expect(page.getByText(/^I’ll put it in your skill next time I work\. Then you can find out here/)).toBeVisible()

  // Home: done, a line on the timeline.
  await page.getByRole('link', { name: 'Back to home' }).click()
  const line = page.locator('.hm-row').filter({ hasText: title })
  await expect(line.getByRole('link', { name: 'Open' })).toBeVisible()
  await expect(page.locator('.hm-next').filter({ hasText: title })).toHaveCount(0)
})

test('you can go back to anything and change it, and a reload opens where you got to', async ({ page }) => {
  const { id } = await debriefed(unique('Retries, gone back to'))
  await signIn(page)
  await page.goto(`/#/debrief/${id}`)
  await expect(page_(page)).toBeFocused()
  await page.keyboard.type('Keep it by hand under 50 lines.')
  await page.keyboard.press('ControlOrMeta+Enter')
  const now = page.locator('.st.now')
  await expect(now.getByRole('heading', { name: 'Start from 200 milliseconds' })).toBeAttached()
  await expect(page_(page)).toBeFocused()
  await page.keyboard.type('half a thought')

  // Back, from the keyboard: what you wrote is there, to change.
  await page.keyboard.press('Alt+ArrowUp')
  await expect(now.getByRole('heading', { name: /Write the waiting by hand/ })).toBeAttached()
  await expect(page_(page)).toContainText('Keep it by hand under 50 lines.')
  await expect(page.locator('.foot').getByRole('button', { name: /Keep this/ })).toBeVisible()
  // Esc leaves it as it was, and your half a thought is where you left it.
  await page_(page).click()
  await page.keyboard.press(toEnd)
  await page.keyboard.type(' NOPE')
  await page.keyboard.press('Escape')
  await expect(now.getByRole('heading', { name: 'Start from 200 milliseconds' })).toBeAttached()
  await expect(page_(page)).toContainText('half a thought')
  await expect(page.locator('.st.past .colline').first()).not.toContainText('NOPE')

  // Click the line: ⌘↵ keeps the change, and you're back where you were.
  await page.locator('.st.past .colline').first().click()
  await expect(page_(page)).toContainText('Keep it by hand under 50 lines.')
  await page_(page).click()
  await page.keyboard.press(toEnd)
  await page.keyboard.type(' Or a crate.')
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect(now.getByRole('heading', { name: 'Start from 200 milliseconds' })).toBeAttached()
  await expect.poll(async () => {
    const v = (await (await page.request.get(`/api/debriefs/${id}`)).json()) as { approach: Array<{ teaching: { words: string } }> }
    return v.approach[0].teaching.words
  }).toContain('Or a crate.')

  // It opens where you got to.
  await expect.poll(async () => ((await (await page.request.get(`/api/debriefs/${id}`)).json()) as { reached: number }).reached).toBe(1)
  await page.reload()
  await expect(page.locator('.st.now').getByRole('heading', { name: 'Start from 200 milliseconds' })).toBeAttached()
})

test('it’s a page of markdown: Enter is a new line, lists carry on, and selecting teaches just those words', async ({ page }) => {
  const { id } = await debriefed(unique('Retries, written about'))
  await signIn(page)
  await page.goto(`/#/debrief/${id}`)
  const words = page_(page)
  await expect(words).toBeFocused()
  // The page starts with your agent's question, why and ways into a rule, in its ink, and the caret under them.
  await expect(words.locator('.cm-line.nb-agent-first')).toHaveCount(1)
  await expect(words.locator('.cm-line.wr-h3').first()).toContainText('When is a crate worth it')
  const before = await words.locator('.cm-line').count()
  await page.keyboard.type('## When a crate is worth it')
  await page.keyboard.press('Enter')
  await page.keyboard.type('- two callers need the **same limit**')
  await page.keyboard.press('Enter')
  await page.keyboard.type('the code is long')
  await expect(page.locator('.st.now').getByRole('heading', { name: /Write the waiting/ })).toBeAttached()
  await expect(words.locator('.cm-line')).toHaveCount(before + 2)
  await expect(words).toContainText('the code is long')
  // Back to any line, to change it.
  await words.locator('.cm-line', { hasText: 'When a crate is worth it' }).click()
  await page.keyboard.type('!')
  await page.keyboard.press(toEnd)

  // Only what's selected is taught, and the foot says so; the rest stays yours.
  await words.locator('.cm-line', { hasText: 'the code is long' }).click({ clickCount: 3, position: { x: 30, y: 12 } })
  const foot = page.locator('.foot')
  await expect(foot.getByRole('button', { name: /Teach these words/ })).toBeVisible()
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect.poll(async () => {
    const v = (await (await page.request.get(`/api/debriefs/${id}`)).json()) as { approach: Array<{ notes: string; teaching: { words: string; taught: boolean } }> }
    return [v.approach[0].teaching.taught, v.approach[0].teaching.words, v.approach[0].notes.includes('same limit')]
  }).toEqual([true, expect.stringContaining('the code is long'), true])
})

test('a ? turns red and asks: the answer lands under it, you can call it off, and its words aren’t yours until you change them', async ({ page }) => {
  const { id } = await debriefed(unique('Retries, asked about'))
  await signIn(page)
  await page.goto(`/#/debrief/${id}`)
  const now = page.locator('.st.now')
  const doc = page_(page)
  await expect(doc).toBeFocused()
  // Only at the start of a line.
  await page.keyboard.type('Is this right? Not sure.')
  await expect(now.locator('.nb-mark')).toHaveCount(0)
  await page.keyboard.press('Enter')
  await page.keyboard.type('? should I call this off')
  await expect(now.locator('.nb-mark')).toBeVisible()
  expect(await now.locator('.nb-mark').evaluate((e) => getComputedStyle(e).color)).not.toBe(await now.locator('.cm-content').evaluate((e) => getComputedStyle(e).color))
  await page.keyboard.press('Enter')
  await expect(now.getByText('I’ll look into this next time I work')).toBeVisible()
  // Never mind calls it off, and takes its line.
  await now.getByRole('button', { name: 'Never mind' }).click()
  await expect(now.getByText('I’ll look into this next time I work')).toHaveCount(0)
  await expect(doc).not.toContainText('call this off')
  await page.waitForTimeout(700)
  await page.reload()
  await expect(page_(page)).toContainText('Is this right?')
  await expect(page.getByText('I’ll look into this next time I work')).toHaveCount(0)
  await page.goto('/#/')
  await expect(page.getByRole('main').getByText(/I’ll look into your/)).toHaveCount(0)

  // Asked again, your agent answers, under the question.
  await page.goto(`/#/debrief/${id}`)
  await page_(page).click()
  await page.keyboard.press(toEnd)
  await page.keyboard.press('Enter')
  await page.keyboard.type('? when does a crate pay')
  await page.keyboard.press('Enter')
  await expect(page.getByText('I’ll look into this next time I work')).toBeVisible()
  await page.waitForTimeout(700)
  await researched(id, 1, '#### What your agent found\n\nStart from **half a second**: a blip passes, and nobody waits long.\n\n| Option | For | Against |\n|---|---|---|\n| **Half a second** | Rides out a blip | A little slower |\n| A second | Kinder to the server | Feels slow |\n\n**It suggests** half a second to start.\n\nSources: [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110)\n')
  // It lands as markdown in the page, under the question, in your agent's ink, with its mark once.
  const doc2 = page_(page)
  await expect(doc2).toContainText('half a second', { timeout: 10_000 })
  await expect(doc2).not.toContainText('What your agent found')
  const suggests = page.locator('.st.now .cm-line.nb-agent', { hasText: /It suggests/ })
  await expect(suggests).toBeVisible()
  await expect(page.locator('.st.now .nb-table.nb-agent')).toContainText('Rides out a blip')
  // Its words aren't yours until you change them.
  await suggests.click({ clickCount: 3, position: { x: 20, y: 12 } })
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect(page.getByText('Change it to your own words to teach it.')).toBeVisible()
  // Changed, they're yours; and what was put in the page is never put in again.
  await suggests.click()
  await page.keyboard.press('End')
  await page.keyboard.type(', for a bank')
  await expect(page.locator('.st.now .cm-line', { hasText: 'for a bank' })).not.toHaveClass(/nb-agent/)
  await expect.poll(async () => {
    const v = (await (await page.request.get(`/api/debriefs/${id}`)).json()) as { approach: Array<{ notes: string; questions: Array<{ placed: boolean }> }> }
    const a = v.approach[0]
    return [a.notes.includes('for a bank'), a.notes.split('half a second').length - 1, a.questions.some((q) => q.placed)]
  }).toEqual([true, 2, true])
  await expect(page.locator('.st.now').getByRole('heading', { name: /Write the waiting/ })).toBeAttached()
})

test('a very big note stays quick to type in', async ({ page }) => {
  const { id } = await debriefed(unique('Retries, big note'))
  await signIn(page)
  await page.goto(`/#/debrief/${id}`)
  await expect(page_(page)).toBeFocused()
  const big = Array.from({ length: 2000 }, (_, i) => (i % 400 === 0 ? `# Part ${i / 400 + 1}` : `Line ${i} of a very long note, with **some bold** and \`some code\`.`)).join('\n')
  await page.keyboard.insertText(big)
  await expect(page_(page)).toContainText('Line 1999', { timeout: 15_000 })
  const before = Date.now()
  await page.keyboard.type('quick')
  expect(Date.now() - before).toBeLessThan(2000)
})

test('a small change can be debriefed anyway, and the viewer shows each choice beside its lines', async ({ page }) => {
  const small = unique('A typo in the README')
  await handOver(small)
  await signIn(page)
  await page.goto('/#/')
  const row = page.locator('.hm-row').filter({ hasText: small })
  await row.getByRole('button', { name: 'Debrief it' }).click()
  await expect(page.getByRole('heading', { level: 1, name: small })).toBeVisible()
  await expect(page.getByText('Waiting for your agent')).toBeVisible()
  await expect(page.getByText('It’ll be on home when it’s ready.')).toBeVisible()

  const title = unique('Retries, file by file')
  const { id } = await debriefed(title)
  // Handed over, the tab you have goes to it by itself.
  await expect(page).toHaveURL(new RegExp(`#/debrief/${id}`))
  const code = page.getByRole('complementary', { name: 'The code' })
  await code.getByRole('button', { name: 'All files' }).click()
  await code.getByRole('navigation', { name: 'Files' }).getByRole('button', { name: /retry\.rs/ }).click()
  await expect(code.getByRole('button', { name: 'Whole file' })).toHaveAttribute('aria-pressed', 'true')
  await expect(code.locator('.ln').filter({ hasText: '200 * 2u64.pow(attempt)' })).toBeVisible()
  await expect(code.locator('.nt').filter({ hasText: 'Write the waiting by hand' })).toBeVisible()
  // The old address leads here, at full width.
  await page.goto(`/#/change/${id}?file=src%2Fretry.rs`)
  await expect(page).toHaveURL(/wide=1/)
  await expect(code.getByRole('button', { name: 'Back to reading' })).toBeVisible()
  await expect(code.getByRole('navigation', { name: 'Files' }).getByRole('button', { name: /retry\.rs/ })).toHaveAttribute('aria-current', 'true')
})

test('a change’s files sit inside their folders, and [ and ] step down them', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1?wide=1&file=src%2Fargs.rs')
  const code = page.getByRole('complementary', { name: 'The code' })
  const files = code.getByRole('navigation', { name: 'Files' })
  await expect(files).toBeVisible()
  await expect(files).not.toContainText('src/')
  const name = () => page.locator('.vw-t .path').textContent()
  const before = await name()
  await page.keyboard.press(']')
  await expect.poll(name).not.toBe(before)
  await page.keyboard.press('[')
  await expect.poll(name).toBe(before)
  await files.getByRole('textbox', { name: 'Find a file' }).fill('clock')
  await expect(files.getByRole('button', { name: /clock\.rs/ })).toBeVisible()
  await expect(files.getByRole('button', { name: /fetch\.rs/ })).toHaveCount(0)
})

test('every line of a file is coloured, the lines it took out as well as those it kept', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1?wide=1&file=README.md')
  const code = page.getByRole('complementary', { name: 'The code' })
  await expect(code.locator('.ln.ctx .hljs-section')).toHaveText('## Options')
  await expect(code.locator('.ln.del .tx.code')).toHaveText('fetch gives up on the first failure.')
  await expect(code.locator('.ln .tx:not(.code)')).toHaveCount(0)
})

test('the lines a link leads to keep their own colours, with a bar beside them, and so does the rest', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1')
  const code = page.getByRole('complementary', { name: 'The code' })
  await page.waitForTimeout(800)
  await page.locator('[data-item="top"] a.rf').hover()
  const hot = code.locator('.ln.hot.add').first()
  await expect(hot).toBeVisible()
  // Added, so still tinted green, not the accent; the accent is the bar.
  await expect(hot).toHaveCSS('background-color', 'rgba(63, 143, 79, 0.07)')
  await expect(hot).toHaveCSS('box-shadow', /inset/)
  // The rest keeps its colours too, and has no bar.
  const rest = code.locator('.ln.add:not(.hot)').first()
  await expect(rest).toHaveCSS('background-color', 'rgba(63, 143, 79, 0.07)')
  await expect(rest).toHaveCSS('box-shadow', 'none')
})

test('what you corrected comes first: teach it as it stands, or say only here', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1')
  const now = page.locator('.st.now')
  await expect(now.getByRole('heading', { name: /You corrected me: use a loop here/ })).toBeVisible()
  await expect(now.getByText('Only here, or every time?')).toBeVisible()
  // What the agent drafted is a draft, under the page, never words of yours.
  const words = page_(page)
  await expect(words).not.toContainText('Prefer a loop')
  await expect(now.locator('.st-draft')).toContainText('Prefer a loop')
  await expect(words).toHaveCSS('outline-style', 'none')
  await expect(page.locator('.foot').getByRole('button', { name: /Only here/ }).first()).toBeVisible()
  await now.getByRole('button', { name: 'Start from what I’d do' }).click()
  await expect(words).toContainText('Prefer a loop')
  await expect(page.locator('.foot').getByRole('button', { name: /Teach this/ })).toBeVisible()
  // Taken as it stands, it isn't yours yet.
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect(page.getByRole('alert')).toContainText('Change it to your own words to teach it.')
  await page.keyboard.press('Alt+KeyO')
  await expect(page.locator('.st.past .colline').first()).toContainText('Only here')
  await expect(now.getByRole('heading', { name: /Write the waiting by hand/ })).toBeAttached()
})

test('ending early decides nothing you didn’t, and what you start on a correction keeps itself', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1')
  await expect(page_(page)).toBeFocused()
  await expect(page.locator('.foot').getByRole('button', { name: /Change skill: Rust/ })).toBeVisible()
  // A ? on a correction is only words: there's nothing to ask here.
  await page.keyboard.press(toEnd)
  await page.keyboard.press('Enter')
  await page.keyboard.type('? is it')
  await expect(page.locator('.foot').getByRole('button', { name: /Teach this/ })).toBeVisible()
  await page.goto('about:blank')
  await page.goto('/?example#/example/debrief/1')
  // End here, untouched: neither taught, nor only here.
  await expect(page_(page)).toBeFocused()
  await page.keyboard.press('Alt+KeyK')
  await expect(page.locator('.foot').getByRole('button', { name: /Change skill: a new skill/ })).toBeVisible()
  await page.keyboard.press('Alt+KeyK')
  await page.keyboard.press('Alt+KeyE')
  const fin = page.locator('.fin2')
  await expect(fin.getByRole('heading', { name: 'Nothing taught this time' })).toBeVisible()
  await expect(fin.getByText('What you corrected and didn’t teach comes back in your next debrief.')).toBeVisible()
  await expect(fin.getByText('Only here, so I don’t carry it on.')).toHaveCount(0)
})

test('a phrase leads to its lines: hover to look, click to stay, and the lines lead back', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1')
  const code = page.getByRole('complementary', { name: 'The code' })
  const phrase = page.locator('[data-item="top"] a.rf')
  await page.waitForTimeout(800)
  // Hovering shows them, and the thread runs from the words to the lines.
  await phrase.hover()
  await expect(phrase).toHaveClass(/hot/)
  await expect(code.locator('.ln.hot').first()).toBeVisible()
  await expect(page.locator('#thread path')).toHaveAttribute('d', /^M/)
  // Clicking keeps them, and it's in the address.
  await phrase.click()
  await page.mouse.move(5, 500)
  await page.waitForTimeout(400)
  await expect(code.locator('.ln.hot').first()).toBeVisible()
  await expect(page).toHaveURL(/lines=8-16/)
  // Hovering the lines lights up the words.
  await code.locator('.ln.linked').first().hover()
  await expect(page.locator('a.rf.hot').first()).toBeVisible()
})

test('a phrase leads to its lines however long their code takes to come, level with it', async ({ page }) => {
  const { id } = await debriefed(unique('Retries, slow to come'))
  await signIn(page)
  // The code comes slowly, as a big change's can.
  await page.route('**/diff?path=**', async (route) => {
    await new Promise((r) => setTimeout(r, 6000))
    await route.continue()
  })
  await page.goto(`/#/debrief/${id}`)
  const phrase = page.getByRole('link', { name: 'waits before trying again' })
  await phrase.click()
  await page.mouse.move(5, 500)
  const code = page.getByRole('complementary', { name: 'The code' })
  await expect(code.locator('.ln.hot').first()).toBeVisible({ timeout: 15_000 })
  // Once it's there, its first line comes level with the words.
  await expect.poll(async () => {
    const line = await code.locator('.ln.hot').first().boundingBox()
    const words = await phrase.boundingBox()
    return line && words ? Math.abs(line.y + line.height / 2 - (words.y + words.height / 2)) : 999
  }, { timeout: 5000 }).toBeLessThan(30)
})

test('a new debrief leaves the one you’re in open, and says so', async ({ page }) => {
  const { id: first } = await debriefed(unique('Retries, the one you’re in'))
  await signIn(page)
  await page.goto(`/#/debrief/${first}`)
  await expect(page_(page)).toBeFocused()
  await debriefed(unique('Retries, more work'))
  await expect(page.getByText('Your agent handed over more work.')).toBeVisible()
  expect(page.url()).toContain(`/debrief/${first}`)
  await page.getByRole('button', { name: 'Not now' }).click()
  // The code view has no notes of its own.
  await expect(page.getByRole('complementary', { name: 'The code' }).getByRole('button', { name: 'All notes' })).toHaveCount(0)
})

test('a link takes over only once you rest on it, and crossing the words moves nothing', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1')
  await expect(page_(page)).toBeFocused()
  const phrase = page.locator('[data-item="top"] a.rf')
  await page.waitForTimeout(800)
  const before = await page.locator('a.rf.hot').first().textContent()
  // Across it and off again, quickly: nothing changes.
  await phrase.hover()
  await page.mouse.move(5, 500)
  await page.waitForTimeout(350)
  await expect(page.locator('a.rf.hot').first()).toHaveText(before ?? '')
  // Resting on it, it takes over.
  await phrase.hover()
  await expect(phrase).toHaveClass(/hot/)
})

test('the first letter starts writing: the question goes up, one line names what’s above, and Esc goes back', async ({ page }) => {
  await signIn(page)
  await page.setViewportSize({ width: 1280, height: 640 })
  await page.goto('/?example#/example/debrief/1')
  await expect(page_(page)).toBeFocused()
  await page.keyboard.press('ControlOrMeta+Enter')
  await page.waitForTimeout(1100)
  const ask = () => page.evaluate(() => Math.round(document.querySelector('.st.now .st-ask')!.getBoundingClientRect().top))
  const reading = await ask()
  const above = page.locator('.above')
  await expect(above).not.toHaveClass(/on/)
  // The first letter glides the question up near the top, and what's above it goes to one line.
  await page.keyboard.type('H')
  await expect.poll(ask).toBeLessThan(0.15 * 640 + 4)
  await expect(above).toHaveClass(/on/)
  await expect(above).toContainText('Write the waiting by hand')
  // As the note gets long, the line you're on stays no lower than 40%, and the line names the question instead.
  await page.keyboard.type('ere’s what I’d do.')
  for (let i = 0; i < 14; i++) await page.keyboard.type(`\nLine ${i + 1} of a long note.`)
  const caret = () => page.evaluate(() => Math.round(getSelection()!.getRangeAt(0).getBoundingClientRect().top))
  await expect.poll(caret).toBeLessThanOrEqual(0.4 * 640 + 4)
  await expect(above).toContainText('Where’s your line for adding a crate?')
  // Esc goes back to reading, where it was.
  await page.keyboard.press('Escape')
  await expect(above).not.toHaveClass(/on/)
  await expect.poll(async () => Math.abs((await ask()) - reading)).toBeLessThan(4)
})

test('opening, the title stays in view, and the first question sits where it falls, with room to write below', async ({ page }) => {
  await signIn(page)
  for (const height of [900, 640]) {
    await page.setViewportSize({ width: 1440, height })
    await page.goto('/?example#/example/debrief/1')
    await page.reload()
    await expect(page_(page)).toBeFocused()
    await page.waitForTimeout(600)
    const at = await page.evaluate(() => ({
      title: document.querySelector('.sum-h')!.getBoundingClientRect().top,
      ask: document.querySelector('.st.now .st-ask')!.getBoundingClientRect().top,
      scrolled: scrollY,
    }))
    // In a window of a laptop's height nothing moves; in a short one, only
    // as much as leaves room to write, and the title still shows.
    if (height === 900) expect(at.scrolled).toBe(0)
    expect(at.title).toBeGreaterThanOrEqual(0)
    expect(at.ask).toBeLessThanOrEqual(height - 300 + 1)
  }
})

test('going on, one link is live, the page holds still, and the code comes level with it, whole', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1')
  await expect(page_(page)).toBeFocused()
  for (const _ of [1, 2, 3]) {
    await page.keyboard.press('ControlOrMeta+Enter')
    await page.waitForTimeout(1000)
    await expect.poll(() => page.evaluate(() => {
      const d = document.querySelector('#thread path')?.getAttribute('d') ?? ''
      const m = /^M\S+ (\S+) C\S+ \S+ \S+ \S+ \S+ (\S+)/.exec(d)
      return m ? Math.abs(Number(m[1]) - Number(m[2])) : 0
    })).toBeLessThan(8)
    await expect(page.locator('#thread path')).toHaveCount(1)
    expect(await page.locator('a.rf.hot').count()).toBeLessThanOrEqual(1)
    // The question holds high up, with the page to write on below it.
    const held = await page.evaluate(() => document.querySelector('.st.now .st-ask')!.getBoundingClientRect().top)
    expect(Math.abs(held - 0.34 * (page.viewportSize()?.height ?? 0))).toBeLessThan(4)
    const fits = await page.evaluate(() => {
      const lines = [...document.querySelectorAll('.ln.hot')]
      if (!lines.length) return true
      const box = document.querySelector('.vw-s')!.getBoundingClientRect()
      return lines[0].getBoundingClientRect().top >= box.top && lines[lines.length - 1].getBoundingClientRect().bottom <= box.bottom
    })
    expect(fits).toBe(true)
  }
})

test('a key for everything: on the buttons, the foot and from the page you’re writing on', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1')
  const code = page.getByRole('complementary', { name: 'The code' })
  const pressed = (name: string) => expect(code.getByRole('button', { name })).toHaveAttribute('aria-pressed', 'true')
  await expect(page_(page)).toBeFocused()
  // A letter alone is a letter while you write; with Option, it's still the key.
  await page.keyboard.type('f')
  await expect(code.getByRole('button', { name: 'Full width' })).toBeVisible()
  await page.keyboard.press('Alt+KeyF')
  await expect(code.getByRole('button', { name: 'Back to reading' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(code.getByRole('button', { name: 'Full width' })).toBeVisible()
  await page.keyboard.press('Alt+KeyL')
  // Out of the page, a letter alone.
  await page_(page).blur()
  await page.keyboard.press('2')
  await pressed('Whole file')
  await page.keyboard.press('3')
  await pressed('All files')
  await page.keyboard.press('1')
  await pressed('These lines')
  await page.keyboard.press('/')
  await expect(code.getByRole('textbox', { name: 'Find a file' })).toBeFocused()
  await page.keyboard.type('f')
  await expect(code.getByRole('textbox', { name: 'Find a file' })).toHaveValue('f')
  await page.keyboard.press('Escape')
  await page.locator('h1').first().click()
  await page.keyboard.press('1')
  // The debrief goes from one thing to the next itself: no Previous and Next.
  await expect(code.getByRole('button', { name: 'Previous' })).toHaveCount(0)
  await expect(code.getByRole('button', { name: 'Next' })).toHaveCount(0)
  await expect(code.getByRole('button', { name: 'Copy link' }).locator('kbd')).toBeVisible()
  // The foot says what the keys do, and e ends here.
  const foot = page.locator('.foot')
  await expect(foot.getByRole('button', { name: /End here/ }).locator('kbd')).toBeVisible()
  await expect(foot.getByRole('button', { name: /Change skill: Rust/ }).locator('kbd')).toBeVisible()
  await page.keyboard.press('e')
  await expect(page.locator('.fin2')).toBeVisible()
  // The header and footer stay out of the code's way.
  const small = await page.evaluate(() => [document.querySelector('.vw-h'), document.querySelector('.vw-f')].map((n) => (n as HTMLElement).offsetHeight))
  expect(Math.max(...small)).toBeLessThan(40)
})

test('a fair place to stop: go on, or leave the rest, and nothing is lost', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1?as=stop')
  const stop = page.locator('[data-item="stop"]')
  await expect(stop).toContainText('not about Rust')
  await page.keyboard.press('Enter')
  await expect(page.locator('.st.now').getByRole('heading', { name: /Leave 429 to the person/ })).toBeAttached()
  await page.goto('about:blank')
  await page.goto('/?example#/example/debrief/1?as=stop')
  await page.locator('[data-item="stop"]').getByRole('button', { name: /Leave them/ }).click()
  await expect(page.locator('.fin2')).toBeVisible()
})

test('a debrief says when there’s nothing to teach, and you can ask what else it chose', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1?as=nothing')
  await expect(page.getByText('Nothing to teach this time')).toBeVisible()
  await page.keyboard.press('w')
  await expect(page.getByText('I looked again')).toBeVisible()
})

test('one kind of work first: chosen, on home, and on Your agent, step by step', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/agent/first')
  await expect(page.getByRole('heading', { level: 1, name: /get better at (first|next)/ })).toBeVisible()
  await page.getByRole('radio', { name: /Rust/ }).click()
  await expect(page.getByRole('radio', { name: /Rust/ })).toContainText('Can earn a verified score')
  await page.getByRole('button', { name: 'Start with Rust' }).click()
  await expect(page).toHaveURL(/#\/$/)
  await expect(page.getByRole('link', { name: /Better at Rust/ })).toBeVisible()
  await page.getByRole('link', { name: /Better at Rust/ }).click()
  await expect(page.getByRole('heading', { level: 2, name: 'Better at Rust' })).toBeVisible()
  for (const step of ['You teach it', 'It changes what it does', 'It beats a standard agent']) await expect(page.getByRole('heading', { level: 3, name: step })).toBeVisible()
  await expect(page.getByRole('heading', { level: 3, name: 'Fits you' })).toHaveCount(0)
  await expect(page.getByRole('heading', { level: 2, name: 'What else it knows' })).toBeVisible()
})

test('lines selected in the code go into your notes, from beside them, and moving the mouse changes nothing', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1?as=going')
  const code = page.getByRole('complementary', { name: 'The code' })
  const teach = page_(page)
  await expect(teach).toBeFocused()
  const first = code.locator('.ln[data-n="27"] .tx')
  const last = code.locator('.ln[data-n="29"] .tx')
  await expect(first).toBeVisible()
  await page.waitForTimeout(1000)
  const a = await first.boundingBox()
  const b = await last.boundingBox()
  await page.mouse.move(a!.x + 2, a!.y + 4)
  await page.mouse.down()
  await page.mouse.move(b!.x + 60, b!.y + 4, { steps: 6 })
  await page.mouse.up()
  const add = page.getByRole('button', { name: 'Add lines 27 to 29 to your notes' })
  await expect(add).toBeVisible()
  const box = await add.boundingBox()
  expect(Math.abs(box!.y - (b!.y + 4))).toBeLessThan(70)
  // Crossing other lines on the way to it changes nothing.
  await code.locator('.ln[data-n="31"]').hover()
  await expect(add).toBeVisible()
  await add.click()
  await expect(teach).toContainText('random_between')
  await expect(add).toHaveCount(0)
})

test('the line between the words and the code can be dragged, and stays where you leave it', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/debrief/1')
  const code = page.getByRole('complementary', { name: 'The code' })
  const before = (await code.boundingBox())!
  const grip = page.getByRole('separator', { name: 'The width of the code' })
  const g = (await grip.boundingBox())!
  await page.mouse.move(g.x + g.width / 2, g.y + 300)
  await page.mouse.down()
  await page.mouse.move(g.x - 120, g.y + 300, { steps: 4 })
  await page.mouse.up()
  const after = (await code.boundingBox())!
  expect(after.width).toBeGreaterThan(before.width + 100)
  // The foot of the words never covers the edge of the code.
  await expect.poll(async () => {
    const foot = (await page.locator('.foot').boundingBox())!
    const now = (await code.boundingBox())!
    return foot.x + foot.width - now.x
  }).toBeLessThanOrEqual(0.5)
  await page.reload()
  await expect.poll(async () => (await code.boundingBox())!.width).toBeGreaterThan(before.width + 100)
  // And the keyboard moves it too.
  await grip.focus()
  await page.keyboard.press('ArrowRight')
  await expect.poll(async () => (await code.boundingBox())!.width).toBeLessThan(after.width)
  // And - and =, from anywhere.
  await page.locator('h1').first().click()
  const was = (await code.boundingBox())!.width
  await page.keyboard.press('Minus')
  await expect.poll(async () => (await code.boundingBox())!.width).toBeLessThan(was)
  await page.keyboard.press('Equal')
  await expect.poll(async () => (await code.boundingBox())!.width).toBeGreaterThan(was - 5)
})


test('home offers the example until you’ve opened it', async ({ page, browserName }) => {
  const port = Number(process.env.E2E_EXAMPLE_PORT ?? 4679) + (browserName === 'webkit' ? 2 : 0)
  const fresh = await startKelve(port, world().graph, { log: `e2e/.example-${browserName}.log` })
  try {
    await signIn(page, fresh)
    await page.goto(`${fresh.base}/#/`)
    // Someone new picks what to get better at first; put off, the example is next.
    const next = page.getByRole('region', { name: 'Next' })
    await expect(next.getByRole('button', { name: 'What should I get better at first?' })).toBeVisible()
    await page.keyboard.press('x')
    await page.getByRole('link', { name: 'Try the example' }).click()
    await expect(page.getByText('An example to try. Nothing here changes your skills.')).toBeVisible()
    await page.goto(`${fresh.base}/#/`)
    await page.reload()
    await expect(page.getByRole('region', { name: 'Your agent' })).toBeVisible()
    await expect(page.getByRole('link', { name: 'Try the example' })).toHaveCount(0)
  } finally {
    fresh.stop()
  }
})

test('the first debrief is of work the agent did before kelve, straight away', async ({ page, browserName }) => {
  const port = Number(process.env.E2E_EARLIER_PORT ?? 4687) + (browserName === 'webkit' ? 2 : 0)
  const fresh = await startKelve(port, world().graph, { log: `e2e/.earlier-${browserName}.log` })
  try {
    // The example project, its change the last commit: work the agent did
    // before kelve. "Open kelve", from there: kelve has it offer to debrief it.
    const root = ledger()
    const res = await fetch(`${fresh.base}/api/agent/first`, {
      method: 'POST',
      headers: { authorization: `Bearer ${secret(fresh)}`, 'content-type': 'application/json' },
      body: JSON.stringify({ path: root }),
    })
    const { text } = (await res.json()) as { text: string }
    expect(text).toContain('“Calls to the bank that are safe to retry”')
    expect(text).toContain('debrief: true')
    await signIn(page, fresh)
    await page.goto(`${fresh.base}/#/`)
    // Picking what to get better at first comes first (teach.spec.ts); put off here.
    const next = page.getByRole('region', { name: 'Next' })
    await expect(next.getByRole('button', { name: 'What should I get better at first?' })).toBeVisible()
    await page.keyboard.press('x')
    // Home says what was asked, and the rest is a line away.
    await expect(next.getByRole('button', { name: /Say yes where you talk to me/ })).toBeVisible()
    await expect(next.getByText('the latest work in ledger')).toBeVisible()
    await next.getByRole('button', { name: 'pick something else' }).click()
    await expect(next.getByRole('list', { name: 'Earlier work' }).getByRole('button', { name: /A ledger that never charges twice/ })).toBeVisible()
    // Yes, here: the debrief waits for the agent, which writes it as its next job.
    await page.keyboard.press('Enter')
    await expect(page).toHaveURL(/#\/debrief\/\d+/)
    await agent(fresh.base, secret(fresh)).work()
    await expect(page.getByRole('heading', { level: 1, name: 'Calls to the bank that are safe to retry' })).toBeVisible()
    // Home has nothing earlier to offer now.
    await page.goto(`${fresh.base}/#/`)
    await expect(page.getByRole('button', { name: /Say yes where you talk to me/ })).toHaveCount(0)
  } finally {
    fresh.stop()
  }
})

test('the example debrief, to try, changes nothing', async ({ page }) => {
  await signIn(page)
  await page.goto('/?example#/example/home?as=empty')
  await page.getByRole('region', { name: 'Next' }).getByRole('link', { name: 'Try the example' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Retry failed downloads with a growing wait' })).toBeVisible()
  // In kelve, the same, saying it's an example.
  await page.goto('/#/debrief/example')
  await expect(page.getByText('An example to try. Nothing here changes your skills.')).toBeVisible()
  await page.locator('.foot').getByRole('button', { name: /End here/ }).click()
  await page.locator('.fin2 .send').click()
  await expect(page.getByRole('heading', { level: 1, name: 'Sent to your agent' })).toBeVisible()
})
