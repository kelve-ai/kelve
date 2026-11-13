// What a step costs, said before anything is spent, and the one gate every
// paid step passes: nothing runs without --yes-spend. Prices are Anthropic's
// published ones per million tokens (cached 3 November 2026); a cache write
// costs a quarter more than input, and a read is the price given.

import { fail, say } from './cli'

export type Price = { input: number; output: number; read: number }

export const PRICES: Record<string, Price> = {
  'claude-fable-5-2': { input: 8, output: 40, read: 0.2 },
  'claude-opus-5-5': { input: 4, output: 20, read: 0.2 },
  'claude-opus-5': { input: 5, output: 25, read: 0.5 },
  'claude-sonnet-5-5': { input: 2, output: 10, read: 0.1 },
  'claude-haiku-5-5': { input: 0.1, output: 0.5, read: 0.01 },
}

export function price(model: string): Price {
  const p = PRICES[model]
  if (!p) fail(`There's no price for ${model} in dev/eval/lib/spend.ts, so its cost can't be said first. Use one of: ${Object.keys(PRICES).join(', ')}.`)
  return p
}

export type Usage = {
  input_tokens?: number
  output_tokens?: number
  cache_creation_input_tokens?: number
  cache_read_input_tokens?: number
  /** The cache written, by how long it's kept: an hour's costs twice the input price. */
  cache_creation?: { ephemeral_5m_input_tokens?: number; ephemeral_1h_input_tokens?: number }
}

/** Haiku 5.5's prompts past this many tokens cost five times as much. */
const HAIKU_LONG = 100_000

/** What a request cost, from the usage the API gave back. */
export function cost(model: string, u: Usage): number {
  let p = price(model)
  const prompt = (u.input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0)
  if (model === 'claude-haiku-5-5' && prompt > HAIKU_LONG) p = { input: p.input * 5, output: p.output * 5, read: p.read * 5 }
  const hour = u.cache_creation?.ephemeral_1h_input_tokens ?? 0
  const written = (u.cache_creation_input_tokens ?? 0) - hour
  return ((u.input_tokens ?? 0) * p.input + written * p.input * 1.25 + hour * p.input * 2 + (u.cache_read_input_tokens ?? 0) * p.read + (u.output_tokens ?? 0) * p.output) / 1e6
}

/** Requests on one shared prefix: the first writes the cache, the rest read it. */
export function onPrefix(model: string, prefixTokens: number, requests: number, outTokens: number): number {
  const p = price(model)
  return (prefixTokens * p.input * 1.25 + Math.max(0, requests - 1) * prefixTokens * p.read + requests * outTokens * p.output) / 1e6
}

export const dollars = (n: number) => (n < 0.995 ? `$${n.toFixed(2)}` : `$${n.toFixed(n < 10 ? 2 : 0)}`)

/** Says what a step will cost, and stops unless the person said yes to spending it. */
export function gate(yes: boolean, o: { what: string; low: number; high: number; most?: number; plan?: boolean }) {
  say(
    `${o.what}: about ${dollars(o.low)} to ${dollars(o.high)} at API prices${o.plan ? ', or the same share of your plan' : ''}.`,
    ...(o.most !== undefined ? [`The caps stop it at ${dollars(o.most)} at most.`] : []),
  )
  if (!yes) fail('Nothing was spent. To spend it, run the same command again with --yes-spend.')
}
