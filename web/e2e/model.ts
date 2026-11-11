// The tests' stand-in for kelve's own model: both providers' endpoints,
// Anthropic's Messages API and OpenAI's Responses API, answered at once with
// a canned answer in the shape each kind of job asks for, so no test ever
// reaches a real provider or spends anything. kelve reaches it through
// KELVE_MODEL_URL.
//
// A job's kind is on its material's fence, `<material kind="explain@2">`. To
// answer a new kind, add its name (without the version) to ANSWERS with the
// answer it should get, or a function that makes it from the job's
// material, as finding decisions must cite the events it was given. A key
// with `wrong` in it is turned away, as a provider turns away a key it
// doesn't know.

import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'

type Material = Record<string, unknown>

/** What the stand-in answers each kind of job with, by its name: an answer, or one made from the job's material. */
export const ANSWERS: Record<string, unknown | ((material: Material) => unknown)> = {
  explain: { explanation: 'It waits longer after each failed try, so a busy server has room to recover.' },
  // The decisions in each request it's given: a stage over its events, and
  // one decision citing its first, the first request's matched to the
  // account's first when there's an account (0 when it's not), as
  // `decisions@2` asks. A subagent's work is answered the same way.
  decisions: (m: Material) => ({
    requests: ((m.requests as Array<{ request: number; events: string }>) ?? []).map((r, i) => {
      const events = r.events
        .split('\n')
        .map((l) => /^\[(\d+)\]/.exec(l)?.[1])
        .filter((n): n is string => n !== undefined)
        .map(Number)
      const [first, last] = [events[0] ?? 1, events[events.length - 1] ?? 1]
      const account = typeof m.account === 'string' && i === 0
      return {
        request: r.request,
        stages: [{ kind: 'looked', summary: 'Read the code the request is about', from: first, to: last }],
        decisions: [{
          chose: 'Built it on the server',
          over: ['Built it in the browser'],
          why: account ? 'The list is paged.' : '',
          whySource: account ? 'account' : 'none',
          whyEvents: [],
          kind: 'approach',
          whose: 'own',
          events: [first],
          seen: [],
          followed: { events: [], lines: [] },
          account: account ? 1 : 0,
          claims: [],
        }],
      }
    }),
  }),
  // A stand-in's records: as many as asked, each about as long as its
  // lengths say, for the kind of work given.
  stand_in: (m: Material) => {
    const text = (n: number) => 'They name each function for what it returns and keep it short. '.repeat(20).slice(0, n).trimEnd()
    return {
      records: ((m.lengths as Array<{ rule: number; why: number }>) ?? []).map((l) => ({
        rule: text(l.rule),
        why: text(l.why),
        situations: ['Adding a filter to a list page.'],
      })),
    }
  },
  // A comparison's decisions grouped by what they chose, word for word: each
  // decision its own way, those that chose alike together.
  pair: (m: Material) => {
    const ways = new Map<string, string[]>()
    for (const line of String(m.decisions ?? '').split('\n')) {
      const found = /^- (r\d+d\d+) \([a-z_]+\): (.*)$/.exec(line)
      if (!found) continue
      const chose = found[2].trim()
      ways.set(chose, [...(ways.get(chose) ?? []), found[1]])
    }
    return { groups: [...ways.entries()].map(([chose, ids]) => ({ about: chose.slice(0, 80), ways: [ids] })) }
  },
  // A question about each decision in the log the person hasn't corrected,
  // three at most.
  questions_from_log: (m: Material) => {
    const found: Array<{ n: number; corrected: boolean }> = []
    for (const line of String(m.log ?? '').split('\n')) {
      const n = /^\s*Decision (\d+):/.exec(line)?.[1]
      if (n) found.push({ n: Number(n), corrected: false })
      else if (line.includes('The person corrected it') && found.length) found[found.length - 1].corrected = true
    }
    return {
      questions: found
        .filter((d) => !d.corrected)
        .slice(0, 3)
        .map((d) => ({ decision: d.n, question: 'Would you have built it on the server too?', worth: 'either_way' })),
    }
  },
  // One rule with nothing specific in it, no triggers and no check, so
  // kelve's guard passes it whatever the answer was.
  expand: {
    lines: [
      {
        rule: 'Ask before adding a dependency, and say what it saves.',
        why: '',
        example: '',
        when: 'When your agent is about to add a dependency.',
        group: 'When to ask',
        triggers: { files: [] },
        situations: ['Add a library for this', 'Pull in a package to do it', 'Use a crate for that'],
        // No pattern in the work shows it: no check.
        check: null,
      },
    ],
  },
}

/** The kind on a job's fence: `explain`, from `<material kind="explain@2">`. */
function kindOf(text: string): string {
  return /<material kind="([^"@]+)/.exec(text)?.[1] ?? ''
}

/** The answer to the job a message holds: its kind's, made from its material when that's how it's answered. */
function answerTo(text: string): unknown {
  const answer = ANSWERS[kindOf(text)] ?? {}
  if (typeof answer !== 'function') return answer
  const [from, to] = [text.indexOf('{'), text.lastIndexOf('}')]
  let material: Material = {}
  try {
    material = JSON.parse(text.slice(from, to + 1))
  } catch {
    // Not a job's material: answered from nothing.
  }
  return answer(material)
}

function send(res: ServerResponse, status: number, body: unknown) {
  res.writeHead(status, { 'content-type': 'application/json' })
  res.end(JSON.stringify(body))
}

function read(req: IncomingMessage): Promise<string> {
  return new Promise((done) => {
    let text = ''
    req.on('data', (c: Buffer) => (text += c.toString()))
    req.on('end', () => done(text))
  })
}

async function answer(req: IncomingMessage, res: ServerResponse) {
  const key = String(req.headers['x-api-key'] ?? req.headers.authorization ?? '')
  if (!key || key.includes('wrong')) return send(res, 401, { type: 'error', error: { type: 'authentication_error', message: 'invalid key' } })
  const path = new URL(req.url ?? '/', 'http://stand-in').pathname
  if (req.method === 'GET' && path.startsWith('/v1/models/')) return send(res, 200, { id: path.slice('/v1/models/'.length), type: 'model' })
  let body: { model?: string; messages?: Array<{ content: string }>; input?: Array<{ content: string }> } = {}
  try {
    body = JSON.parse(await read(req))
  } catch {
    return send(res, 400, { type: 'error', error: { type: 'invalid_request_error', message: 'not JSON' } })
  }
  if (path === '/v1/messages') {
    const text = JSON.stringify(answerTo(body.messages?.[0]?.content ?? ''))
    return send(res, 200, {
      model: body.model,
      stop_reason: 'end_turn',
      content: [{ type: 'thinking', thinking: '' }, { type: 'text', text }],
      usage: { input_tokens: 120, cache_read_input_tokens: 0, cache_creation_input_tokens: 0, output_tokens: 40 },
    })
  }
  if (path === '/v1/responses') {
    const text = JSON.stringify(answerTo(body.input?.[0]?.content ?? ''))
    return send(res, 200, {
      model: body.model,
      status: 'completed',
      output: [{ type: 'message', content: [{ type: 'output_text', text }] }],
      usage: { input_tokens: 120, input_tokens_details: { cached_tokens: 0 }, output_tokens: 40 },
    })
  }
  return send(res, 404, { type: 'error', error: { type: 'not_found_error', message: path } })
}

/** The stand-in model, on its own port: where it is, and how to stop it. */
export async function startModel(port: number) {
  const server = createServer((req, res) => void answer(req, res))
  await new Promise<void>((done, fail) => {
    server.once('error', fail)
    server.listen(port, '127.0.0.1', () => done())
  })
  return { url: `http://127.0.0.1:${port}`, stop: () => server.close() }
}
