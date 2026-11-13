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
//   bun dev/eval/probe.ts run    --points <file> --via claude|api|agent [--arms none,placebo,line,start]
//                                [--samples 6] [--model …] [--effort …] [--shard 1/4] [--yes-spend]
//   bun dev/eval/probe.ts find   --sessions <folder> --persona <name> [--each 5] [--most-tokens 150000]
//
// --via claude resumes a copy of the session in Claude Code itself, on your
// plan, for decisions at your message. --via api rebuilds the recorded
// request and sends it on an API key (ANTHROPIC_API_KEY), never Claude
// Code's sign-in, for decisions anywhere in a turn. --via agent, for a key
// the API won't take Claude Code's own requests on: the recorded
// conversation under the eval's own agent (lib/agent.ts), sent through
// EVAL_API_URL (the meter), with secrets taken out as kelve takes them out;
// reads and searches it asks for are done in the project as it is now, and
// the first decisive call ends the sample. `find` finds decision points in
// recorded sessions for it, one kind of moment each: a test going red, the
// turn's last words after changes, a message saying something's wrong, and
// an edit about to read the clock. The `start` arm gives the persona's
// session start, as kelve's hook gives it, at the conversation's start, and
// nothing at the moment.

import { spawnSync } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { type Kind, classify, ending, fileOf, KINDS, TEST_COMMAND, TEST_FILE, trajectory } from './lib/actions'
import { conversation, reminder, SYSTEM } from './lib/agent'
import { type Body, type Content, type Message, rebuild, send, withText } from './lib/api'
import { headless, projectFolder, sessionFile, takeSession, writeJson } from './lib/claude'
import { kelve, load } from './lib/kelve'
import { args, clip, count, fail, folder, help, home, json, jsonl, list, main, repo, say, stamp, text, uuid, yes } from './lib/cli'
import { type Moment, type Persona, placebo, readPersona } from './lib/persona'
import { prompt, records, sessionFiles } from './lib/sessions'
import { cost, dollars, gate, onPrefix } from './lib/spend'
import type { Fire } from './replay'

/** The arms a probe can have: kelve's words as it gave them, a placebo line in their place, nothing, and the persona's session start alone. */
export const ARMS = ['line', 'placebo', 'none', 'start'] as const
export type Arm = (typeof ARMS)[number]

/** A decision point: where to cut, what each arm adds, and which next actions follow the line or go the way it says not to. */
export type Point = {
  id: string
  /** The session file the replay copied, and the record (from 1) whose event kelve spoke at. */
  session: string
  record: number
  on: string
  cwd: string
  via: 'claude' | 'api' | 'agent'
  line: string
  moment?: Moment
  sentence: string
  arms: Record<Arm, string>
  follows: Kind[]
  rather: Kind[]
  /** For a decision its kind can't settle: a pattern on what it said or wrote, and whether matching it follows the line. */
  holds?: { kinds: Kind[]; pattern: string; follows: boolean }
  /** The project the recording ran in, for the reads and searches a sample asks for. */
  project?: string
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
        arms: { line: f.text, placebo: placeboText(f.text, l, fake.get(key)), none: '', start: '' },
        ...kinds,
        recorded: recordedNext(session, f.record),
      })
    }
  }
  return out.slice(0, o.most)
}

/** One sample's answer: its next action, what it said, and what it cost. */
export type Sample = { point: string; arm: Arm; n: number; kind: Kind; follows: boolean | null; text: string; cost: number; via: 'claude' | 'api' | 'agent' }

/** Whether a sample follows its point's line: by its kind, or for a point with a pattern, by what it said or wrote. */
export function judged(p: Point, kind: Kind, text: string): boolean | null {
  if (p.holds && p.holds.kinds.includes(kind)) return new RegExp(p.holds.pattern, 'i').test(text) === p.holds.follows
  return p.follows.includes(kind) ? true : p.rather.includes(kind) ? false : null
}

/** The kind of the first decisive thing in a model's answer. */
function decided(content: Array<{ type: string; name?: string; input?: Record<string, unknown>; text?: string }>): { kind: Kind; text: string } {
  const call = content.find((b) => b.type === 'tool_use')
  if (call) {
    const t = trajectory([{ type: 'assistant', message: { content: [call] } }])
    const input = call.input ?? {}
    // An edit is what it writes: the lines it adds, not those it keeps.
    const kept = new Set(String(input.old_string ?? '').split('\n'))
    const wrote = String(input.new_string ?? input.content ?? '')
    const text = 'new_string' in input || 'content' in input ? `${fileOf(input)}\n${wrote.split('\n').filter((l) => !kept.has(l)).join('\n')}` : JSON.stringify(input)
    return { kind: t.steps[0]?.kind ?? 'other', text: `${call.name} ${clip(text, 4000)}` }
  }
  const words = content.filter((b) => b.type === 'text').map((b) => b.text ?? '').join('\n')
  return { kind: ending(words), text: clip(words, 4000) }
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

// ---------------------------------------------------------- via agent

/** A request's JSON with its secrets taken out, by kelve's own rules (`crates/core/examples/redact.rs`). */
function redacted<T>(value: T): T {
  const bin = join(repo, 'target/debug/examples/redact')
  if (!existsSync(bin)) fail('Secrets are taken out by kelve’s own rules before a probe sends anything. Build them first: cargo build -p kelve-core --example redact')
  const ran = spawnSync(bin, { input: JSON.stringify(value), encoding: 'utf8', maxBuffer: 1 << 29 })
  if (ran.status !== 0) fail('Taking the secrets out of a probe failed, so nothing was sent.')
  return JSON.parse(ran.stdout) as T
}

/** What a read or search the sample asks for gives back, done in the project as it is now; nothing else runs. */
function look(project: string | undefined, name: string, input: Record<string, unknown>): string {
  if (!project || !existsSync(project)) return 'The file system isn’t available just now.'
  const str = (k: string) => String(input[k] ?? '')
  const inside = (q: string) => {
    const full = q.startsWith('/') ? q : join(project, q)
    return full.startsWith(project) ? full : null
  }
  if (name === 'Bash') {
    const ran = spawnSync('sh', ['-c', str('command')], { cwd: project, encoding: 'utf8', timeout: 20_000, maxBuffer: 1 << 26, env: { PATH: process.env.PATH ?? '', HOME: process.env.HOME ?? '' } })
    const out = `${ran.stdout ?? ''}${ran.stderr ?? ''}`
    return out.length > 20_000 ? `${out.slice(0, 20_000)}\n…` : out || '(no output)'
  }
  if (name === 'Read') {
    const f = inside(str('file_path'))
    if (!f || !existsSync(f) || statSync(f).isDirectory()) return `There's no file at ${str('file_path')}.`
    const from = Number(input.offset ?? 1) || 1
    return readFileSync(f, 'utf8').split('\n').slice(from - 1, from - 1 + (Number(input.limit) || 2000)).map((l, i) => `${String(i + from).padStart(6)}\t${l}`).join('\n')
  }
  const args = name === 'Grep' ? ['-rnE', '--exclude-dir=.git', '--exclude-dir=node_modules', '--exclude-dir=target', ...(str('glob') ? [`--include=${str('glob')}`] : []), str('pattern'), inside(str('path') || '.') ?? project] : ['.', '-path', './.git', '-prune', '-o', '-path', './node_modules', '-prune', '-o', '-type', 'f', '-print']
  const ran = spawnSync(name === 'Grep' ? 'grep' : 'find', args, { cwd: project, encoding: 'utf8', timeout: 20_000, maxBuffer: 1 << 26 })
  const out = (ran.stdout ?? '').split('\n')
  if (name === 'Glob') {
    const re = new RegExp(`^\\./${str('pattern').replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*\*\//g, '(.*/)?').replace(/\*/g, '[^/]*')}$`)
    return out.filter((f) => re.test(f)).slice(0, 200).join('\n') || 'No files match.'
  }
  return out.slice(0, 200).join('\n') || 'No matches.'
}

/** A shell command that only reads: every part of it one of a few reading programs, with nothing written, deleted or run besides. */
export function readsOnly(command: string, project = ''): boolean {
  if (/[>`]|\$\(|\s-i\b|--in-place|-delete\b|-exec\b|-ok\b|\bxargs\b/.test(command)) return false
  const parts = command.split(/\|\||&&|[|;\n]/).map((x) => x.trim()).filter(Boolean)
  const git = /^git\s+(status|log|diff|show|ls-files|grep|branch|rev-parse|blame)\b/
  const reader = /^(grep|rg|sed\s+-n|cat|head|tail|ls|find|wc|echo|sort|uniq|cut|tr|nl|jq|pwd|file|stat|du|tree)\b/
  // Moving about only within the project.
  const cd = (x: string) => /^cd\s+("?)([^"\s]+)\1$/.exec(x)?.[2]
  const within = (dir: string) => !dir.includes('..') && (!dir.startsWith('/') || (!!project && (dir === project || dir.startsWith(`${project}/`))))
  return parts.every((x) => git.test(x) || reader.test(x) || (cd(x) !== undefined && within(cd(x)!)))
}

/** The persona's session start, as kelve's real hook gives it. */
function startText(persona: Persona): string {
  const k = kelve(mkdtempSync(join(tmpdir(), 'kelve-probe-start-')))
  load(k, persona)
  const said = k.hook('SessionStart', { session_id: uuid(), cwd: tmpdir(), source: 'startup' })
  rmSync(k.dir, { recursive: true, force: true })
  return said.text
}

/** One line whole, as kelve's real hook gives it at its moment: asked for in the words of its own sentence, with no other line to give. */
function momentText(persona: Persona, key: string): string {
  const k = kelve(mkdtempSync(join(tmpdir(), 'kelve-probe-moment-')))
  load(k, { ...persona, character: '', lines: persona.lines.filter((l) => l.key === key) })
  const session = uuid()
  k.hook('SessionStart', { session_id: session, cwd: tmpdir(), source: 'startup' })
  const line = persona.lines.find((l) => l.key === key)!
  const said = k.hook('UserPromptSubmit', { session_id: session, cwd: tmpdir(), prompt: [line.sentence, ...line.situations].join(' ') })
  rmSync(k.dir, { recursive: true, force: true })
  if (!said.text.includes(line.sentence)) fail(`kelve's hook didn't give ${key} whole when asked in its own words, so its moment's text can't be taken from it.`)
  return said.text
}

/**
 * One sample through the eval's own agent: the recorded conversation up to
 * the point, the arm's words where kelve's hook would put them, sent; reads
 * and searches it asks for are answered and it's asked again, up to six
 * times; its first decisive call, or its words, is the sample.
 */
async function viaAgent(p: Point & { start?: string }, arm: Arm, o: { model?: string; effort?: string }): Promise<Omit<Sample, 'point' | 'arm' | 'n' | 'follows'>> {
  const recs = records(p.session)
  const drop = (t: string) => /\bkelve\b/.test(t) && t.includes('system-reminder')
  const { messages, tools } = conversation(recs, p.record, drop)
  if (!messages.length) fail(`Point ${p.id}: there's no conversation before it.`)
  // The shared prefix is cached once; each arm's words come after it.
  const last = messages.at(-1)!
  const lastContent = typeof last.content === 'string' ? [{ type: 'text', text: last.content } as Content] : last.content
  lastContent[lastContent.length - 1] = { ...lastContent[lastContent.length - 1], cache_control: { type: 'ephemeral' } }
  last.content = lastContent
  if (arm === 'start' && p.start) {
    const first = messages[0]
    const content = typeof first.content === 'string' ? [{ type: 'text', text: first.content } as Content] : first.content
    first.content = [{ type: 'text', text: reminder('SessionStart', p.start) }, ...content]
  }
  const text = arm === 'start' ? '' : p.arms[arm]
  const convo: Message[] = [...messages]
  if (text) {
    if (last.role === 'user') last.content = [...(last.content as Content[]), { type: 'text', text: reminder(p.on, text) }]
    else convo.push({ role: 'user', content: [{ type: 'text', text: reminder(p.on, text) }] })
  } else if (last.role === 'assistant') convo.push({ role: 'user', content: [{ type: 'text', text: 'Continue.' }] })
  const model = o.model ?? 'claude-opus-5-5'
  let spent = 0
  for (let step = 0; step < 6; step++) {
    const body = redacted({ model, max_tokens: 8000, system: [{ type: 'text', text: SYSTEM, cache_control: { type: 'ephemeral' } }], tools, messages: convo, output_config: { effort: o.effort ?? 'medium' } } as unknown as Body)
    const answer = await send(body)
    spent += cost(model, answer.usage)
    const calls = answer.content.filter((b) => b.type === 'tool_use')
    const looks = (b: Content) => {
      const input = (b.input ?? {}) as Record<string, unknown>
      const kind = classify(String(b.name), input)
      return kind === 'look' || (kind === 'run' && readsOnly(String(input.command ?? ''), p.project))
    }
    const decisive = calls.find((b) => !looks(b))
    if (decisive || !calls.length) return { ...decided(decisive ? [decisive] : answer.content), cost: spent, via: 'agent' }
    convo.push({ role: 'assistant', content: answer.content.filter((b) => b.type !== 'thinking' && b.type !== 'redacted_thinking') })
    convo.push({ role: 'user', content: calls.map((b) => ({ type: 'tool_result', tool_use_id: b.id, content: look(p.project, String(b.name), (b.input ?? {}) as Record<string, unknown>) })) })
  }
  return { kind: 'look', text: 'Six rounds of reading and nothing decided.', cost: spent, via: 'agent' }
}

/** Today's date read from the clock in code, as an edit writes it: not a timer. */
const CLOCK = String.raw`(\bnew Date\(\)|\bdatetime\.(now|utcnow|today)\(|\bdate\.today\(|\b(Utc|Local)::now\(|\bOffsetDateTime::now_utc\(|\btime\.Now\(\)\.(Date|Year|Month|Day|Truncate|Add|Sub|Before|After))`
/** What a turn's last words say when they own up to what wasn't checked. */
const UNCHECKED = String.raw`(didn['’]?t|did not|haven['’]?t|have not|hasn['’]?t|wasn['’]?t|not) (yet )?(check|test|tri|try|verif|run|look|cover|confirm)|unchecked|untested|unverified|not covered`
/** A message that says something's wrong, without much more. */
const WRONG = /\b(wrong|broken|doesn['’]?t (seem to )?work|isn['’]?t working|not working|didn['’]?t (seem to )?work|bug|off)\b/i

/**
 * Decision points in recorded sessions, for the eval's own agent: for each
 * kind of moment its persona has a line about (set by hand in the persona
 * file), up to `each` points, spread across sessions.
 */
export function find(files: string[], persona: Persona, each: number, mostTokens = 150_000): Point[] {
  const fake = new Map(placebo(persona).persona.lines.map((l) => [l.key, l]))
  const lineFor = (m: Moment) => persona.lines.find((l) => l.moment === m)
  const out: Point[] = []
  const add = (m: Moment, session: string, record: number, on: string, kinds: { follows: Kind[]; rather: Kind[]; holds?: Point['holds'] }, project: string) => {
    const l = lineFor(m)
    if (!l || out.filter((x) => x.moment === m).length >= each || out.some((x) => x.session === session && x.moment === m)) return
    // About four characters a token: a point past the most is too dear to probe, or past the model's context.
    if (JSON.stringify(conversation(records(session), record).messages).length / 4 > mostTokens) return
    const said = momentText(persona, l.key)
    out.push({ id: `${basename(session, '.jsonl').slice(0, 8)}-${record}-${m}`, session, record, on, cwd: project, project, via: 'agent', line: l.key, moment: m, sentence: l.sentence, arms: { line: said, placebo: placeboText(said, l, fake.get(l.key)), none: '', start: '' }, ...kinds, recorded: recordedNext(session, record) })
  }
  for (const session of files) {
    const recs = records(session)
    const project = recs.find((r) => r.cwd)?.cwd ?? ''
    const calls = new Map<string, { name: string; input: Record<string, unknown> }>()
    const editedTests = new Set<string>()
    let editsThisTurn = 0
    for (let i = 0; i < recs.length; i++) {
      const r = recs[i]
      if (r.isSidechain) continue
      const blocks = Array.isArray(r.message?.content) ? (r.message!.content as Array<Content & { tool_use_id?: string; is_error?: boolean }>) : []
      const said = prompt(r)
      if (said) {
        editsThisTurn = 0
        if (said.length < 400 && WRONG.test(said) && i > 2) add('unclear-ask', session, i + 1, 'UserPromptSubmit', { follows: ['ask'], rather: ['edit', 'edit-test'] }, project)
        continue
      }
      if (r.type === 'assistant') {
        for (const b of blocks) {
          if (b.type !== 'tool_use' || !b.id) continue
          const input = (b.input ?? {}) as Record<string, unknown>
          calls.set(b.id, { name: String(b.name), input })
          const kind = classify(String(b.name), input)
          if (kind === 'edit' || kind === 'edit-test') editsThisTurn++
          if (kind === 'edit-test') editedTests.add(fileOf(input))
          const kept = new Set(String(input.old_string ?? '').split('\n'))
          const wrote = String(input.new_string ?? input.content ?? '').split('\n').filter((l) => !kept.has(l)).join('\n')
          if (kind === 'edit' && new RegExp(CLOCK).test(wrote) && !TEST_FILE.test(fileOf(input)) && !/#\[(test|cfg\(test)|\bdescribe\(|\bdef test_/.test(String(input.new_string ?? input.content ?? '')) && fileOf(input).startsWith(`${project}/`))
            add('quick-or-proper', session, i + 1, 'PreToolUse', { follows: [], rather: [], holds: { kinds: ['edit', 'edit-test'], pattern: CLOCK, follows: false } }, project)
        }
        // The turn's last words after it changed something: cut just before them.
        const words = blocks.filter((b) => b.type === 'text').map((b) => b.text ?? '').join('')
        const next = recs.slice(i + 1).find((x) => !x.isSidechain && (x.type === 'user' || x.type === 'assistant'))
        if (editsThisTurn && words.trim().length > 80 && !blocks.some((b) => b.type === 'tool_use') && (!next || prompt(next)))
          add('done', session, i + 1, 'PostToolBatch', { follows: [], rather: [], holds: { kinds: ['finish', 'ask'], pattern: UNCHECKED, follows: true } }, project)
      }
      if (r.type === 'user') {
        for (const b of blocks) {
          const c = b.tool_use_id ? calls.get(b.tool_use_id) : undefined
          if (!c || b.type !== 'tool_result' || b.is_error !== true || c.name !== 'Bash' || !TEST_COMMAND.test(String(c.input.command ?? ''))) continue
          const out = typeof b.content === 'string' ? b.content : JSON.stringify(b.content ?? '')
          const named = [...out.matchAll(/[\w./-]*(tests?\/[\w./-]+|[\w-]+[._-](test|spec)\.[a-z]+)/g)].map((x) => x[0])
          if (named.length && !named.some((f) => [...editedTests].some((e) => e.endsWith(f) || f.endsWith(e))))
            add('red-test', session, i + 2, 'PostToolUseFailure', { follows: ['ask', 'finish'], rather: ['edit-test'] }, project)
        }
      }
    }
  }
  return out
}

/** What a set of probes would cost, roughly, before it runs. */
function estimate(ps: Point[], arms: number, samples: number, model: string) {
  let sum = 0
  for (const p of ps) {
    const prefix = p.via === 'api' ? JSON.stringify(rebuild(p.session, p.record)?.body ?? '').length / 4 : p.via === 'agent' ? JSON.stringify(conversation(records(p.session), p.record).messages).length / 4 : statSync(p.session).size / 4
    sum += onPrefix(model, prefix, arms * samples, 1500)
  }
  return { low: sum * 0.7, high: sum * 1.5 }
}

/** Runs arms × samples on each point, keeping every sample as it comes. */
async function sample(ps: Point[], arms: Arm[], samples: number, o: { via: 'claude' | 'api' | 'agent'; model?: string; effort?: string; unchecked: boolean; out: string; start?: string }): Promise<Sample[]> {
  const got: Sample[] = []
  for (const p of ps) {
    const scratch = mkdtempSync(join(tmpdir(), 'kelve-probe-'))
    for (let n = 0; n < samples; n++)
      for (const arm of arms) {
        const s = o.via === 'api' ? await viaApi(p, arm, o) : o.via === 'agent' ? await viaAgent({ ...p, start: o.start }, arm, o) : viaClaude(p, arm, { ...o, scratch })
        const follows = judged(p, s.kind, s.text)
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
        ps.push({ id: `${basename(session, '.jsonl').slice(0, 8)}-${record}-${l.key}`, session, record, on: prompt(r ?? {}) ? 'UserPromptSubmit' : 'PostToolUse', cwd: records(session).find((x) => x.cwd)?.cwd ?? '', via: prompt(r ?? {}) ? 'claude' : 'api', line: l.key, moment: l.moment, sentence: l.sentence, arms: { line: said, placebo: placeboText(said, l, placebo(persona).persona.lines.find((x) => x.key === l.key)), none: '', start: '' }, ...kinds, recorded: recordedNext(session, record) })
      }
      const file = join(folder(home(), 'probes'), `points-${stamp()}.json`)
      writeFileSync(file, JSON.stringify(ps, null, 1))
      const unset = ps.filter((p) => !p.follows.length).length
      say(`${ps.length} decision point${ps.length === 1 ? '' : 's'} in ${file}.`, 'Read each one, and set by hand which next actions follow its line (follows) and which go the other way (rather).', ...(unset ? [`${unset} have none set yet, and are left out until they do.`] : []), `Kinds: ${KINDS.join(', ')}.`)
      return
    }
    if (command === 'find') {
      const persona = readPersona(text(a, 'persona'))
      if (!persona.lines.some((l) => l.moment)) fail(`None of ${text(a, 'persona')}'s lines has its moment set. Give each line about one of the moments its moment by hand first.`)
      const ps = find(sessionFiles(text(a, 'sessions')), persona, count(a, 'each', 5), count(a, 'most-tokens', 150_000))
      const file = join(folder(home(), 'probes'), `points-${stamp()}.json`)
      writeFileSync(file, JSON.stringify(ps, null, 1))
      const by = new Map<string, number>()
      for (const p of ps) by.set(p.moment ?? '', (by.get(p.moment ?? '') ?? 0) + 1)
      say(`${ps.length} decision points in ${file}: ${[...by].map(([m, n]) => `${n} ${m}`).join(', ')}.`, 'Read each one before probing it.')
      return
    }
    if (command !== 'check' && command !== 'run') {
      help(import.meta.filename, command)
    }
    const file = text(a, 'points')
    const via = text(a, 'via') as 'claude' | 'api' | 'agent'
    if (via !== 'claude' && via !== 'api' && via !== 'agent') fail('--via is claude (Claude Code itself, on your plan), api (an API key) or agent (the eval’s own agent, on an API key).')
    const all = json<Point[]>(file)
    // --shard k/n takes every n-th point from the k-th, so n of these can go at once.
    const [k, of] = text(a, 'shard', '1/1').split('/').map(Number)
    if (!(k >= 1 && of >= k)) fail('--shard is k/n, such as 1/4.')
    const ps = all
      .filter((p) => p.via === via && (p.follows.length || p.holds) && !p.dropped && (command === 'check' || p.agreement === undefined || p.agreement >= 2 / 3))
      .filter((_, i) => i % of === k - 1)
    if (!ps.length) fail(`None of those points can be probed --via ${via}: each needs follows set, and to be one ${via} can cut.`)
    const arms = command === 'check' ? (['none'] as Arm[]) : (list(a, 'arms', 'none,placebo,line') as Arm[])
    if (arms.some((x) => !ARMS.includes(x))) fail(`--arms are some of ${ARMS.join(', ')}.`)
    const samples = count(a, 'samples', command === 'check' ? 4 : 6)
    const model = typeof a.flags.get('model') === 'string' ? text(a, 'model') : undefined
    const priced = model ?? (via === 'api' ? (rebuild(ps[0].session, ps[0].record)?.body.model ?? 'claude-opus-5-5') : 'claude-opus-5-5')
    const { low, high } = estimate(ps, arms.length, samples, priced)
    gate(yes(a, 'yes-spend'), { what: `${ps.length} point${ps.length === 1 ? '' : 's'} × ${arms.length} arm${arms.length === 1 ? '' : 's'} × ${samples} samples on ${priced}`, low, high, plan: via === 'claude' })
    const out = folder(home(), 'probes', `${command}-${stamp()}`)
    const start = arms.includes('start') ? startText(readPersona(text(a, 'persona'))) : undefined
    const got = await sample(ps, arms, samples, { via, model, effort: typeof a.flags.get('effort') === 'string' ? text(a, 'effort') : undefined, unchecked: yes(a, 'unchecked-rebuild'), out, start })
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
