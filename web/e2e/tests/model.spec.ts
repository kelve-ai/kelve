// kelve's model, in Settings: a key written in the page, kept sealed and
// shown masked, checked with the stand-in model (model.ts), and removed.

import { expect, test } from '@playwright/test'
import { signIn } from '../world'

test('a key for kelve’s model is kept, checked and removed, and never shown again', async ({ page }) => {
  await signIn(page)
  // Every browser shares one kelve: start with no key.
  await page.evaluate(() => fetch('/api/settings/model', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ provider: 'anthropic', key: '' }) }))
  await page.goto('/#/settings/model')
  const model = page.getByRole('region', { name: 'kelve’s model' })
  await expect(model.getByRole('group', { name: 'Whose model' }).getByRole('button', { name: 'Anthropic' })).toHaveAttribute('aria-pressed', 'true')
  await expect(model.getByRole('group', { name: 'Which model' }).getByRole('button', { name: 'Opus 5.5' })).toHaveAttribute('aria-pressed', 'true')

  // Not a key at all is turned away, saying what to do.
  const key = model.getByLabel('Your Anthropic API key')
  await key.fill('nonsense')
  await model.getByRole('button', { name: 'Keep it' }).click()
  await expect(model.getByRole('alert')).toContainText('That doesn’t look like an API key.')

  // A key the provider doesn't know is kept, and checking it says so.
  await key.fill('sk-ant-api03-wrong-e2e-key-0123456789')
  await expect(key).toHaveAttribute('type', 'text')
  await expect(key).toHaveValue(/^sk-ant-api03-•+$/)
  await model.getByRole('button', { name: 'Keep it' }).click()
  await expect(model.getByText('sk-ant-api03-••••••••')).toBeVisible()
  await model.getByRole('button', { name: 'Check it' }).click()
  await expect(model.getByRole('status')).toHaveText('Anthropic turned the key away. Check it, or paste a new one, in Settings.')

  // A key it knows: checking it works, with the model chosen.
  await model.getByRole('button', { name: 'Remove it' }).click()
  await model.getByLabel('Your Anthropic API key').fill('sk-ant-api03-e2e-key-0123456789abcdef')
  await model.getByRole('button', { name: 'Keep it' }).click()
  await model.getByRole('group', { name: 'Which model' }).getByRole('button', { name: 'Sonnet 5.5' }).click()
  await expect(model.getByRole('group', { name: 'Which model' }).getByRole('button', { name: 'Sonnet 5.5' })).toHaveAttribute('aria-pressed', 'true')
  await model.getByRole('button', { name: 'Check it' }).click()
  await expect(model.getByRole('status')).toHaveText('It works: Anthropic answered, and Sonnet 5.5 is yours to use.')

  // The key never comes back to the browser, only its kind's beginning.
  const view = await page.evaluate(() => fetch('/api/settings/model').then((r) => r.text()))
  expect(view).not.toContain('e2e-key')
  await page.reload()
  await expect(model.getByText('sk-ant-api03-••••••••')).toBeVisible()
  await expect(model).toContainText('Today, ')

  // Removed, it's gone, and the page asks for one again.
  await model.getByRole('button', { name: 'Remove it' }).click()
  await expect(model.getByLabel('Your Anthropic API key')).toBeVisible()
  await expect(model.getByText('sk-ant-api03-••••••••')).toHaveCount(0)
  await page.evaluate(() => fetch('/api/settings/model', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ model: 'claude-opus-5-5' }) }))
})
