// Replay: recorded Claude Code sessions, played through kelve's real hook
// offline, against a kelve of the eval's own holding one persona. Which
// lines would fire, when and how often, how much each session is given,
// and where the budgets bite; then a page for marking fires right or
// wrong, blind. Free: no model is called and nothing leaves this computer.
// See docs/proving.md.
//
//   bun dev/eval/replay.ts run --persona <name> --sessions <folder or file>
//                              [--since 2026-11-01] [--budget <file>] [--out <folder>]
//   bun dev/eval/replay.ts mark <replay folder> [--fires 50] [--missed 12] [--seed 1]

import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { args, count, fail, folder, hash, help, home, json, jsonl, main, say, stamp, text } from './lib/cli'
import { gifts, kelve, lastGift, load } from './lib/kelve'
import { answers, type Item, serve } from './lib/marking'
import { type Persona, readPersona } from './lib/persona'
import { play, type Played, sessionFiles } from './lib/sessions'
import { median, quantile, random, shuffle } from './lib/stats'

/** The limits the replay holds what kelve gave against: the pipeline's own (docs/pipeline.md), unless `--budget` says others. */
export const BUDGETS = {
  /** Characters at a session's start, and at a subagent's. */
  startChars: 1500,
  subagentChars: 800,
  /** Whole lines at one moment. */
  atOnce: 3,
  /** Lines between steps, as a share of a turn's steps (at least one). */
  stepShare: 0.1,
  /** Holds at a turn's end. */
  holdsPerTurn: 1,
  /** Refusals for one line in a session. */
  refusalsPerLine: 1,
  /** How long the hook may take. */
  hookMs: 200,
}
export type Budgets = typeof BUDGETS

/** A time kelve's hook said something. */
export type Fire = {
  n: number
  session: string
  by: string
  on: string
  turn: number
  record: number
  /** The lines given, each with how (`given.form`: listed as a session started, whole or short at its moment) and at which moment. */
  lines: Array<{ key: string; way: string; moment: string }>
  character: boolean
  chars: number
  ms: number
  refused: boolean
  text: string
  shown: string
  before: string[]
  after: string[]
}

/** Where a line might have been due and wasn't given: its situations met in loose words. */
export type Missed = { n: number; session: string; turn: number; record: number; key: string; shown: string; before: string[]; after: string[] }

const words = (t: string) => new Set(t.toLowerCase().match(/[a-z][a-z'’-]{3,}/g)?.map((w) => w.replace(/(ing|ed|es|s)$/, '')) ?? [])
/** Looser than kelve's own floor: two words of a situation, shared. */
function loosely(said: string, situations: string[]): boolean {
  const have = words(said)
  return situations.some((s) => [...words(s)].filter((w) => have.has(w)).length >= 2)
}

export function replay(o: { persona: Persona; files: string[]; out: string; budgets?: Partial<Budgets> }) {
  const budgets = { ...BUDGETS, ...o.budgets }
  const k = kelve(folder(o.out, 'kelve'))
  const ids = load(k, o.persona)
  const keyOf = new Map([...ids].map(([key, id]) => [id, key]))
  const db = k.store()
  const fires: Fire[] = []
  const missed: Missed[] = []
  const times: number[] = []
  const over: Array<{ budget: keyof Budgets; session: string; turn: number; detail: string }> = []
  const perSession: Array<{ session: string; events: number; calls: number; turns: number; chars: number; startChars: number }> = []

  for (const file of o.files) {
    const shown: string[] = []
    const open: Array<Fire | Missed> = []
    let session = ''
    let events = 0
    let calls = 0
    let turns = 0
    let chars = 0
    let startChars = 0
    const steps = new Map<string, { steps: number; fires: number; holds: number }>()
    const refusals = new Map<string, number>()
    const givenInTurn = new Set<string>()
    let lastTurn = -1
    play(file, folder(o.out, 'sessions'), (p: Played) => {
      session = String(p.event.session_id)
      events++
      turns = Math.max(turns, p.turn)
      if (p.turn !== lastTurn) {
        givenInTurn.clear()
        lastTurn = p.turn
      }
      if (p.on === 'PreToolUse') calls++
      for (const f of open.splice(0)) {
        f.after.push(p.shown)
        if (f.after.length < 2) open.push(f)
      }
      const from = lastGift(db)
      const said = k.hook(p.on, p.event)
      times.push(said.ms)
      if (said.ms > budgets.hookMs) over.push({ budget: 'hookMs', session, turn: p.turn, detail: `${p.on} took ${Math.round(said.ms)} ms` })
      const given = gifts(db, from)
      const lines = given.filter((g) => g.line !== null).map((g) => ({ key: keyOf.get(g.line!) ?? `line-${g.line}`, way: g.form, moment: g.moment }))
      const turnKey = `${p.by}:${p.turn}`
      const t = steps.get(turnKey) ?? { steps: 0, fires: 0, holds: 0 }
      steps.set(turnKey, t)
      if (p.on === 'PostToolBatch') t.steps++
      if (said.text) {
        chars += said.text.length
        if (p.on === 'SessionStart' && p.by === '') startChars += said.text.length
        const f: Fire = { n: fires.length, session, by: p.by, on: p.on, turn: p.turn, record: p.record, lines, character: given.some((g) => g.line === null), chars: said.text.length, ms: said.ms, refused: said.refused, text: said.text, shown: p.shown, before: shown.slice(-4), after: [] }
        fires.push(f)
        open.push(f)
        if (p.on === 'SessionStart' && said.text.length > budgets.startChars) over.push({ budget: 'startChars', session, turn: p.turn, detail: `${said.text.length} characters at the start` })
        if (p.on === 'SubagentStart' && said.text.length > budgets.subagentChars) over.push({ budget: 'subagentChars', session, turn: p.turn, detail: `${said.text.length} characters as a subagent started` })
        const whole = lines.filter((l) => l.way !== 'listed')
        if (whole.length > budgets.atOnce) over.push({ budget: 'atOnce', session, turn: p.turn, detail: `${whole.length} lines at once, at ${p.on}` })
        if (lines.some((l) => l.moment === 'between_steps')) t.fires++
        if (p.on === 'Stop') t.holds++
        if (said.refused) for (const l of lines) refusals.set(l.key, (refusals.get(l.key) ?? 0) + 1)
      }
      for (const l of lines) givenInTurn.add(`${p.by}:${l.key}`)
      // Where the person's words, a subagent's brief or the agent's last words meet a line's situations it wasn't given.
      const spoken = String(p.event.prompt ?? p.event.last_assistant_message ?? '')
      if (spoken)
        for (const l of o.persona.lines)
          if (!givenInTurn.has(`${p.by}:${l.key}`) && loosely(spoken, l.situations)) {
            const m: Missed = { n: missed.length, session, turn: p.turn, record: p.record, key: l.key, shown: p.shown, before: shown.slice(-4), after: [] }
            missed.push(m)
            open.push(m)
          }
      shown.push(p.shown)
    })
    for (const [turnKey, t] of steps) {
      const allowed = Math.max(1, Math.ceil(t.steps * budgets.stepShare))
      const turn = Number(turnKey.split(':').at(-1))
      if (t.fires > allowed) over.push({ budget: 'stepShare', session, turn, detail: `${t.fires} lines between ${t.steps} steps` })
      if (t.holds > budgets.holdsPerTurn) over.push({ budget: 'holdsPerTurn', session, turn, detail: `held ${t.holds} times` })
    }
    for (const [key, n] of refusals) if (n > budgets.refusalsPerLine) over.push({ budget: 'refusalsPerLine', session, turn: 0, detail: `${key} refused ${n} times` })
    perSession.push({ session, events, calls, turns, chars, startChars })
  }
  db.close()

  const lines = o.persona.lines.map((l) => {
    const mine = fires.filter((f) => f.lines.some((x) => x.key === l.key))
    const byWay: Record<string, number> = {}
    for (const f of mine) for (const x of f.lines) if (x.key === l.key) byWay[x.way] = (byWay[x.way] ?? 0) + 1
    const sessions = [...new Set(mine.map((f) => f.session))]
    const firsts = sessions.map((s) => Math.min(...mine.filter((f) => f.session === s).map((f) => f.turn)))
    return { key: l.key, sentence: l.sentence, fires: mine.length, byWay, sessions: sessions.length, firstTurn: median(firsts), medianTurn: median(mine.map((f) => f.turn)), missed: missed.filter((m) => m.key === l.key).length }
  })
  const summary = {
    persona: o.persona.name,
    sessions: o.files.length,
    events: perSession.reduce((a, s) => a + s.events, 0),
    hook: { median: median(times), p95: quantile(times, 0.95), most: Math.max(0, ...times), over: times.filter((t) => t > budgets.hookMs).length },
    budgets,
    lines,
    perSession: perSession.map((s) => ({ ...s, perCall: s.calls ? Math.round(s.chars / s.calls) : 0 })),
    over,
  }
  writeFileSync(join(o.out, 'fires.jsonl'), fires.map((f) => JSON.stringify(f)).join('\n') + '\n')
  writeFileSync(join(o.out, 'missed.jsonl'), missed.map((m) => JSON.stringify(m)).join('\n') + '\n')
  writeFileSync(join(o.out, 'summary.json'), JSON.stringify(summary, null, 1))
  writeFileSync(join(o.out, 'persona.json'), JSON.stringify(o.persona, null, 1))
  return summary
}

/** What the replay found, in a few lines for the terminal. */
function told(s: ReturnType<typeof replay>, out: string): string[] {
  const byBudget = new Map<string, number>()
  for (const o of s.over) byBudget.set(o.budget, (byBudget.get(o.budget) ?? 0) + 1)
  return [
    `Replayed ${s.sessions} session${s.sessions === 1 ? '' : 's'} (${s.events} events) with ${s.persona}'s lines.`,
    `The hook took ${Math.round(s.hook.median)} ms at the median, ${Math.round(s.hook.p95)} ms at the 95th, ${Math.round(s.hook.most)} ms at most.`,
    '',
    '  fires  sessions  first turn  misses  line',
    ...s.lines.map((l) => `  ${String(l.fires).padStart(5)}  ${String(l.sessions).padStart(8)}  ${String(l.firstTurn).padStart(10)}  ${String(l.missed).padStart(6)}  ${l.key}`),
    '',
    byBudget.size ? `Over a budget: ${[...byBudget].map(([b, n]) => `${b} ${n}`).join(', ')}.` : 'Every budget held.',
    `Everything is in ${out}. Mark fires with: bun dev/eval/replay.ts mark ${out}`,
  ]
}

/** The marking page's items: fires at a moment (not what every session starts with) and possible misses together, shuffled, each asking the same question, so the marker can't tell which kelve gave. */
export function markItems(dir: string, o: { fires: number; missed: number; seed: number }) {
  const persona = json<Persona>(join(dir, 'persona.json'))
  const line = new Map(persona.lines.map((l) => [l.key, l]))
  const rand = random(o.seed)
  const fires = jsonl<Fire>(join(dir, 'fires.jsonl'))
  const pairs = shuffle(fires.flatMap((f) => f.lines.filter((l) => l.way !== 'listed').map((l) => ({ kind: 'fire' as const, f, key: l.key }))), rand).slice(0, o.fires)
  const misses = shuffle(jsonl<Missed>(join(dir, 'missed.jsonl')).map((m) => ({ kind: 'missed' as const, f: m, key: m.key })), rand).slice(0, o.missed)
  return shuffle([...pairs, ...misses], rand).map((x) => {
    const id = hash(`${o.seed}:${x.kind}:${x.f.n}:${x.key}`).slice(0, 12)
    const item: Item = {
      id,
      title: 'Was this the moment for this line?',
      parts: [
        { label: 'Before', text: x.f.before.join('\n') || 'The session starts.' },
        { label: 'Here', text: x.f.shown },
        { label: 'After', text: x.f.after.join('\n') || 'Nothing after.' },
        { label: 'The line', text: line.get(x.key)?.sentence ?? x.key },
      ],
      question: 'Would giving this line here have been right?',
    }
    return { item, kind: x.kind, key: x.key }
  })
}

/** What the marks show, once every item is marked: each line's precision, and the misses found. */
export function marked(dir: string, items: ReturnType<typeof markItems>, given: Map<string, string>): string {
  const by = new Map<string, { right: number; wrong: number; missed: number }>()
  for (const x of items) {
    const a = given.get(x.item.id)
    const s = by.get(x.key) ?? { right: 0, wrong: 0, missed: 0 }
    by.set(x.key, s)
    if (x.kind === 'fire' && a === 'yes') s.right++
    if (x.kind === 'fire' && a === 'no') s.wrong++
    if (x.kind === 'missed' && a === 'yes') s.missed++
  }
  const lines = [...by].map(([key, s]) => ({ key, ...s, precision: s.right + s.wrong ? s.right / (s.right + s.wrong) : null }))
  writeFileSync(join(dir, 'marks-summary.json'), JSON.stringify(lines, null, 1))
  return [
    'Each line: right moments, wrong ones, and moments it should have had and didn’t.',
    ...lines.map((l) => `${l.key}: ${l.right} right, ${l.wrong} wrong${l.precision === null ? '' : ` (${Math.round(l.precision * 100)}% right)`}, ${l.missed} missed`),
  ].join('\n')
}

if (import.meta.main)
  await main(async () => {
    const a = args()
    const [command, dir] = a.words
    if (command === 'run') {
      const since = a.flags.get('since')
      const files = sessionFiles(text(a, 'sessions'), typeof since === 'string' ? Date.parse(since) : undefined)
      if (!files.length) fail('There are no Claude Code sessions there.')
      const budget = a.flags.get('budget')
      const out = folder(text(a, 'out', join(home(), 'replay', stamp())))
      const s = replay({ persona: readPersona(text(a, 'persona')), files, out, budgets: typeof budget === 'string' ? (JSON.parse(readFileSync(budget, 'utf8')) as Partial<Budgets>) : undefined })
      say(...told(s, out))
    } else if (command === 'mark') {
      if (!dir) fail('Name the replay to mark: bun dev/eval/replay.ts mark .sandbox/eval/replay/<when>')
      const items = markItems(dir, { fires: count(a, 'fires', 50), missed: count(a, 'missed', 12), seed: count(a, 'seed', 1) })
      const file = join(dir, 'marks.jsonl')
      await serve({ title: 'Replay marks', items: items.map((x) => x.item), file, reveal: (given) => marked(dir, items, given) })
      if (answers(file).size) say(`${answers(file).size} marked so far.`)
      await new Promise(() => {})
    } else {
      help(import.meta.filename, command)
    }
  })
