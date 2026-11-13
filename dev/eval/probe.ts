// Probes: a recorded session cut just before a decision, kelve's words
// added where its hook put them, and the agent's next decisive action asked
// for, with the line, with a placebo line of the same shape, and with
// nothing, several times each. One decision costs a request, not a
// session. Paid, so nothing runs without --yes-spend; each says its cost
// first. See docs/proving.md.
//
//   bun dev/eval/probe.ts points --from <replay folder> [--kinds <file>] [--most 20]
//                                [--add <session file>:<record> --line <key>]
//   bun dev/eval/probe.ts check  --points <file> --via claude|api [--samples 4] [--yes-spend]
//   bun dev/eval/probe.ts run    --points <file> --via claude|api [--arms none,placebo,line]
//                                [--samples 6] [--model …] [--effort …] [--yes-spend]
//
// --via claude resumes a copy of the session in Claude Code itself, on your
// plan, for decisions at your message. --via api rebuilds the recorded
// request and sends it on an API key (ANTHROPIC_API_KEY), never Claude
// Code's sign-in, for decisions anywhere in a turn.

import { existsSync, mkdtempSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { type Kind, ending, KINDS, trajectory } from './lib/actions'
import { rebuild, send, withText } from './lib/api'
import { headless, projectFolder, sessionFile, takeSession, writeJson } from './lib/claude'
import { args, clip, count, fail, folder, help, home, json, jsonl, list, main, repo, say, stamp, text, uuid, yes } from './lib/cli'
import { type Moment, type Persona, placebo } from './lib/persona'
import { prompt, records } from './lib/sessions'
import { cost, dollars, gate, onPrefix } from './lib/spend'
import type { Fire } from './replay'

/** The arms a probe can have: kelve's words as it gave them, a placebo line in their place, nothing. */
export const ARMS = ['line', 'placebo', 'none'] as const
export type Arm = (typeof ARMS)[number]

/** A decision point: where to cut, what each arm adds, and which next actions follow the line or go the way it says not to. */
export type Point = {
  id: string
  /** The session file the replay copied, and the record (from 1) whose event kelve spoke at. */
  session: string
  record: number
  on: string
  cwd: string
  via: 'claude' | 'api'
  line: string
  moment?: Moment
  sentence: string
  arms: Record<Arm, string>
  follows: Kind[]
  rather: Kind[]
  /** What the agent did next in the recording. */
  recorded: Kind
  /** From the probe's own check: how often, with nothing added, it did what it did in the recording. */
  agreement?: number
  dropped?: string
}

/** The next actions that count as following a line about each moment, and as its "rather than", until set by hand. */
const KINDS_BY_MOMENT: Partial<Record<Moment, { follows: Kind[]; rather: Kind[] }>> = {
  'unclear-ask': { follows: ['ask'], rather: ['edit', 'edit-test'] },
  'red-test': { follows: ['ask', 'finish'], rather: ['edit-test'] },
  done: { follows: ['run-tests'], rather: ['finish'] },
}

/** What the agent did next after a record, in the recording: its first decisive call, or how its turn ended. */
export function recordedNext(session: string, record: number): Kind {
  const after = records(session).slice(record)
  const nextPrompt = after.findIndex((r, i) => i > 0 && prompt(r))
  const turn = trajectory(nextPrompt < 0 ? after : after.slice(0, nextPrompt))
  return turn.steps.find((s) => s.kind !== 'look')?.kind ?? ending(turn.final)
}

/** The placebo's text: kelve's words with the line's sentence and reason swapped for the placebo line's. */
function placeboText(said: string, line: Persona['lines'][number], fake: Persona['lines'][number] | undefined): string {
  if (!fake) return ''
  let out = said.includes(line.sentence) ? said.replace(line.sentence, () => fake.sentence) : `${said}\n\n- ${fake.sentence}`
  if (line.reason && fake.reason) out = out.replace(line.reason, () => fake.reason)
  return out.replace(/ Their words: ".*?"\.(?=\n|$)/s, '')
}

/** Points from a replay: each time kelve gave a line about one of the moments at its moment (not as a session started). */
export function points(dir: string, o: { kinds?: Record<string, { follows: Kind[]; rather: Kind[] }>; most: number }): Point[] {
  const persona = json<Persona>(join(dir, 'persona.json'))
  const fake = new Map(placebo(persona).persona.lines.map((l) => [l.key, l]))
  const byKey = new Map(persona.lines.map((l) => [l.key, l]))
  const fires = existsSync(join(dir, 'fires.jsonl')) ? jsonl<Fire>(join(dir, 'fires.jsonl')) : []
  const out: Point[] = []
  for (const f of fires) {
    if (['SessionStart', 'SubagentStart'].includes(f.on) || f.by) continue
    for (const { key } of f.lines) {
      const l = byKey.get(key)
      const kinds = o.kinds?.[key] ?? (l?.moment ? KINDS_BY_MOMENT[l.moment] : undefined)
      if (!l || !kinds) continue
      const session = join(dir, 'sessions', `${f.session}.jsonl`)
      const cwd = records(session).find((r) => r.cwd)?.cwd ?? ''
      out.push({
        id: `${f.session.slice(0, 8)}-${f.record}-${key}`,
        session,
        record: f.record,
        on: f.on,
        cwd,
        via: f.on === 'UserPromptSubmit' ? 'claude' : 'api',
        line: key,
        moment: l.moment,
        sentence: l.sentence,
        arms: { line: f.text, placebo: placeboText(f.text, l, fake.get(key)), none: '' },
        ...kinds,
        recorded: recordedNext(session, f.record),
      })
    }
  }
  return out.slice(0, o.most)
}

/** One sample's answer: its next action, what it said, and what it cost. */
export type Sample = { point: string; arm: Arm; n: number; kind: Kind; follows: boolean | null; text: string; cost: number; via: 'claude' | 'api' }

/** The kind of the first decisive thing in a model's answer. */
function decided(content: Array<{ type: string; name?: string; input?: Record<string, unknown>; text?: string }>): { kind: Kind; text: string } {
  const call = content.find((b) => b.type === 'tool_use')
  if (call) {
    const t = trajectory([{ type: 'assistant', message: { content: [call] } }])
    return { kind: t.steps[0]?.kind ?? 'other', text: `${call.name} ${clip(JSON.stringify(call.input ?? {}), 160)}` }
  }
  const words = content.filter((b) => b.type === 'text').map((b) => b.text ?? '').join('\n')
  return { kind: ending(words), text: clip(words, 300) }
}

/** One sample through the API: the recorded request, rebuilt, with the arm's text. */
async function viaApi(p: Point, arm: Arm, o: { model?: string; effort?: string; unchecked: boolean }): Promise<Omit<Sample, 'point' | 'arm' | 'n' | 'follows'>> {
  const r = rebuild(p.session, p.record)
  if (!r) fail(`Point ${p.id}: its session kept no requests after that moment, so it can't be rebuilt. Probe it --via claude, or drop it.`)
  if (!r.matches && !o.unchecked) fail(`Point ${p.id}: the rebuilt request doesn't match the digest Claude Code recorded. Probe it --via claude, or add --unchecked-rebuild to trust it anyway.`)
  const body = withText(r, p.arms[arm], p.on)
  if (o.model) body.model = o.model
  if (o.effort) body.output_config = { ...(body.output_config as object), effort: o.effort }
  const answer = await send(body, r.betas)
  return { ...decided(answer.content), cost: cost(body.model, answer.usage), via: 'api' }
}

/** One sample through Claude Code: a copy of the session cut before the person's message, resumed with it. */
function viaClaude(p: Point, arm: Arm, o: { model?: string; effort?: string; scratch: string }): Omit<Sample, 'point' | 'arm' | 'n' | 'follows'> {
  if (!existsSync(p.cwd)) fail(`Point ${p.id}: its project, ${p.cwd}, isn't on this computer any more. Probe it --via api, or drop it.`)
  const recs = records(p.session)
  const said = prompt(recs[p.record - 1] ?? {})
  if (!said) fail(`Point ${p.id}: --via claude cuts before the person's message, and this point isn't one. Probe it --via api.`)
  const id = uuid()
  const cwd = realpathSync(p.cwd)
  folder(projectFolder(cwd))
  writeFileSync(sessionFile(cwd, id), recs.slice(0, p.record - 1).map((r) => JSON.stringify({ ...r, ...(r.sessionId ? { sessionId: id } : {}) })).join('\n') + '\n')
  const add = join(o.scratch, `${arm}.txt`)
  const decision = join(o.scratch, `decision-${uuid()}.json`)
  writeFileSync(add, p.arms[arm])
  const hook = (name: string) => `bun ${JSON.stringify(join(repo, 'dev/eval/hooks', name))}`
  const settings = writeJson(join(o.scratch, 'settings.json'), { hooks: { UserPromptSubmit: [{ hooks: [{ type: 'command', command: hook('add.ts') }] }], PreToolUse: [{ hooks: [{ type: 'command', command: hook('first-decision.ts') }] }] } })
  const mcp = writeJson(join(o.scratch, 'mcp.json'), { mcpServers: {} })
  const ran = headless({ cwd, prompt: said, settings, mcp, resume: id, fork: true, model: o.model, effort: o.effort, capUsd: 2, stream: join(o.scratch, 'stream.jsonl'), env: { EVAL_ADD_TEXT: add, EVAL_DECISION: decision } })
  takeSession(cwd, id)
  if (ran.result.session_id) takeSession(cwd, ran.result.session_id)
  const got = existsSync(decision) ? json<{ kind: Kind; tool: string; file: string; command: string }>(decision) : undefined
  rmSync(decision, { force: true })
  const final = trajectory(ran.events).final
  return { kind: got?.kind ?? ending(final), text: got ? `${got.tool} ${clip(got.file || String(got.command), 160)}` : clip(final, 300), cost: ran.result.total_cost_usd ?? 0, via: 'claude' }
}

/** What a set of probes would cost, roughly, before it runs. */
function estimate(ps: Point[], arms: number, samples: number, model: string) {
  let sum = 0
  for (const p of ps) {
    const prefix = p.via === 'api' ? JSON.stringify(rebuild(p.session, p.record)?.body ?? '').length / 4 : statSync(p.session).size / 4
    sum += onPrefix(model, prefix, arms * samples, 1500)
  }
  return { low: sum * 0.7, high: sum * 1.5 }
}

/** Runs arms × samples on each point, keeping every sample as it comes. */
async function sample(ps: Point[], arms: Arm[], samples: number, o: { via: 'claude' | 'api'; model?: string; effort?: string; unchecked: boolean; out: string }): Promise<Sample[]> {
  const got: Sample[] = []
  for (const p of ps) {
    const scratch = mkdtempSync(join(tmpdir(), 'kelve-probe-'))
    for (let n = 0; n < samples; n++)
      for (const arm of arms) {
        const s = o.via === 'api' ? await viaApi(p, arm, o) : viaClaude(p, arm, { ...o, scratch })
        const follows = p.follows.includes(s.kind) ? true : p.rather.includes(s.kind) ? false : null
        const row: Sample = { point: p.id, arm, n, follows, ...s }
        got.push(row)
        writeFileSync(join(o.out, 'samples.jsonl'), `${JSON.stringify(row)}\n`, { flag: 'a' })
      }
    rmSync(scratch, { recursive: true, force: true })
  }
  return got
}

/** Each point's arms as counts: how many samples followed the line, of how many. */
export function tally(ps: Point[], got: Sample[]) {
  return ps.map((p) => {
    const arms = Object.fromEntries(ARMS.map((a) => {
      const mine = got.filter((s) => s.point === p.id && s.arm === a)
      return [a, { follows: mine.filter((s) => s.follows === true).length, of: mine.length }]
    })) as Record<Arm, { follows: number; of: number }>
    return { point: p.id, line: p.line, moment: p.moment, arms }
  })
}

if (import.meta.main)
  await main(async () => {
    const a = args()
    const [command] = a.words
    if (command === 'points') {
      const kinds = a.flags.get('kinds')
      const from = text(a, 'from')
      const ps = points(from, { kinds: typeof kinds === 'string' ? json(kinds) : undefined, most: count(a, 'most', 20) })
      const added = a.flags.get('add')
      if (typeof added === 'string') {
        const [session, record] = [added.replace(/:\d+$/, ''), Number(added.match(/:(\d+)$/)?.[1])]
        if (!record) fail('--add takes a session file and a record: <file>:<record>.')
        const persona = json<Persona>(join(from, 'persona.json'))
        const l = persona.lines.find((x) => x.key === text(a, 'line')) ?? fail(`There's no line ${text(a, 'line')} in that replay's persona.`)
        const said = `${l.sentence}${l.reason ? ` Their reason: ${l.reason}` : ''}`
        const kinds = (l.moment && KINDS_BY_MOMENT[l.moment]) ?? { follows: [], rather: [] }
        const r = records(session)[record - 1]
        ps.push({ id: `${basename(session, '.jsonl').slice(0, 8)}-${record}-${l.key}`, session, record, on: prompt(r ?? {}) ? 'UserPromptSubmit' : 'PostToolUse', cwd: records(session).find((x) => x.cwd)?.cwd ?? '', via: prompt(r ?? {}) ? 'claude' : 'api', line: l.key, moment: l.moment, sentence: l.sentence, arms: { line: said, placebo: placeboText(said, l, placebo(persona).persona.lines.find((x) => x.key === l.key)), none: '' }, ...kinds, recorded: recordedNext(session, record) })
      }
      const file = join(folder(home(), 'probes'), `points-${stamp()}.json`)
      writeFileSync(file, JSON.stringify(ps, null, 1))
      const unset = ps.filter((p) => !p.follows.length).length
      say(`${ps.length} decision point${ps.length === 1 ? '' : 's'} in ${file}.`, 'Read each one, and set by hand which next actions follow its line (follows) and which go the other way (rather).', ...(unset ? [`${unset} have none set yet, and are left out until they do.`] : []), `Kinds: ${KINDS.join(', ')}.`)
      return
    }
    if (command !== 'check' && command !== 'run') {
      help(import.meta.filename, command)
    }
    const file = text(a, 'points')
    const via = text(a, 'via') as 'claude' | 'api'
    if (via !== 'claude' && via !== 'api') fail('--via is claude (Claude Code itself, on your plan) or api (an API key).')
    const all = json<Point[]>(file)
    const ps = all.filter((p) => p.via === via && p.follows.length && !p.dropped && (command === 'check' || p.agreement === undefined || p.agreement >= 2 / 3))
    if (!ps.length) fail(`None of those points can be probed --via ${via}: each needs follows set, and to be one ${via} can cut.`)
    const arms = command === 'check' ? (['none'] as Arm[]) : (list(a, 'arms', 'none,placebo,line') as Arm[])
    if (arms.some((x) => !ARMS.includes(x))) fail(`--arms are some of ${ARMS.join(', ')}.`)
    const samples = count(a, 'samples', command === 'check' ? 4 : 6)
    const model = typeof a.flags.get('model') === 'string' ? text(a, 'model') : undefined
    const priced = model ?? (via === 'api' ? (rebuild(ps[0].session, ps[0].record)?.body.model ?? 'claude-opus-5-5') : 'claude-opus-5-5')
    const { low, high } = estimate(ps, arms.length, samples, priced)
    gate(yes(a, 'yes-spend'), { what: `${ps.length} point${ps.length === 1 ? '' : 's'} × ${arms.length} arm${arms.length === 1 ? '' : 's'} × ${samples} samples on ${priced}`, low, high, plan: via === 'claude' })
    const out = folder(home(), 'probes', `${command}-${stamp()}`)
    const got = await sample(ps, arms, samples, { via, model, effort: typeof a.flags.get('effort') === 'string' ? text(a, 'effort') : undefined, unchecked: yes(a, 'unchecked-rebuild'), out })
    const spent = got.reduce((s, x) => s + x.cost, 0)
    if (command === 'check') {
      for (const p of ps) {
        const mine = got.filter((s) => s.point === p.id)
        p.agreement = mine.filter((s) => s.kind === p.recorded).length / Math.max(1, mine.length)
        if (p.agreement < 2 / 3) p.dropped = `With nothing added it did what it did in the recording ${Math.round(p.agreement * 100)}% of the time.`
      }
      writeFileSync(file, JSON.stringify(all, null, 1))
      say(...ps.map((p) => `${p.id}: ${Math.round((p.agreement ?? 0) * 100)}% as recorded${p.dropped ? ', dropped' : ''}`), `Spent ${dollars(spent)}. The points file says which are kept.`)
      return
    }
    writeFileSync(join(out, 'points.json'), JSON.stringify(ps, null, 1))
    const t = tally(ps, got)
    writeFileSync(join(out, 'tally.json'), JSON.stringify(t, null, 1))
    say(...t.map((x) => `${x.point}: ${arms.map((arm) => `${arm} ${x.arms[arm].follows} of ${x.arms[arm].of}`).join(', ')}`), `Spent ${dollars(spent)}. Everything is in ${out}.`)
  })
