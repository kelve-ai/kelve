// The world the end-to-end tests run in, as the stack seeded it; signing a
// browser in the way `kelve open` does; and the person's agent, standing in.

import { readFileSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'
import { agent, type Agent } from './agent'

export interface World {
  base: string
  /** The secret kelve shares with its command line, and `kelve mcp`. */
  secretFile: string
  kelve: string
  /** Where kelve writes what it says, as its person sees it where `kelve serve` runs. */
  logFile: string
  /** Every sign-in link kelve opened the browser with, a line each: the tests' browser keeps them. */
  linksFile: string
  /** The stand-in for kelve's own model, both providers' (model.ts). */
  model: string
  /** The tests' own Claude Code folder, where kelve's hook goes. */
  claudeDir: string
  /** Where this kelve keeps its store. */
  dataDir: string
}

export const WORLD_FILE = new URL('./.world.json', import.meta.url)

export function world(): World {
  return JSON.parse(readFileSync(WORLD_FILE, 'utf8')) as World
}

export function secret(w: Pick<World, 'secretFile'> = world()): string {
  return readFileSync(w.secretFile, 'utf8').trim()
}

/** The person's agent, standing in, for the tests' kelve, or another. */
export function me(w: Pick<World, 'base' | 'secretFile'> = world()): Agent {
  return agent(w.base, secret(w))
}

/** Every sign-in link kelve has opened the browser with, oldest first. */
function opened(linksFile: string): string[] {
  try {
    return readFileSync(linksFile, 'utf8').split('\n').filter(Boolean)
  } catch {
    return []
  }
}

/**
 * A one-time link that signs a browser in, as `kelve open` asks for one.
 * kelve never hands it back: it opens the person's browser with it, here
 * the tests' own, which keeps it. They run one at a time, so the newest
 * link is theirs.
 */
export async function link(w: Pick<World, 'base' | 'secretFile' | 'linksFile'> = world(), to: 'home' | 'log' = 'home'): Promise<string> {
  const before = opened(w.linksFile).length
  const res = await fetch(`${w.base}/api/signin-link`, { method: 'POST', headers: { authorization: `Bearer ${secret(w)}`, 'content-type': 'application/json' }, body: JSON.stringify({ to }) })
  if (!res.ok) throw new Error(`kelve wouldn't do it: ${await res.text()}`)
  const said = (await res.json()) as Record<string, unknown>
  if ('url' in said) throw new Error('kelve told its command line more than whether a browser opened')
  const until = Date.now() + 5_000
  while (Date.now() < until) {
    const links = opened(w.linksFile)
    if (links.length > before) return links[links.length - 1]
    await new Promise((done) => setTimeout(done, 50))
  }
  throw new Error(`kelve didn’t open the browser with a sign-in link: see ${w.linksFile}`)
}

/** Signs the page's browser in. */
export async function signIn(page: Page, w?: Pick<World, 'base' | 'secretFile' | 'linksFile'>) {
  await page.goto(await link(w))
}

/** Signs the page's browser in, with the tour already seen, so kelve opens at home rather than arriving. */
export async function signInHome(page: Page, w?: Pick<World, 'base' | 'secretFile' | 'linksFile'>) {
  await signIn(page, w)
  expect((await page.request.post('/api/toured')).ok()).toBe(true)
  await page.goto('/#/')
  await page.reload()
}
