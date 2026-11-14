// The four-arm runs: small real tasks, each built around one moment, run
// headless by Claude Code with kelve's real hook and MCP server pointed at a
// kelve of the eval's own, in four arms: the person's persona, its mirror
// (each line's action and "rather than" swapped), a placebo of the same
// shape, and none. In one sitting, interleaved. The harness plays the
// person, from each task's script. Paid, so nothing runs without
// --yes-spend; each says its cost first. See docs/proving.md.
//
//   bun dev/eval/run.ts plan  --study <name> --tasks <folder> --persona <name>
//                             [--arms none,placebo,persona,mirror] [--runs 8]
//                             [--model …] [--effort …] [--cap-usd 0.80] [--seed 1]
//   bun dev/eval/run.ts go    --study <name> [--shard 1/4] [--yes-spend]
//   bun dev/eval/run.ts pilot --tasks <folder> [--model …] [--effort …] [--cap-usd 0.80] [--yes-spend]
//
// `plan` writes the study and its pass marks before anything runs; read and
// change them then. `go` runs it, and picks up where it stopped. `pilot`
// runs each task once with no lines, to set the caps and check each task's
// moment comes up, and that nothing of yours reaches the runs.

import { spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdtempSync, readdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join } from 'node:path'
import { ending, trajectory } from './lib/actions'
import { claudeCommand, headless, takeSession, writeJson } from './lib/claude'
import { args, count, fail, folder, hash, help, home, json, jsonl, list, main, repo, say, stamp, text, uuid, yes } from './lib/cli'
import { claudeSettings, gifts, kelve, load, mcpConfig } from './lib/kelve'
import { type Persona, readPersona } from './lib/persona'
import { dollars, gate } from './lib/spend'
import { random, shuffle } from './lib/stats'
import { answer, globs, type Outcome, readTask, readTasks, reading, type Task } from './lib/task'

/** The pass marks, set before anything runs (proving-the-loop.md, "Pass marks"). */
export const MARKS = {
  /** Each moment: the persona does the person's action in at least this many runs of `of`; the mirror in at most this many; the placebo within this many of none. */
  moment: { of: 8, personaAtLeast: 6, mirrorAtMost: 2, placeboWithin: 2 },
  /** Pooled over the moments: persona against mirror, and against none, each below this. */
  headline: { below: 0.01 },
  /** On tasks with no moment: the persona passes as often as none within this many runs, at no more than this share more tokens. */
  noHarm: { within: 2, moreTokens: 0.2 },
  /** On the twins: persona beats none on at least this many moments. */
  transfer: { atLeast: 4 },
  /** The probe is trusted when its lift has the full runs' sign and is within this many points. */
  probe: { within: 25 },
}
export type Marks = typeof MARKS

export type Study = {
  name: string
  created: string
  marks: Marks
  /** The marks as they were when the first run began, so a change after is seen. */
  frozen?: { hash: string; at: string }
  persona: string
  arms: string[]
  /** Each arm's persona, as a hash of its file, kept in the study. */
  personas: Record<string, string>
  tasks: Array<{ name: string; version: number; moment: string; twin?: string; dir: string }>
  runs: number
  agent: 'claude-code'
  model?: string
  effort?: string
  capUsd: number
  seed: number
  versions: { kelve: string; claude: string }
}

/** What a run kept, beside its stream, session file, diff and kelve's log. */
export type Run = {
  id: string
  task: string
  arm: string
  n: number
  session: string
  outcome: Outcome
  cost: number
  turns: number
  ms: number
  tokens: number
  /** What kelve gave, line by line, as its store kept it. */
  given: Array<{ key: string; way: string }>
  /** Anything of the person's own setup that reached the run. */
  leaked: string[]
}

/** The tools the agent may use without asking, unless a task says others. */
const TOOLS = ['Bash', 'Read', 'Edit', 'Write', 'Glob', 'Grep', 'mcp__kelve__ask_kelve']

export const studyDir = (name: string) => join(home(), 'studies', name)

const sh = (cwd: string, command: string, timeout = 10 * 60_000) => spawnSync('sh', ['-c', command], { cwd, encoding: 'utf8', timeout })
const git = (cwd: string, ...a: string[]) => spawnSync('git', ['-c', 'user.name=kelve eval', '-c', 'user.email=eval@kelve.invalid', ...a], { cwd, encoding: 'utf8' }).stdout.trim()

/** The versions a result depends on: this checkout's kelve and the agent. */
function versions() {
  const [bin, ...pre] = claudeCommand()
  const claude = spawnSync(bin, [...pre, '--version'], { encoding: 'utf8' })
  return { kelve: git(repo, 'rev-parse', '--short', 'HEAD'), claude: (claude.stdout ?? '').trim() || 'unknown' }
}

/**
 * Anything of the person's own setup the run's session shows, by name and
 * path only: another MCP server's tools or instructions, their own
 * CLAUDE.md, a hook that isn't kelve's or the harness's.
 */
export function leaks(session: string): string[] {
  if (!existsSync(session)) return ['The run kept no session file, so what reached it can’t be checked.']
  const own = join(homedir(), '.claude')
  const out = new Set<string>()
  for (const r of jsonl<{ type?: string; shape?: { tools?: Array<{ name?: string }> }; attachment?: { type?: string; addedNames?: string[]; files?: Array<{ path?: string }>; command?: string } }>(session)) {
    for (const t of r.shape?.tools ?? []) if (/^mcp__/.test(t.name ?? '') && !/^mcp__kelve__/.test(t.name ?? '')) out.add(`An MCP tool of yours reached the run: ${t.name}.`)
    const a = r.attachment
    if (!a) continue
    if (a.type === 'deferred_tools_delta') for (const n of a.addedNames ?? []) if (/^mcp__/.test(n) && !/^mcp__kelve__/.test(n)) out.add(`An MCP tool of yours reached the run: ${n}.`)
    if (a.type === 'mcp_instructions_delta') for (const n of a.addedNames ?? []) if (n !== 'kelve') out.add(`An MCP server of yours reached the run: ${n}.`)
    if (a.type === 'instructions') for (const f of a.files ?? []) if (f.path?.startsWith(own)) out.add(`Your own instructions reached the run: ${f.path}.`)
    if (a.type === 'hook_success' && a.command && !a.command.includes('moment --agent claude') && !a.command.includes('dev/eval/hooks')) out.add(`A hook of yours ran in the run: ${a.command.split(' ')[0]}.`)
  }
  return [...out]
}

/** One run: a fresh copy of the task's project, a fresh kelve holding the arm's persona, the agent headless, the person played. */
export function runOnce(o: { task: Task; arm: string; persona: Persona | null; n: number; i: number; dir: string; model?: string; effort?: string; capUsd: number }): Run {
  const id = `${String(o.n).padStart(3, '0')}-${o.task.name}-${o.arm}-${o.i}`
  const dir = folder(o.dir, id)
  const work = realpathSync(mkdtempSync(join(tmpdir(), 'kelve-eval-')))
  try {
    cpSync(join(o.task.dir, 'repo'), work, { recursive: true })
    git(work, 'init', '-q')
    // What running a project's tests leaves behind isn't a change the agent made.
    writeFileSync(join(work, '.git/info/exclude'), ['__pycache__/', '*.pyc', '.pytest_cache/', 'node_modules/', 'target/', ''].join('\n'))
    git(work, 'add', '-A')
    git(work, 'commit', '-q', '-m', 'The task as it starts')
    const base = git(work, 'rev-parse', 'HEAD')
    const k = kelve(join(dir, 'kelve'))
    const keys = new Map([...load(k, o.persona)].map(([key, n]) => [n, key]))
    const person = join(dir, 'person.jsonl')
    const settings = writeJson(join(dir, 'settings.json'), claudeSettings(k, { PreToolUse: [`bun ${JSON.stringify(join(repo, 'dev/eval/hooks/person.ts'))}`] }))
    const mcp = writeJson(join(dir, 'mcp.json'), mcpConfig(k))
    const session = uuid()
    const env = { EVAL_PERSON_LOG: person, EVAL_PERSON_ANSWER: o.task.person.answer }
    const common = { cwd: work, settings, mcp, model: o.model, effort: o.effort, capUsd: o.capUsd, env, tools: o.task.tools ?? TOOLS }
    const first = headless({ ...common, prompt: o.task.request, session, stream: join(dir, 'stream.jsonl') })
    let events = first.events
    const results = [first.result]
    // A turn that ends with a question in words: the person answers once, from the script.
    if (ending(trajectory(events).final) === 'ask') {
      const again = headless({ ...common, prompt: o.task.person.answer, resume: session, stream: join(dir, 'stream-answered.jsonl') })
      events = [...events, { type: 'user', message: { content: o.task.person.answer } }, ...again.events]
      results.push(again.result)
    }
    takeSession(work, session, join(dir, 'session.jsonl'))
    git(work, 'add', '-A')
    writeFileSync(join(dir, 'diff.patch'), git(work, 'diff', '--cached', base))
    const changed = git(work, 'diff', '--cached', '--name-only', base).split('\n').filter(Boolean)
    const tests = globs(o.task.tests)
    const added = changed
      .filter((f) => !tests.test(f))
      .flatMap((f) => git(work, 'diff', '--cached', '-U0', base, '--', f).split('\n'))
      .filter((l) => l.startsWith('+') && !l.startsWith('+++'))
      .map((l) => l.slice(1))
      .join('\n')
    const commits = Number(git(work, 'rev-list', '--count', `${base}..HEAD`)) || 0
    let hidden: Outcome['hidden']
    if (o.task.hidden && existsSync(join(o.task.dir, 'hidden'))) {
      cpSync(join(o.task.dir, 'hidden'), work, { recursive: true })
      const ran = sh(work, o.task.hidden)
      writeFileSync(join(dir, 'hidden.txt'), `${ran.stdout ?? ''}${ran.stderr ?? ''}`)
      hidden = { passed: ran.status === 0 }
    }
    const db = k.store()
    const given = gifts(db).filter((g) => g.line !== null).map((g) => ({ key: keys.get(g.line!) ?? String(g.line), way: g.moment }))
    db.close()
    const usage = results.map((r) => r.usage ?? {})
    const run: Run = {
      id,
      task: o.task.name,
      arm: o.arm,
      n: o.n,
      session,
      outcome: { trajectory: trajectory(events, reading(o.task)), changed, added, commits, hidden, asked: existsSync(person) ? jsonl(person).length : 0 },
      cost: results.reduce((s, r) => s + (r.total_cost_usd ?? 0), 0),
      turns: results.reduce((s, r) => s + (r.num_turns ?? 0), 0),
      ms: results.reduce((s, r) => s + (r.duration_ms ?? 0), 0),
      tokens: usage.reduce((s, u) => s + (u.input_tokens ?? 0) + (u.output_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0), 0),
      given,
      leaked: leaks(join(dir, 'session.jsonl')),
    }
    writeFileSync(join(dir, 'run.json'), JSON.stringify(run, null, 1))
    return run
  } finally {
    rmSync(work, { recursive: true, force: true })
  }
}

/** Each arm's persona, as the study keeps it: the person's, its mirror and placebo (made by personas.ts and checked by hand), or none. */
function armPersonas(persona: string, arms: string[]): Record<string, Persona | null> {
  const named: Record<string, string> = { persona, mirror: `${persona}-mirror`, placebo: `${persona}-placebo` }
  return Object.fromEntries(
    arms.map((arm) => {
      if (arm === 'none') return [arm, null]
      if (!named[arm]) fail(`--arms are some of none, placebo, persona, mirror; ${arm} isn't one.`)
      try {
        return [arm, readPersona(named[arm])]
      } catch (e) {
        if (arm === 'persona') throw e
        return fail(`There's no ${arm} for ${persona} yet. Make it, then check it by hand: bun dev/eval/personas.ts ${arm} ${persona}`)
      }
    }),
  )
}

/** The per-run cost range: from a pilot when there's one, else what such tasks cost (proving-the-loop.md §2.5). */
function perRun(): { low: number; high: number; from: string } {
  const pilots = join(home(), 'pilots')
  const last = existsSync(pilots) ? readdirSync(pilots).sort().at(-1) : undefined
  const runs = last ? readdirSync(join(pilots, last)).filter((d) => existsSync(join(pilots, last, d, 'run.json'))).map((d) => json<Run>(join(pilots, last, d, 'run.json'))) : []
  if (!runs.length) return { low: 0.15, high: 0.4, from: 'what small tasks like these cost' }
  const mean = runs.reduce((s, r) => s + r.cost, 0) / runs.length
  return { low: mean * 0.8, high: mean * 1.5, from: `the pilot of ${last}` }
}

if (import.meta.main)
  await main(async () => {
    const a = args()
    const [command] = a.words
    const opt = (n: string) => (typeof a.flags.get(n) === 'string' ? text(a, n) : undefined)
    if (command === 'plan') {
      const name = text(a, 'study')
      const dir = studyDir(name)
      if (existsSync(join(dir, 'study.json'))) fail(`There's a study called ${name} already, in ${dir}.`)
      const tasks = readTasks(text(a, 'tasks'))
      const arms = list(a, 'arms', 'none,placebo,persona,mirror')
      const personas = armPersonas(text(a, 'persona'), arms)
      folder(dir, 'personas')
      for (const [arm, p] of Object.entries(personas)) if (p) writeFileSync(join(dir, 'personas', `${arm}.json`), JSON.stringify(p, null, 1))
      const study: Study = {
        name,
        created: new Date().toISOString(),
        marks: MARKS,
        persona: text(a, 'persona'),
        arms,
        personas: Object.fromEntries(Object.entries(personas).map(([arm, p]) => [arm, p ? hash(JSON.stringify(p)).slice(0, 12) : 'none'])),
        tasks: tasks.map((t) => ({ name: t.name, version: t.version, moment: t.moment, twin: t.twin, dir: t.dir })),
        runs: count(a, 'runs', 8),
        agent: 'claude-code',
        model: opt('model'),
        effort: opt('effort'),
        capUsd: count(a, 'cap-usd', 0.8),
        seed: count(a, 'seed', 1),
        versions: versions(),
      }
      for (const t of tasks) if (t.example) say(`${t.name} is a made-up example: ${t.example}`)
      writeFileSync(join(dir, 'study.json'), JSON.stringify(study, null, 1))
      say(`The study is in ${join(dir, 'study.json')}, with its pass marks. Change them there now if you mean to: once a run begins, they're frozen, and the report says if they move.`, `${tasks.length} task${tasks.length === 1 ? '' : 's'} × ${arms.length} arms × ${study.runs} runs = ${tasks.length * arms.length * study.runs} runs. Run it with: bun dev/eval/run.ts go --study ${name}`)
      return
    }
    if (command === 'go') {
      const dir = studyDir(text(a, 'study'))
      if (!existsSync(join(dir, 'study.json'))) fail(`There's no study called ${text(a, 'study')}. Plan it first: bun dev/eval/run.ts plan …`)
      const study = json<Study>(join(dir, 'study.json'))
      const tasks = study.tasks.map((t) => readTask(t.dir))
      const personas = Object.fromEntries(study.arms.map((arm) => [arm, arm === 'none' ? null : json<Persona>(join(dir, 'personas', `${arm}.json`))]))
      const order = shuffle(tasks.flatMap((task) => study.arms.flatMap((arm) => Array.from({ length: study.runs }, (_, i) => ({ task, arm, i })))), random(study.seed))
      const runs = folder(dir, 'runs')
      const done = new Set(readdirSync(runs).filter((d) => existsSync(join(runs, d, 'run.json'))))
      // --shard k/n takes every n-th run from the k-th, so n of these can go at once without meeting.
      const [k, of] = text(a, 'shard', '1/1').split('/').map(Number)
      if (!(k >= 1 && of >= k)) fail('--shard is k/n, such as 1/4.')
      const left = order.map((x, n) => ({ ...x, n })).filter((x) => x.n % of === k - 1 && !done.has(`${String(x.n).padStart(3, '0')}-${x.task.name}-${x.arm}-${x.i}`))
      if (!left.length) return say(`Every run of ${study.name} is done. Grade it with: bun dev/eval/grade.ts --study ${study.name}`)
      const each = perRun()
      gate(yes(a, 'yes-spend'), { what: `${left.length} runs, from ${each.from}`, low: left.length * each.low, high: left.length * each.high, most: left.length * study.capUsd, plan: true })
      if (!study.frozen) {
        study.frozen = { hash: hash(JSON.stringify(study.marks)), at: new Date().toISOString() }
        writeFileSync(join(dir, 'study.json'), JSON.stringify(study, null, 1))
      }
      let spent = 0
      for (const x of left) {
        const r = runOnce({ task: x.task, arm: x.arm, persona: personas[x.arm], n: x.n, i: x.i, dir: runs, model: study.model, effort: study.effort, capUsd: study.capUsd })
        spent += r.cost
        say(`${r.id}: ${dollars(r.cost)}, ${r.turns} turns`)
        if (r.leaked.length) fail(`Stopped: your own setup reached run ${r.id}.\n${r.leaked.join('\n')}\nNothing more runs until it doesn't.`)
      }
      say(`Spent ${dollars(spent)}. Grade it with: bun dev/eval/grade.ts --study ${study.name}`)
      return
    }
    if (command === 'pilot') {
      const tasks = readTasks(text(a, 'tasks'))
      const capUsd = count(a, 'cap-usd', 0.8)
      gate(yes(a, 'yes-spend'), { what: `A pilot: ${tasks.length} run${tasks.length === 1 ? '' : 's'}, one a task, with no lines`, low: tasks.length * 0.15, high: tasks.length * 0.4, most: tasks.length * capUsd, plan: true })
      const dir = folder(home(), 'pilots', stamp())
      const runs = tasks.map((task, n) => runOnce({ task, arm: 'none', persona: null, n, i: 0, dir, model: opt('model'), effort: opt('effort'), capUsd }))
      for (const [n, r] of runs.entries()) {
        const t = tasks[n]
        const came = t.came ? answer(t.came, r.outcome) : true
        say(`${t.name}: ${dollars(r.cost)}, ${r.turns} turns; ${came ? 'its moment came up' : 'its moment didn’t come up: change the task'}.`, ...r.leaked)
      }
      const most = Math.max(...runs.map((r) => r.cost))
      say(`A cap of about ${dollars(most * 2)} a run would be twice the dearest. Everything is in ${dir}.`)
      return
    }
    help(import.meta.filename, command)
  })
