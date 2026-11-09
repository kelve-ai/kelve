// kelve's jobs as they come: an agent left open runs `kelve wait` in the
// background, which ends when one of kelve's jobs is waiting, as something the
// person asks for in the browser, saying how to do it; the agent takes it as
// one doing jobs as they come. Its own kelve, so no other test's jobs wake it.

import { spawn } from 'node:child_process'
import { expect, test } from '@playwright/test'
import { answer, type Job } from '../agent'
import { debriefed } from '../debriefs'
import { startKelve } from '../stack'
import { secret, signIn, world } from '../world'

const caller = { agent: 'claude-code', model: 'stand-in', plan: 'pro', asTheyCome: true }

test('kelve wait ends when you ask in the browser, the page says it starts in a moment, and the agent left open does it', async ({ page, browserName }) => {
  const port = Number(process.env.E2E_WAIT_PORT ?? 4683) + (browserName === 'webkit' ? 2 : 0)
  const fresh = await startKelve(port, world().graph, { log: `e2e/.wait-${browserName}.log` })
  const call = async <T>(path: string, body: unknown): Promise<T> => {
    const res = await fetch(`${fresh.base}${path}`, {
      method: 'POST',
      headers: { authorization: `Bearer ${secret(fresh)}`, 'content-type': 'application/json' },
      body: JSON.stringify(body),
    })
    if (!res.ok) throw new Error(`kelve said no to ${path}: ${await res.text()}`)
    return (await res.json()) as T
  }
  /** Takes and does the next job, as an agent doing them as they come: the job, or null. */
  const doNext = async (): Promise<Job | null> => {
    const job = await call<Job | null>('/api/agent/next', caller)
    if (!job) return null
    const handed: { taken: string; why?: string } = await call('/api/agent/answer', { ...caller, job: job.job, answer: answer(job), more: false })
    if (handed.taken !== 'yes') throw new Error(`kelve didn't take the answer to ${job.about}: ${handed.why}`)
    return job
  }
  let wait: ReturnType<typeof spawn> | undefined
  try {
    const { id } = await debriefed(`Retries, done as they come ${Date.now().toString(36)}`, fresh)
    // Whatever the debrief left waiting is done first, so only what's asked below wakes it.
    for (let i = 0; i < 50 && (await doNext()); i++);

    wait = spawn(fresh.kelve, ['wait', '--minutes', '1'], {
      env: { ...process.env, KELVE_URL: fresh.base, KELVE_SECRET_FILE: fresh.secretFile, KELVE_DATA: fresh.dataDir, NO_COLOR: '1' },
      stdio: ['ignore', 'pipe', 'pipe'],
    })
    let said = ''
    wait.stdout?.on('data', (c) => { said += String(c) })
    const ended = new Promise<number | null>((done) => wait?.on('exit', done))
    let over = false
    void ended.then(() => { over = true })

    await signIn(page, fresh)
    await page.goto(`${fresh.base}/#/debrief/${id}`)
    const notes = page.locator('.st.now').getByRole('textbox', { name: /Your notes on/ })
    await expect(notes).toBeFocused()
    await page.waitForTimeout(3_000)
    expect(over, 'kelve wait ended with nothing asked').toBe(false)
    await page.keyboard.type('? when does a crate pay')
    await page.keyboard.press('Enter')
    // An agent is waiting for kelve's jobs, so the page says it starts in a moment, and asks nothing of you.
    await expect(page.locator('.st.now').getByText('I’ll look into this in a moment: I’m doing kelve’s jobs as they come.')).toBeVisible()
    await expect(page.locator('.st.now').getByText('To start now')).toHaveCount(0)

    // It ends, saying how many and how to do them; the agent does it.
    expect(await ended).toBe(0)
    expect(said).toContain('1 of kelve’s jobs is waiting'.replace('’', "'"))
    expect(said).toContain('next_job, giving asTheyCome: true')
    expect(said).toContain('run kelve wait in the background again')
    const job = await doNext()
    expect(job?.kind).toBe('research')
    // What it found lands in the page, in place of the line saying it would look.
    await expect(page.locator('.st.now').getByText('I’ll look into this in a moment: I’m doing kelve’s jobs as they come.')).toHaveCount(0, { timeout: 10_000 })
  } finally {
    wait?.kill()
    fresh.stop()
  }
})

test('settings turn off kelve’s jobs in your sessions, and give /kelve-jobs and the words to do them by hand', async ({ page }) => {
  await signIn(page)
  await page.goto('/#/settings')
  await expect(page.getByRole('switch', { name: 'Do kelve’s jobs in the sessions you work in' })).toBeChecked()
  await expect(page.getByText('Or leave a session doing them', { exact: true })).toBeVisible()
  await expect(page.getByText(/Type \/kelve-jobs in a Claude Code session you leave open/)).toBeVisible()
  await expect(page.getByText('run `kelve wait` in the background, and each time it ends, do what it says.')).toBeVisible()
})
