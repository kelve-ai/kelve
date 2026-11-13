// A page for marking things blind, one at a time, by keyboard: each item's
// words, a question, and an answer per key, shown on its button. Answers
// are kept as they're given, so marking can stop and go on later; what the
// items were (which arm, whether kelve gave it) is said only at the end.
// Served on this computer only, while the command runs.

import { spawn } from 'node:child_process'
import { appendFileSync, existsSync } from 'node:fs'
import { createServer } from 'node:http'
import { jsonl, say } from './cli'

/** One thing to mark: a heading, its words in parts (each a short block), and a question. */
export type Item = { id: string; title: string; parts: Array<{ label: string; text: string }>; question: string }
export type Answer = { id: string; answer: string; at: number }
export type Choice = { key: string; answer: string; label: string }

export const RIGHT_WRONG: Choice[] = [
  { key: 'y', answer: 'yes', label: 'Yes' },
  { key: 'n', answer: 'no', label: 'No' },
  { key: 's', answer: 'unsure', label: 'Can’t tell' },
]

const PAGE = (title: string, items: Item[], done: Set<string>, choices: Choice[]) => `<!doctype html>
<html lang="en-GB"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title}</title>
<style>
:root { --page: #fbfaf7; --ink: #1d1c1a; --soft: #6b6862; --well: #f0eee8; --edge: #dcd8cf; color-scheme: light dark; }
@media (prefers-color-scheme: dark) { :root { --page: #171615; --ink: #ecebe7; --soft: #9a968e; --well: #22211f; --edge: #3a3835; } }
* { box-sizing: border-box; }
body { margin: 0; background: var(--page); color: var(--ink); font: 16px/1.5 system-ui, sans-serif; }
main { max-width: 760px; margin: 0 auto; padding: 32px 16px 120px; }
.top { display: flex; justify-content: space-between; color: var(--soft); font-size: 14px; }
h1 { font-size: 20px; margin: 24px 0 16px; font-weight: 600; }
.part { margin: 0 0 14px; }
.label { color: var(--soft); font-size: 13px; margin-bottom: 4px; }
.text { background: var(--well); border-radius: 10px; padding: 12px 14px; white-space: pre-wrap; overflow-wrap: anywhere; }
.q { font-size: 18px; margin: 24px 0 14px; }
.keys { display: flex; flex-wrap: wrap; gap: 10px; }
button { font: inherit; color: var(--ink); background: var(--page); border: 1px solid var(--edge); border-radius: 10px; padding: 10px 16px; cursor: pointer; }
button:hover { background: var(--well); }
kbd { font: 600 13px ui-monospace, monospace; border: 1px solid var(--edge); border-radius: 5px; padding: 1px 6px; margin-right: 8px; }
</style></head><body><main>
<div class="top"><span id="where"></span><span>${title}</span></div>
<div id="item"></div>
</main><script>
const items = ${JSON.stringify(items).replaceAll('<', '\\u003c')}
const choices = ${JSON.stringify(choices)}
const done = new Set(${JSON.stringify([...done])})
let at = items.findIndex((i) => !done.has(i.id))
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e }
async function show() {
  const box = document.getElementById('item')
  box.replaceChildren()
  if (at < 0 || at >= items.length) {
    document.getElementById('where').textContent = items.length + ' of ' + items.length
    box.append(el('h1', '', 'All marked.'))
    const r = await fetch('reveal').then((r) => r.text())
    box.append(el('div', 'text', r))
    return
  }
  const it = items[at]
  document.getElementById('where').textContent = (at + 1) + ' of ' + items.length
  box.append(el('h1', '', it.title))
  for (const p of it.parts) { const d = el('div', 'part'); d.append(el('div', 'label', p.label), el('div', 'text', p.text)); box.append(d) }
  box.append(el('div', 'q', it.question))
  const keys = el('div', 'keys')
  for (const c of choices) { const b = el('button'); b.append(el('kbd', '', c.key), c.label); b.onclick = () => mark(c.answer); keys.append(b) }
  const back = el('button'); back.append(el('kbd', '', '←'), 'Back'); back.onclick = () => { if (at > 0) { at--; show() } }
  keys.append(back)
  box.append(keys)
}
async function mark(answer) {
  await fetch('answer', { method: 'POST', body: JSON.stringify({ id: items[at].id, answer }) })
  done.add(items[at].id)
  at = items.findIndex((i, n) => n > at && !done.has(i.id))
  show()
}
addEventListener('keydown', (e) => {
  if (e.metaKey || e.ctrlKey || e.altKey) return
  const c = choices.find((c) => c.key === e.key.toLowerCase())
  if (c && at >= 0 && at < items.length) mark(c.answer)
  if (e.key === 'ArrowLeft' && at > 0) { at = at < 0 ? items.length - 1 : at - 1; show() }
})
show()
</script></body></html>`

/** The answers kept so far, the latest for each item. */
export function answers(file: string): Map<string, string> {
  const out = new Map<string, string>()
  if (existsSync(file)) for (const a of jsonl<Answer>(file)) out.set(a.id, a.answer)
  return out
}

/**
 * Serves the page until the command is stopped, keeping each answer in
 * `file`; `reveal` says what the answers showed, once every item is marked.
 * Gives back the address, and a way to stop it (for tests).
 */
export async function serve(o: { title: string; items: Item[]; file: string; choices?: Choice[]; reveal: (a: Map<string, string>) => string; open?: boolean }): Promise<{ url: string; close: () => void }> {
  const server = createServer((req, res) => {
    if (req.method === 'POST' && req.url === '/answer') {
      let body = ''
      req.on('data', (c) => (body += c))
      req.on('end', () => {
        const a = JSON.parse(body) as { id: string; answer: string }
        if (o.items.some((i) => i.id === a.id)) appendFileSync(o.file, `${JSON.stringify({ id: a.id, answer: a.answer, at: Date.now() } satisfies Answer)}\n`)
        res.end('ok')
      })
      return
    }
    if (req.url === '/reveal') {
      res.setHeader('content-type', 'text/plain; charset=utf-8')
      res.end(o.reveal(answers(o.file)))
      return
    }
    res.setHeader('content-type', 'text/html; charset=utf-8')
    res.end(PAGE(o.title, o.items, new Set(answers(o.file).keys()), o.choices ?? RIGHT_WRONG))
  })
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done))
  const port = (server.address() as { port: number }).port
  const url = `http://127.0.0.1:${port}/`
  if (o.open !== false) {
    say(`Marking at ${url} (Ctrl C stops it; your marks are kept as you go).`)
    if (process.platform === 'darwin') spawn('open', [url], { stdio: 'ignore', detached: true }).unref()
  }
  return { url, close: () => server.close() }
}
