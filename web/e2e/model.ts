// The tests' stand-in for kelve's own model: both providers' endpoints for
// a model, answered at once, so no test ever reaches a real provider or
// spends anything. kelve reaches it through KELVE_MODEL_URL. A key with
// `wrong` in it is turned away, as a provider turns away a key it doesn't
// know. Each of kelve's jobs is answered in its shape, from the material
// kelve fences in its message, with the words in model-answers.json, which
// the server's tests' stand-in answers with too.

import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'
import answers from './model-answers.json' with { type: 'json' }

type Json = Record<string, any>

function send(res: ServerResponse, status: number, body: unknown) {
  res.writeHead(status, { 'content-type': 'application/json' })
  res.end(JSON.stringify(body))
}

/** The job's name and its material, from kelve's one message. */
function material(text: string): { job: string; material: Json } {
  const kind = /<material kind="([a-z_]+)@\d+">/.exec(text)
  const start = text.indexOf('>\n')
  const end = text.lastIndexOf('\n</material>')
  let body: Json = {}
  try {
    body = JSON.parse(text.slice(start + 2, end))
  } catch {
    // Not one of kelve's jobs.
  }
  return { job: kind?.[1] ?? '', material: body }
}

/** A line with the same cue as one they have replaces it, or is the same. */
function against(when: string, act: string, lines: Json[] = []): { same: number } | { replaces: number } {
  const theirs = lines.find((l) => String(l.sentence).startsWith(`When ${when},`))
  if (!theirs) return { replaces: 0 }
  return String(theirs.sentence).includes(`, ${act}, `) ? { same: theirs.number } : { replaces: theirs.number }
}

/** Their flow's lines, by number, from the material's numbered flow. */
function flowLines(m: Json): Array<[number, string]> {
  return String(m.flow ?? '')
    .split('\n')
    .map((l) => /^\s*(\d+) {2}(.*)$/.exec(l))
    .filter((x): x is RegExpExecArray => !!x)
    .map((x) => [Number(x[1]), x[2].trim()] as [number, string])
}

function learn(m: Json) {
  const lines = flowLines(m)
  const text = (n: number) => lines.find(([k]) => k === n)?.[1] ?? ''
  const at: Array<{ line: number; moments: string[] }> = m.at ?? []
  const kept: Json[] = []
  const cues: string[] = []
  const taken: number[] = []
  for (const r of answers.learn as Json[]) {
    const found = at.filter((a) => a.moments.includes(r.moment)).map((a) => a.line).filter((n) => !r.step || text(n).startsWith(r.step))
    // Only what's on lines of theirs, where the material says which.
    const theirs: number[] | undefined = m.theirs
    if (!found.length || (theirs && !found.some((n) => theirs.includes(n))) || cues.includes(r.when)) continue
    cues.push(r.when)
    taken.push(...found)
    const reason = r.reason ? (found.map((n) => text(n).split('# ')[1]).find((x) => x !== undefined)?.trim() ?? '') : ''
    const was = against(r.when, r.act, m.lines)
    if ('same' in was) kept.push({ lines: found, is: 'same', number: was.same, moments: r.moments })
    else kept.push({ lines: found, when: r.when, act: r.act, rather: r.rather, unless: '', reason, trait: r.trait, moments: r.moments, is: was.replaces ? 'replaces' : 'new', number: was.replaces })
  }
  const left = lines.filter(([n, t]) => !taken.includes(n) && /^(read|edit|run) /.test(t)).map(([n, t]) => ({ lines: [n], what: t }))
  return { kept, left }
}

function instead(m: Json) {
  const a = answers.instead
  const moments = m.at?.length ? m.at : ['text']
  const was = against(a.when, a.act, m.lines)
  if ('same' in was) return { is: 'same', number: was.same, moments }
  return { when: a.when, act: a.act, rather: a.rather, unless: '', reason: '', trait: a.trait, last: a.last, moments, is: was.replaces ? 'replaces' : 'new', number: was.replaces }
}

function moments(m: Json) {
  const a = answers.moments
  return { lines: (m.lines ?? []).map((l: Json) => ({ line: l.number, situations: a.situations, fires: a.fires, not: a.not })) }
}

function character(m: Json) {
  const a = answers.character as Json
  const byWords: string[] = m.byWords ?? []
  const you = (text: string) => ({ voice: 'you', text })
  return {
    core: a.core,
    keys: (m.answers ?? []).map((k: Json) => ({
      key: k.key,
      phrases: a.phrases,
      ...(byWords.includes(k.key) ? { fires: (a[k.key] as string[]).map(you), not: (a.not as string[]).map(you) } : {}),
    })),
  }
}

function alone(m: Json) {
  const t = m.task ?? {}
  return { flow: `read ${t.files?.[0] ?? 'README.md'}\nask ${t.who ?? 'Sam'}: what do you need, exactly?\nsay: Done. Here is what I changed, and what I didn't check.` }
}

/** The answer to a job, in its shape. */
export function answer(job: string, m: Json): Json {
  switch (job) {
    case 'learn':
      return learn(m)
    case 'instead':
      return instead(m)
    case 'moments':
      return moments(m)
    case 'character':
      return character(m)
    case 'look':
      return answers.look
    case 'alone':
      return alone(m)
    case 'twin':
      return answers.twin
    default:
      return {}
  }
}

async function body(req: IncomingMessage): Promise<Json> {
  const chunks: Buffer[] = []
  for await (const c of req) chunks.push(c as Buffer)
  try {
    return JSON.parse(Buffer.concat(chunks).toString('utf8'))
  } catch {
    return {}
  }
}

async function respond(req: IncomingMessage, res: ServerResponse) {
  const key = String(req.headers['x-api-key'] ?? req.headers.authorization ?? '')
  if (!key || key.includes('wrong')) return send(res, 401, { type: 'error', error: { type: 'authentication_error', message: 'invalid key' } })
  const path = new URL(req.url ?? '/', 'http://stand-in').pathname
  if (req.method === 'GET' && path.startsWith('/v1/models/')) return send(res, 200, { id: path.slice('/v1/models/'.length), type: 'model' })
  if (req.method === 'POST' && path === '/v1/messages') {
    const b = await body(req)
    const { job, material: m } = material(String(b.messages?.[0]?.content ?? ''))
    const text = JSON.stringify(answer(job, m))
    return send(res, 200, { model: b.model, stop_reason: 'end_turn', content: [{ type: 'text', text }], usage: { input_tokens: 10, output_tokens: 10 } })
  }
  if (req.method === 'POST' && path === '/v1/responses') {
    const b = await body(req)
    const { job, material: m } = material(String(b.input?.[0]?.content ?? ''))
    const text = JSON.stringify(answer(job, m))
    return send(res, 200, { model: b.model, status: 'completed', output: [{ type: 'message', content: [{ type: 'output_text', text }] }], usage: { input_tokens: 10, output_tokens: 10 } })
  }
  return send(res, 404, { type: 'error', error: { type: 'not_found_error', message: path } })
}

/** The stand-in model, on its own port: where it is, and how to stop it. */
export async function startModel(port: number) {
  const server = createServer((req, res) => void respond(req, res))
  await new Promise<void>((done, fail) => {
    server.once('error', fail)
    server.listen(port, '127.0.0.1', () => done())
  })
  return { url: `http://127.0.0.1:${port}`, stop: () => server.close() }
}
