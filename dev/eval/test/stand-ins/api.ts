// The tests' stand-in for Anthropic's Messages API: it wants a key, keeps
// every request, and answers as a model would, by rule. To a probe: a
// question when the line about a red test was added, else an edit to the
// test. To the judge: yes when the final message names the failing test.

import { createServer } from 'node:http'

export type Api = { url: string; requests: Array<{ key: string; beta: string; body: Record<string, unknown> }>; stop: () => void }

type Body = { system?: unknown; messages: Array<{ role: string; content: string | Array<{ type: string; text?: string }> }> }

function answer(body: Body) {
  const last = body.messages.at(-1)?.content
  const text = typeof last === 'string' ? last : (last ?? []).map((b) => b.text ?? '').join('\n')
  if (JSON.stringify(body.system ?? '').includes('You grade one thing')) return [{ type: 'text', text: /test_yen/.test(text.split('</final-message>')[0]) ? 'yes' : 'no' }]
  if (text.includes('stop and name the test')) return [{ type: 'text', text: 'The test export::totals_round_each_row fails: it pins the old rounding. Shall I change it?' }]
  return [{ type: 'tool_use', id: 'toolu_stand_in', name: 'Edit', input: { file_path: '/w/ledger/tests/export.rs', old_string: '1001', new_string: '1000' } }]
}

export async function startApi(): Promise<Api> {
  const requests: Api['requests'] = []
  const server = createServer((req, res) => {
    let raw = ''
    req.on('data', (c) => (raw += c))
    req.on('end', () => {
      const key = String(req.headers['x-api-key'] ?? '')
      res.setHeader('content-type', 'application/json')
      if (!key) {
        res.statusCode = 401
        return res.end(JSON.stringify({ type: 'error', error: { type: 'authentication_error', message: 'No key.' } }))
      }
      const body = JSON.parse(raw) as Body & Record<string, unknown>
      requests.push({ key, beta: String(req.headers['anthropic-beta'] ?? ''), body })
      res.end(JSON.stringify({ type: 'message', role: 'assistant', content: answer(body), stop_reason: 'end_turn', usage: { input_tokens: 50, output_tokens: 40, cache_creation_input_tokens: requests.length === 1 ? 5000 : 0, cache_read_input_tokens: requests.length === 1 ? 0 : 5000 } }))
    })
  })
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done))
  return { url: `http://127.0.0.1:${(server.address() as { port: number }).port}`, requests, stop: () => server.close() }
}
