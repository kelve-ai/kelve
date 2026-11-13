// With no key for kelve's model, every page that needs one asks for it
// there, knowing there's none before it asks kelve: Dot alone, an episode
// with a character, a look, instead, and the end of a run. None of them
// asks kelve for what it can't do yet, so none logs an error. Given there,
// at the end of the run, Dot learns from it.

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { expect, type Page, test } from '@playwright/test'
import { play, TOTALS } from '../session'
import { me, signInHome } from '../world'

const KEY = 'sk-ant-api03-e2e-key-0123456789abcdef'

/** A call from the signed-in page. */
async function api(page: Page, method: string, path: string, body?: unknown) {
  const [status, text] = await page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path, { method, headers: { 'content-type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) })
      return [r.status, await r.text()] as const
    },
    [method, path, body] as const,
  )
  expect(status, `${method} ${path}: ${text}`).toBeLessThan(300)
  return text ? JSON.parse(text) : undefined
}

/** The late fee's careful flow, from its golden runs: it runs to its end. */
const CAREFUL = (JSON.parse(readFileSync(resolve(import.meta.dirname, '../../../content/tests/runs/a-late-fee.json'), 'utf8')).flows as { name: string; text: string }[]).find((f) => f.name === 'careful')!.text

test('with no key, each page that needs one asks for it there, and logs no errors', async ({ page, browserName }) => {
  const errors: string[] = []
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text())
  })
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('response', (r) => {
    if (r.status() === 428) errors.push(`${r.request().method()} ${r.url()}: 428`)
  })
  await signInHome(page)
  // Every browser shares one kelve: no key, a character, and the files these pages start from.
  await api(page, 'POST', '/api/settings/model', { provider: 'anthropic', key: '' })
  await api(page, 'PUT', '/api/tasks/who-is-dot/flow', { flow: `voice: dry, few words\nlikes: ${browserName}, ${Date.now()}` })
  await api(page, 'PUT', '/api/tasks/a-late-fee/flow', { flow: CAREFUL })
  await api(page, 'PUT', '/api/tasks/a-discount-code/flow', { flow: '' })

  // Dot alone, from Start.
  await page.goto('/#/sim/a-discount-code')
  await page.getByRole('button', { name: /^Start/ }).click()
  await expect(page.locator('.needs-key')).toContainText('Writing it needs your Anthropic key.')

  // An episode, with a character: in its own voice.
  await page.goto('/#/port/the-same-table')
  await expect(page.locator('.needs-key')).toContainText(/in its own voice needs your Anthropic key\./)

  // A look.
  await page.goto('/#/quarters')
  await page.getByRole('region', { name: 'Quarters' }).getByRole('button', { name: /^Change how .+ looks$/ }).click()
  await expect(page.locator('.needs-key')).toContainText(/^Drawing .+ needs your Anthropic key\./)

  // Instead, under one of a session's lines.
  play(me(), `key-${browserName}-${Date.now()}`, TOTALS)
  await page.goto('/#/log')
  await page.getByRole('link', { name: /The CSV export’s totals are off by a penny/ }).first().click()
  const frame = page.getByRole('article', { name: /The CSV export’s totals/ })
  await frame.locator('.ln[data-n]').filter({ hasText: 'edit tests/export.rs' }).locator('.fx').click()
  const field = frame.getByRole('textbox', { name: 'What it should have done instead' })
  await field.fill('find out why the test fails before touching it')
  await field.press('Enter')
  await expect(frame.getByText('Keeping what it should have done needs your Anthropic key.')).toBeVisible()

  // The end of a run: learning from it, which waits for the key; given there, Dot learns.
  await page.goto('/#/sim/a-late-fee')
  await page.getByRole('button', { name: /^Run/ }).click()
  await expect(page.locator('.oreply').first()).toContainText('Sam')
  const ask = page.locator('.needs-key')
  await expect(ask).toContainText('Learning from this run needs your Anthropic key.')
  expect(errors).toEqual([])
  await ask.getByRole('textbox').fill(KEY)
  await page.keyboard.press('Enter')
  await expect(page.locator('.learnt .tr').first()).toBeVisible()
  expect(errors).toEqual([])

  await api(page, 'POST', '/api/settings/model', { key: '' })
  await api(page, 'PUT', '/api/tasks/who-is-dot/flow', { flow: '' })
  const p = await api(page, 'GET', '/api/persona')
  for (const a of p.areas) for (const l of a.lines) await api(page, 'POST', `/api/persona/lines/${l.id}/remove`, {})
})
