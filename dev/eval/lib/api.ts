// Anthropic's Messages API, on an API key and never on Claude Code's own
// sign-in: carrying that outside Claude Code is what its terms bar. Raw
// HTTP rather than the SDK, because the probe replays a request Claude Code
// recorded exactly as it went over the wire, and the judge's one question
// needs nothing more; the eval keeps to no packages of its own.
//
// And rebuilding a request from Claude Code's session file: its system and
// tools (`api-request-shape`), its parameters (`api-request`), and its
// messages (`api-request-blob`), each request keeping the first `keep`
// messages of the one before and adding `tail`. That reading of the records
// is checked against each request's own digest before it's trusted.

import { fail, hash } from './cli'
import { records, type Rec } from './sessions'
import type { Usage } from './spend'

/** The key, from ANTHROPIC_API_KEY: never a sign-in token. Through the meter (EVAL_API_URL), the meter puts it on, and none is needed here. */
export function apiKey(): string {
  const key = process.env.ANTHROPIC_API_KEY ?? (process.env.EVAL_API_URL ? 'meter' : '')
  if (!key) fail('This needs an API key in ANTHROPIC_API_KEY. It never uses Claude Code’s own sign-in.')
  if (key.startsWith('sk-ant-oat')) fail('ANTHROPIC_API_KEY holds a sign-in token, not an API key. Use an API key from the Console.')
  return key
}

const base = () => process.env.EVAL_API_URL ?? 'https://api.anthropic.com'

export type Content = { type: string; text?: string; name?: string; input?: Record<string, unknown>; id?: string; [k: string]: unknown }
export type Message = { role: 'user' | 'assistant' | 'system'; content: string | Content[] }
export type Body = Record<string, unknown> & { model: string; messages: Message[] }
export type Answer = { content: Content[]; usage: Usage; stop_reason?: string }

/** One request, tried again after a wait when the API is busy. */
export async function send(body: Body, betas: string[] = []): Promise<Answer> {
  const headers: Record<string, string> = { 'x-api-key': apiKey(), 'anthropic-version': '2023-06-01', 'content-type': 'application/json' }
  const beta = betas.filter((b) => !/oauth|claude-code/i.test(b))
  if (beta.length) headers['anthropic-beta'] = beta.join(',')
  for (let tries = 0; ; tries++) {
    const res = await fetch(`${base()}/v1/messages`, { method: 'POST', headers, body: JSON.stringify(body) })
    if (res.ok) return (await res.json()) as Answer
    if ((res.status === 429 || res.status >= 500) && tries < 3) {
      await new Promise((done) => setTimeout(done, 2000 * 2 ** tries))
      continue
    }
    fail(`The API said no (${res.status}): ${(await res.text()).slice(0, 300)}`)
  }
}

// ---------------------------------------------------------- the rebuild

type Shape = { shapeHash?: string; shape?: { system?: unknown; tools?: unknown } }
type Request = { shapeHash?: string; params?: Record<string, unknown>; keep?: number; tail?: string[]; requestDigest?: string }
type Attachment = { type?: string; content?: string[]; hookEvent?: string; toolUseID?: string; command?: string }
type Full = Rec & Shape & Request & { hash?: string; message?: Message; attachment?: Attachment; rendered?: Array<{ content?: string }> }

/** The body of a rebuilt request, in the order its digest is taken over. */
export const digest = (body: Body) => hash(JSON.stringify(body))

export type Rebuilt = {
  body: Body
  betas: string[]
  /** Whether the rebuild matched the digest Claude Code recorded for the request. */
  matches: boolean
  /** The request's place among the session's records, from 1. */
  at: number
  /** How Claude Code rendered a hook's added text in this session: the rendered words, the text inside them, and its event. */
  template?: { rendered: string; content: string; on: string }
  /** What kelve's hook added in the recording, as rendered, to take out. */
  kelves: string[]
}

/** The first request Claude Code made after the record numbered `after` (from 1), rebuilt; none if it kept no requests. */
export function rebuild(path: string, after: number): Rebuilt | undefined {
  const recs = records(path) as Full[]
  const shapes = new Map<string, Shape['shape']>()
  const blobs = new Map<string, Message>()
  const kelveCalls = new Set<string>()
  for (const r of recs) {
    if (r.type === 'api-request-shape' && r.shapeHash) shapes.set(r.shapeHash, r.shape)
    if (r.type === 'api-request-blob' && r.hash && r.message) blobs.set(r.hash, r.message)
    const a = r.attachment
    if (a?.type === 'hook_success' && /\bkelve\b.*\bmoment\b/.test(a.command ?? '')) kelveCalls.add(`${a.toolUseID}:${a.hookEvent}`)
  }
  const kelves: string[] = []
  let template: Rebuilt['template']
  for (const r of recs) {
    const a = r.attachment
    if (a?.type !== 'hook_additional_context') continue
    const rendered = r.rendered?.[0]?.content ?? ''
    if (!template && rendered && a.content?.[0] && rendered.includes(a.content[0])) template = { rendered, content: a.content[0], on: a.hookEvent ?? '' }
    if (kelveCalls.has(`${a.toolUseID}:${a.hookEvent}`)) kelves.push(...(r.rendered ?? []).map((x) => x.content ?? '').filter(Boolean))
  }
  let messages: Message[] = []
  for (let i = 0; i < recs.length; i++) {
    const r = recs[i]
    if (r.type !== 'api-request') continue
    messages = [...messages.slice(0, r.keep ?? 0), ...(r.tail ?? []).map((h) => blobs.get(h)).filter((m): m is Message => !!m)]
    if (i + 1 <= after) continue
    const p = r.params ?? {}
    const shape = shapes.get(r.shapeHash ?? '') ?? {}
    const body = { ...p, system: shape.system, tools: shape.tools, messages } as unknown as Body
    delete body.betas
    return { body, betas: (p.betas as string[] | undefined) ?? [], matches: !!r.requestDigest && digest(body) === r.requestDigest, at: i + 1, template, kelves }
  }
  return undefined
}

/** A hook's text as Claude Code renders it into the conversation: as this session rendered one, or as a system reminder. */
export function rendered(text: string, on: string, t?: Rebuilt['template']): string {
  return t ? t.rendered.replace(t.on, () => on).replace(t.content, () => text) : `<system-reminder>\n${on} hook additional context: ${text}\n</system-reminder>`
}

/**
 * The request with an arm's text added where the hook's would land: at the
 * end of the last message, the person's or a tool's result. Taken out
 * first: the recording's own thinking (bound to the account that made it),
 * whatever kelve's hook added in the recording, and the recording's cache
 * marks; the whole request is cached once instead, so every sample of an
 * arm reads one prefix.
 */
export function withText(r: Rebuilt, text: string, on: string): Body {
  const drop = new Set(r.kelves)
  const messages: Message[] = []
  for (const m of r.body.messages) {
    const content = (typeof m.content === 'string' ? [{ type: 'text', text: m.content }] : m.content)
      .filter((b) => b.type !== 'thinking' && b.type !== 'redacted_thinking' && !(b.type === 'text' && drop.has(b.text ?? '')))
      .map(({ cache_control: _, ...b }) => b as Content)
    if (!content.length) continue
    const last = messages.at(-1)
    if (last && last.role === m.role && Array.isArray(last.content)) last.content.push(...content)
    else messages.push({ role: m.role, content })
  }
  if (text) {
    const block = { type: 'text', text: rendered(text, on, r.template) }
    const last = messages.at(-1)
    if (last?.role === 'user' && Array.isArray(last.content)) last.content.push(block)
    else messages.push({ role: 'user', content: [block] })
  }
  return { ...r.body, messages, cache_control: { type: 'ephemeral' } }
}
