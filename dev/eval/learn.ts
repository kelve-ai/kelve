// Learning, for real: a person's flows written into a kelve of the eval's
// own, as the person would through its API, each run to its end, and kelve's
// real jobs run on its model: `learn` and `situations` after each run, then
// `look` and `voice` from their "Who is Dot?" file. What kelve kept is
// written out, line by line, with the person's words each came from, and as
// a persona the replay, probes and runs can load.
//
//   bun dev/eval/learn.ts --flows <folder> --as <name> [--model claude-opus-5-5]
//                         [--model-url http://127.0.0.1:4720/t/learn-<name>] [--dry]
//
// The folder holds a flow for each task, named by the task (`a-late-fee.flow`),
// and `who-is-dot.flow`, run in the order of the areas. --dry runs each flow
// and says how it ended, with no model. kelve's model is reached at
// --model-url, the meter (meter.ts) unless it says otherwise, so the key is
// never kept in kelve's store: a stand-in key is. The kelve and its store go
// once it's done; what it kept is in .sandbox/eval/learn/<name>/.

import { spawn } from 'node:child_process'
import { chmodSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { Database } from 'bun:sqlite'
import { args, fail, folder, help, home, kelveBin, main, say, text, uuid, yes } from './lib/cli'
import { fromStore } from './lib/persona'

/** A kelve of its own on `port`, signed in as the person: a fetch for its API, and how to stop it. */
async function start(port: number, modelUrl: string) {
  const dir = mkdtempSync(join(tmpdir(), 'kelve-learn-'))
  const links = join(dir, 'links.txt')
  const browser = join(dir, 'browser')
  writeFileSync(browser, `#!/bin/sh\necho "$1" >> '${links}'\n`)
  chmodSync(browser, 0o755)
  const base = `http://localhost:${port}`
  const server = spawn(kelveBin(), ['serve'], {
    env: {
      PATH: process.env.PATH ?? '',
      HOME: process.env.HOME ?? '',
      KELVE_URL: base,
      KELVE_BIND: `127.0.0.1:${port}`,
      KELVE_DATA: join(dir, 'data'),
      KELVE_SECRET_FILE: join(dir, 'secret'),
      KELVE_BROWSER: browser,
      KELVE_MODEL_URL: modelUrl,
      KELVE_CLAUDE_DIR: join(dir, 'claude'),
      KELVE_AGENTS_HOME: join(dir, 'home'),
      KELVE_UPDATES: 'off',
      NO_COLOR: '1',
      RUST_LOG: 'info,tower_http=warn,sqlx=warn',
    },
    stdio: ['ignore', 'ignore', 'ignore'],
  })
  const stop = () => {
    server.kill()
    rmSync(dir, { recursive: true, force: true })
  }
  for (let i = 0; i < 80; i++) {
    try {
      if ((await fetch(`${base}/healthz`)).ok) break
    } catch {
      // Not listening yet.
    }
    await new Promise((done) => setTimeout(done, 250))
  }
  const secret = readFileSync(join(dir, 'secret'), 'utf8').trim()
  await fetch(`${base}/api/signin-link`, { method: 'POST', headers: { authorization: `Bearer ${secret}`, 'content-type': 'application/json' }, body: '{"to":"home"}' })
  let link = ''
  for (let i = 0; i < 40 && !link; i++) {
    if (existsSync(links)) link = readFileSync(links, 'utf8').trim().split('\n').at(-1) ?? ''
    if (!link) await new Promise((done) => setTimeout(done, 100))
  }
  if (!link) {
    stop()
    fail('kelve didn’t open a sign-in link.')
  }
  const signed = await fetch(link, { redirect: 'manual' })
  const cookie = (signed.headers.get('set-cookie') ?? '').split(';')[0]
  const api = async <T>(method: string, path: string, body?: unknown): Promise<T> => {
    const res = await fetch(`${base}/api${path}`, {
      method,
      headers: { cookie, 'content-type': 'application/json', origin: base, 'sec-fetch-site': 'same-origin' },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
    const got = await res.text()
    if (!res.ok) throw new Error(`${method} ${path}: ${res.status} ${got.slice(0, 300)}`)
    return (got ? JSON.parse(got) : undefined) as T
  }
  return { api, stop, store: join(dir, 'data', 'kelve.db') }
}

type RunView = { run: { done: boolean; stop?: { happening: string; head: string } | null; ending?: { line: string } | null; met: string[] } }

if (import.meta.main)
  await main(async () => {
    const a = args()
    if (a.flags.has('help')) help(import.meta.filename)
    const flows = text(a, 'flows')
    const name = text(a, 'as')
    const dry = yes(a, 'dry')
    const model = text(a, 'model', 'claude-opus-5-5')
    const modelUrl = text(a, 'model-url', `http://127.0.0.1:4720/t/learn-${name}`)
    const out = folder(home(), 'learn', name)
    const { api, stop, store } = await start(4800 + Math.floor(Math.random() * 100), dry ? 'http://127.0.0.1:9' : modelUrl)
    try {
      await api('POST', '/toured')
      if (!dry) await api('POST', '/settings/model', { provider: 'anthropic', model, key: `sk-ant-api03-eval-stand-in-${uuid()}` })
      const areas = await api<Array<{ themes: Array<{ tasks: Array<{ id: string }> }> }>>('GET', '/areas')
      const order = areas.flatMap((x) => x.themes.flatMap((t) => t.tasks.map((k) => k.id)))
      const files = readdirSync(flows).filter((f) => f.endsWith('.flow')).map((f) => basename(f, '.flow'))
      const tasks = order.filter((id) => files.includes(id) && id !== 'who-is-dot')
      const learnt: Record<string, unknown> = {}
      for (const id of tasks) {
        const flow = readFileSync(join(flows, `${id}.flow`), 'utf8')
        const ran = await api<RunView>('POST', `/tasks/${id}/run`, { flow, left: [] })
        const r = ran.run
        say(`${id}: ${r.done && !r.stop ? `ended: ${r.ending?.line ?? ''}` : `stopped at ${r.stop?.happening ?? '?'} (${r.stop?.head ?? ''})`}; met ${r.met.join(', ') || 'nothing'}`)
        if (dry || !r.done || r.stop) continue
        const started = Date.now()
        learnt[id] = await api('POST', `/tasks/${id}/learn`)
        say(`  learnt in ${Math.round((Date.now() - started) / 1000)}s: ${JSON.stringify(learnt[id]).slice(0, 300)}`)
      }
      if (files.includes('who-is-dot')) {
        await api('PUT', '/tasks/who-is-dot/flow', { flow: readFileSync(join(flows, 'who-is-dot.flow'), 'utf8') })
        if (!dry) {
          const dot = readFileSync(join(flows, 'who-is-dot.flow'), 'utf8')
          const description = /^\s*looks?:\s*(.+)$/im.exec(dot)?.[1] ?? 'a small round robot with one antenna'
          learnt.look = await api('POST', '/persona/look', { description })
          learnt.episode = await api('GET', '/episodes/the-same-table')
        }
      }
      if (dry) return
      // Let the situations, tried as each learn ends, land.
      await new Promise((done) => setTimeout(done, 1000))
      writeFileSync(join(out, 'learnt.json'), JSON.stringify(learnt, null, 1))
      // Every line, whatever its state, with where it came from, to judge; and the active ones as a persona.
      const db = new Database(store, { readonly: true })
      writeFileSync(join(out, 'lines.json'), JSON.stringify(db.query('select * from lines order by id').all(), null, 1))
      writeFileSync(join(out, 'character.json'), JSON.stringify(db.query('select * from persona').all(), null, 1))
      db.close()
      writeFileSync(join(folder(home(), 'personas'), `${name}.json`), `${JSON.stringify(fromStore(store, name), null, 1)}\n`)
      say(`Kept in ${out}, and as the persona ${name}.`)
    } finally {
      stop()
    }
  })
