// The tests' stand-in for kelve's own model: both providers' endpoints,
// Anthropic's Messages API and OpenAI's Responses API, answered at once with
// a canned answer in the shape each kind of job asks for, so no test ever
// reaches a real provider or spends anything. kelve reaches it through
// KELVE_MODEL_URL.
//
// A job's kind is on its material's fence, `<material kind="explain@2">`. To
// answer a new kind, add its name (without the version) to ANSWERS with the
// answer it should get. A key with `wrong` in it is turned away, as a
// provider turns away a key it doesn't know.

import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'

/** What the stand-in answers each kind of job with, by its name. */
export const ANSWERS: Record<string, unknown> = {
  explain: { explanation: 'It waits longer after each failed try, so a busy server has room to recover.' },
  // One rule with nothing specific in it and no triggers, so kelve's guard
  // passes it whatever the answer was.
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
      },
    ],
  },
}

/** The kind on a job's fence: `explain`, from `<material kind="explain@2">`. */
function kindOf(text: string): string {
  return /<material kind="([^"@]+)/.exec(text)?.[1] ?? ''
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
    const text = JSON.stringify(ANSWERS[kindOf(body.messages?.[0]?.content ?? '')] ?? {})
    return send(res, 200, {
      model: body.model,
      stop_reason: 'end_turn',
      content: [{ type: 'thinking', thinking: '' }, { type: 'text', text }],
      usage: { input_tokens: 120, cache_read_input_tokens: 0, cache_creation_input_tokens: 0, output_tokens: 40 },
    })
  }
  if (path === '/v1/responses') {
    const text = JSON.stringify(ANSWERS[kindOf(body.input?.[0]?.content ?? '')] ?? {})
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
