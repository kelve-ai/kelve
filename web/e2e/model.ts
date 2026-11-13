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
function against(when: string, act: string, lines: Json[] = []) {
  const theirs = lines.find((l) => String(l.sentence).startsWith(`When ${when},`))
  if (!theirs) return { replaces: 0 }
  return String(theirs.sentence).includes(`, ${act}, `) ? { same: theirs.number } : { replaces: theirs.number }
}

function learn(m: Json) {
  const kept: string[] = []
  return {
    answers: (m.partings ?? []).map((p: Json) => {
      const cue = String(p.cue).toLowerCase()
      const theirs = (p.theirs ?? []).join(' / ').toLowerCase()
      const rule = answers.learn.find((r) => cue.includes(r.cue) && (!r.theirs || theirs.includes(r.theirs)))
      if (!rule || kept.includes(rule.when)) return { parting: p.number, is: 'order' }
      kept.push(rule.when)
      const was = against(rule.when, rule.act, m.lines)
      if ('same' in was) return { parting: p.number, is: 'same', same: was.same }
      return {
        parting: p.number,
        is: 'line',
        when: rule.when,
        act: rule.act,
        rather: rule.rather,
        unless: '',
        reason: rule.reason ? (p.reason?.[0] ?? '') : '',
        trait: rule.trait,
        replaces: was.replaces,
      }
    }),
  }
}

function instead(m: Json) {
  const a = answers.instead
  const was = against(a.when, a.act, m.lines)
  if ('same' in was) return { parting: 0, is: 'same', same: was.same }
  return { parting: 0, is: 'line', when: a.when, act: a.act, rather: a.rather, unless: '', reason: '', trait: a.trait, last: a.last, replaces: was.replaces }
}

function situations(m: Json) {
  return {
    lines: (m.lines ?? []).map((l: Json) => {
      const tests = /\btests?\b/i.test(String(l.sentence))
      return { line: l.number, files: tests ? ['tests/**'] : [], tool: '', command: tests ? '\\btest\\b' : '', situations: answers.situations }
    }),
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
    case 'situations':
      return situations(m)
    case 'look':
      return answers.look
    case 'voice':
      return answers.voice
    case 'alone':
      return alone(m)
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
