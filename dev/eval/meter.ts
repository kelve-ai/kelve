// The meter: one local address every paid call of the eval goes through,
// kelve's own model, the probes, the judge and headless Claude Code alike.
// It holds the API key, from its own environment only, and puts it on each
// request as it passes, so the key reaches no store, file or other process;
// it keeps what each call cost, from the usage the API gave back, in one
// ledger; and it turns calls away once the ledger reaches the cap.
//
//   ANTHROPIC_API_KEY=… bun dev/eval/meter.ts serve --cap 140 [--port 4720] [--keep <who>]
//   bun dev/eval/meter.ts total [--by who|model]
//
// Point a caller at http://127.0.0.1:<port>/t/<who>, where <who> names it in
// the ledger: KELVE_MODEL_URL for kelve, EVAL_API_URL for the probes and the
// judge, ANTHROPIC_BASE_URL for Claude Code (with any key: the meter's
// replaces it). A call that comes on a sign-in token is turned away; nothing
// else about a request is changed. The ledger is `.sandbox/eval/spend.jsonl`.
// --keep keeps the whole of each paid call from callers whose name starts
// with it, in `.sandbox/eval/calls/`: only for made-up material, such as
// kelve's own jobs on the sandbox's tasks, never a recorded session.

import { appendFileSync, existsSync, writeFileSync } from 'node:fs'
import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'
import { join } from 'node:path'
import { apiKey } from './lib/api'
import { args, count, folder, help, home, jsonl, main, say, text } from './lib/cli'
import { cost, dollars, PRICES, type Usage } from './lib/spend'

/** One call, as the ledger keeps it: never what was sent or said. */
export type Spent = { at: string; who: string; model: string; status: number; usage: Usage; usd: number }

const ledger = () => join(folder(home()), 'spend.jsonl')

/** Everything spent so far, from the ledger. */
export const spent = (): Spent[] => (existsSync(ledger()) ? jsonl<Spent>(ledger()) : [])
export const total = (rows = spent()) => rows.reduce((s, r) => s + r.usd, 0)

const upstream = () => process.env.METER_UPSTREAM ?? 'https://api.anthropic.com'

/** The usage in a streamed answer: the start's, then each delta's counts on top. */
export function streamed(sse: string): { model: string; usage: Usage } {
  let model = ''
  let usage: Usage = {}
  for (const line of sse.split('\n')) {
    if (!line.startsWith('data:')) continue
    try {
      const e = JSON.parse(line.slice(5)) as { type?: string; message?: { model?: string; usage?: Usage }; usage?: Usage }
      if (e.type === 'message_start' && e.message) {
        model = e.message.model ?? model
        usage = { ...e.message.usage }
      } else if (e.type === 'message_delta' && e.usage) usage = { ...usage, ...Object.fromEntries(Object.entries(e.usage).filter(([, v]) => v != null)) }
    } catch {
      // A line split across chunks is read whole at the end; anything else isn't usage.
    }
  }
  return { model, usage }
}

async function pass(req: IncomingMessage, res: ServerResponse, key: string, cap: number, keep?: string) {
  const m = /^\/t\/([\w.-]+)(\/.*)$/.exec(req.url ?? '')
  const [who, path] = m ? [m[1], m[2]] : ['unnamed', req.url ?? '/']
  const chunks: Buffer[] = []
  for await (const c of req) chunks.push(c as Buffer)
  const body = Buffer.concat(chunks)
  const paid = req.method === 'POST' && /^\/v1\/messages(\?|$)/.test(path)
  // A caller on a sign-in (a bearer token, or the beta that goes with one) is turned away, never
  // passed on with the key in its place: only calls made on an API key go through, unaltered but
  // for the key itself.
  if (req.headers.authorization || /oauth/i.test(String(req.headers['anthropic-beta'] ?? ''))) {
    res.writeHead(401, { 'content-type': 'application/json' })
    res.end(JSON.stringify({ type: 'error', error: { type: 'authentication_error', message: 'The meter passes only calls made on an API key, never a sign-in.' } }))
    say(`Turned away a call from ${who}: it came on a sign-in.`)
    return
  }
  if (paid && total() >= cap) {
    res.writeHead(400, { 'content-type': 'application/json' })
    res.end(JSON.stringify({ type: 'error', error: { type: 'invalid_request_error', message: `The eval's spend reached its cap of ${dollars(cap)}.` } }))
    say(`Turned away a call from ${who}: the cap of ${dollars(cap)} is reached.`)
    return
  }
  const headers: Record<string, string> = {}
  for (const [k, v] of Object.entries(req.headers)) {
    if (v === undefined || ['host', 'authorization', 'x-api-key', 'content-length', 'accept-encoding', 'connection'].includes(k)) continue
    headers[k] = Array.isArray(v) ? v.join(', ') : v
  }
  headers['x-api-key'] = key
  headers['accept-encoding'] = 'identity'
  const got = await fetch(`${upstream()}${path}`, { method: req.method, headers, body: req.method === 'GET' || req.method === 'HEAD' ? undefined : body })
  const out: Record<string, string> = {}
  got.headers.forEach((v, k) => {
    if (!['content-encoding', 'content-length', 'transfer-encoding', 'connection'].includes(k)) out[k] = v
  })
  res.writeHead(got.status, out)
  let kept = ''
  if (got.body) {
    const dec = new TextDecoder()
    for await (const c of got.body as unknown as AsyncIterable<Uint8Array>) {
      res.write(c)
      if (paid) kept += dec.decode(c, { stream: true })
    }
  }
  res.end()
  if (!paid) return
  let model = ''
  let usage: Usage = {}
  if ((got.headers.get('content-type') ?? '').includes('event-stream')) ({ model, usage } = streamed(kept))
  else {
    try {
      const v = JSON.parse(kept) as { model?: string; usage?: Usage }
      model = v.model ?? ''
      usage = v.usage ?? {}
    } catch {
      // An error's body: nothing was spent.
    }
  }
  if (!model) {
    try {
      model = (JSON.parse(body.toString('utf8')) as { model?: string }).model ?? ''
    } catch {
      model = 'unknown'
    }
  }
  // A model with no price here is counted at the dearest there is, so the cap holds.
  const usd = !Object.keys(usage).length ? 0 : PRICES[model] ? cost(model, usage) : cost('claude-fable-5-2', usage)
  const at = new Date().toISOString()
  appendFileSync(ledger(), `${JSON.stringify({ at, who, model, status: got.status, usage, usd } satisfies Spent)}\n`)
  if (keep && who.startsWith(keep)) writeFileSync(join(folder(home(), 'calls'), `${at.replaceAll(':', '-')}-${who}.json`), JSON.stringify({ who, status: got.status, headers: { ...headers, 'x-api-key': undefined }, sent: JSON.parse(body.toString('utf8')), got: kept }, null, 1))
}

if (import.meta.main)
  await main(async () => {
    const a = args()
    const [command] = a.words
    if (command === 'serve') {
      const key = apiKey()
      const cap = count(a, 'cap', 140)
      const port = count(a, 'port', 4720)
      const keep = a.flags.get('keep')
      createServer((req, res) => {
        pass(req, res, key, cap, typeof keep === 'string' ? keep : undefined).catch((e: unknown) => {
          say(`A call failed in the meter: ${e instanceof Error ? e.message : String(e)}`)
          if (!res.headersSent) res.writeHead(502)
          res.end()
        })
      }).listen(port, '127.0.0.1', () => say(`The meter is on http://127.0.0.1:${port}, with ${dollars(total())} spent of ${dollars(cap)}.`))
      return
    }
    if (command === 'total') {
      const rows = spent()
      const by = text(a, 'by', 'who') as 'who' | 'model'
      const groups = new Map<string, { n: number; usd: number }>()
      for (const r of rows) {
        const g = groups.get(r[by]) ?? { n: 0, usd: 0 }
        g.n++
        g.usd += r.usd
        groups.set(r[by], g)
      }
      for (const [k, g] of [...groups].sort((x, y) => y[1].usd - x[1].usd)) say(`${k.padEnd(28)} ${String(g.n).padStart(5)} calls  ${dollars(g.usd)}`)
      say(`${'In all'.padEnd(28)} ${String(rows.length).padStart(5)} calls  ${dollars(total(rows))}`)
      return
    }
    help(import.meta.filename, command)
  })
