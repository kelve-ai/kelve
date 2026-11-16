// With no key for kelve's model, every page that needs one asks for it
// there, knowing there's none before it asks kelve: a look, instead, and
// Try it. None of them asks kelve for what it can't do yet, so none logs
// an error. Given there, in Try it's bar, the agent learns from the flow.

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

/** The first flow, written carefully, from the lexers' golden flows: it runs to its end. */
const CAREFUL = readFileSync(resolve(import.meta.dirname, '../../../content/tests/lex/your-first-flow-careful.flow'), 'utf8')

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
  await api(page, 'PUT', '/api/persona/character', { character: `voice: dry, few words\nlikes: ${browserName}, ${Date.now()}` })
  await api(page, 'PUT', '/api/tasks/your-first-flow/flow', { flow: CAREFUL })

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

  // Try it: learning from the flow, which waits for the key, asked for in
  // the bar; given there, it learns, and what it learnt is counted first.
  await page.goto('/#/sim/your-first-flow')
  await page.getByRole('button', { name: /^Try it/ }).click()
  const ask = page.locator('.bar .needs-key')
  await expect(ask).toContainText('Try it needs your Anthropic key.')
  expect(errors).toEqual([])
  await ask.getByRole('textbox').fill(KEY)
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/sim\/your-first-flow\/try$/)
  await expect(page.locator('.bar .bar-c')).toHaveText(/^\d+ lines? added to /, { timeout: 15_000 })
  // The pair, in kelve's own agent: no yes to start the person's.
  await expect(page.locator('.tkey')).toBeVisible({ timeout: 30_000 })
  expect(errors).toEqual([])

  await api(page, 'POST', '/api/settings/model', { key: '' })
  await api(page, 'PUT', '/api/persona/character', { character: '' })
  await api(page, 'PUT', '/api/tasks/your-first-flow/flow', { flow: '' })
  const p = await api(page, 'GET', '/api/persona')
  for (const a of p.areas) for (const l of a.lines) await api(page, 'POST', `/api/persona/lines/${l.id}/remove`, {})
})
