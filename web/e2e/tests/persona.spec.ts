// The persona, through kelve's API, with the stand-in model (model.ts): a
// new look needs the key for kelve's model, and kelve says so; given one,
// the look is drawn in its shape and kept.

import { expect, type Page, test } from '@playwright/test'
import { signIn } from '../world'

/** A request from the signed-in page: its status, and what it said. */
const post = (page: Page, path: string, body: unknown) =>
  page.evaluate(
    ([path, body]) =>
      fetch(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }).then(async (r) => ({ status: r.status, body: await r.json() })),
    [path, body] as const,
  )

test('a new look needs a key, and is drawn and kept once there is one', async ({ page }) => {
  await signIn(page)
  // Every browser shares one kelve: start with no key.
  await post(page, '/api/settings/model', { provider: 'anthropic', key: '' })
  const asked = await post(page, '/api/persona/look', { description: 'a small blue robot with round eyes' })
  expect(asked.status).toBe(428)
  expect(asked.body.needsKey).toBe(true)
  expect(asked.body.error).toContain('needs a key')

  await post(page, '/api/settings/model', { key: 'sk-ant-api03-e2e-key-0123456789abcdef' })
  const drawn = await post(page, '/api/persona/look', { description: 'a small blue robot with round eyes' })
  expect(drawn.status).toBe(200)
  expect(drawn.body.rows).toHaveLength(11)
  expect(drawn.body.colours).toHaveLength(3)

  const persona = await page.evaluate(() => fetch('/api/persona').then((r) => r.json()))
  expect(persona.name).toBe('Dot')
  expect(persona.look.eyeColumns).toEqual([3, 7])
  await post(page, '/api/settings/model', { key: '' })
})
