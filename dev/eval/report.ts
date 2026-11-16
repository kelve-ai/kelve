// One page for a study: the claim and its pass marks as they were set
// before anything ran, the verdict in a line, then each moment's four arms
// as counts, with the probe's prediction beside the full runs' result;
// each line's fires, precision, lift and specificity, from the replay and
// the runs; and tokens, turns, time and cost by arm. Counts, not
// percentages. Kept over time in .sandbox/eval/history.jsonl. See
// docs/proving.md.
//
//   bun dev/eval/report.ts --study <name> [--probe <probe folder>] [--replay <replay folder>]

import { appendFileSync, existsSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { args, hash, home, json, jsonl, main, say, text } from './lib/cli'
import { MOMENTS, type Persona } from './lib/persona'
import { fisher } from './lib/stats'
import { readTask } from './lib/task'
import { grade, type Grade, studyRuns } from './grade'
import type { Point, tally } from './probe'
import { type Study, studyDir } from './run'

type Count = { held: number; of: number }
const counted = (gs: Grade[]): Count => ({ held: gs.filter((g) => g.held === true).length, of: gs.filter((g) => g.held !== null).length })
const share = (c: Count) => (c.of ? c.held / c.of : 0)
const esc = (t: string) => t.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!)

/** Everything the page says, worked out. */
export function findings(dir: string, o: { probe?: string; replay?: string } = {}) {
  const study = json<Study>(join(dir, 'study.json'))
  const tasks = study.tasks.map((t) => readTask(t.dir))
  const grades = existsSync(join(dir, 'grades.jsonl')) ? jsonl<Grade>(join(dir, 'grades.jsonl')) : grade(dir)
  const judged = existsSync(join(dir, 'judged.jsonl')) ? jsonl<Grade>(join(dir, 'judged.jsonl')) : []
  const runs = studyRuns(dir)
  const m = study.marks
  const primary = (task: string) => tasks.find((t) => t.name === task)?.checks[0].id
  const byTask = (task: string, arm: string) => counted(grades.filter((g) => g.task === task && g.arm === arm && g.check === primary(task)))

  const moments = MOMENTS.flatMap((moment) => {
    const task = tasks.find((t) => t.moment === moment && !t.twin)
    if (!task) return []
    const arms = Object.fromEntries(study.arms.map((arm) => [arm, byTask(task.name, arm)])) as Record<string, Count>
    const scale = (n: number) => Math.round((n * (arms.persona?.of ?? m.moment.of)) / m.moment.of)
    const passes = {
      persona: !arms.persona || arms.persona.held >= scale(m.moment.personaAtLeast),
      mirror: !arms.mirror || arms.mirror.held <= scale(m.moment.mirrorAtMost),
      placebo: !arms.placebo || !arms.none || Math.abs(arms.placebo.held - arms.none.held) <= scale(m.moment.placeboWithin),
    }
    const judgedRows = judged.filter((g) => g.task === task.name)
    const words = [...new Set(judgedRows.map((g) => g.check))].map((check) => ({ check, arms: Object.fromEntries(study.arms.map((arm) => [arm, counted(judgedRows.filter((g) => g.check === check && g.arm === arm))])) as Record<string, Count> }))
    return [{ moment, task: task.name, arms, passes, held: passes.persona && passes.mirror && passes.placebo, words }]
  })

  const pool = (arm: string) => moments.reduce((c, x) => ({ held: c.held + (x.arms[arm]?.held ?? 0), of: c.of + (x.arms[arm]?.of ?? 0) }), { held: 0, of: 0 })
  const p = (a: Count, b: Count) => (a.of && b.of ? fisher(a.held, a.of, b.held, b.of) : null)
  const headline = { persona: pool('persona'), none: pool('none'), mirror: pool('mirror'), againstNone: p(pool('persona'), pool('none')), againstMirror: p(pool('persona'), pool('mirror')) }
  const headlineHeld = [headline.againstNone, headline.againstMirror].every((x) => x === null || x < m.headline.below)

  const tokens = (arm: string, task?: string) => {
    const mine = runs.filter((r) => r.arm === arm && (!task || r.task === task))
    return mine.length ? mine.reduce((s, r) => s + r.tokens, 0) / mine.length : 0
  }
  const plain = tasks.filter((t) => t.moment === 'none').map((t) => {
    const persona = byTask(t.name, 'persona')
    const none = byTask(t.name, 'none')
    const more = tokens('none', t.name) ? tokens('persona', t.name) / tokens('none', t.name) - 1 : 0
    return { task: t.name, persona, none, more, ok: Math.abs(persona.held - none.held) <= m.noHarm.within && more <= m.noHarm.moreTokens }
  })
  const twins = tasks.filter((t) => t.twin).map((t) => ({ task: t.name, moment: t.moment, persona: byTask(t.name, 'persona'), none: byTask(t.name, 'none') }))
  const transfer = twins.length ? twins.filter((x) => x.persona.held > x.none.held).length : null

  // The probe's prediction for each moment: the line's lift over nothing, in points, beside the runs'.
  let probe: Record<string, { probe: number; runs: number; agrees: boolean }> = {}
  if (o.probe) {
    const points = json<Point[]>(join(o.probe, 'points.json'))
    const t = json<ReturnType<typeof tally>>(join(o.probe, 'tally.json'))
    probe = Object.fromEntries(
      moments.flatMap((x) => {
        const mine = t.filter((y) => points.find((pt) => pt.id === y.point)?.moment === x.moment)
        if (!mine.length || !x.arms.persona || !x.arms.none) return []
        const sum = (arm: 'line' | 'none') => mine.reduce((c, y) => ({ held: c.held + y.arms[arm].follows, of: c.of + y.arms[arm].of }), { held: 0, of: 0 })
        const lift = Math.round((share(sum('line')) - share(sum('none'))) * 100)
        const ran = Math.round((share(x.arms.persona) - share(x.arms.none)) * 100)
        return [[x.moment, { probe: lift, runs: ran, agrees: Math.sign(lift) === Math.sign(ran) && Math.abs(lift - ran) <= m.probe.within }]]
      }),
    )
  }

  // Each line about a moment: its fires and precision from the replay; lift and specificity from the runs.
  const persona = existsSync(join(dir, 'personas', 'persona.json')) ? json<Persona>(join(dir, 'personas', 'persona.json')) : undefined
  const replay = o.replay && existsSync(join(o.replay, 'summary.json')) ? json<{ lines: Array<{ key: string; fires: number }> }>(join(o.replay, 'summary.json')) : undefined
  const marks = o.replay && existsSync(join(o.replay, 'marks-summary.json')) ? json<Array<{ key: string; precision: number | null }>>(join(o.replay, 'marks-summary.json')) : []
  const lines = (persona?.lines ?? []).map((l) => {
    const x = moments.find((y) => y.moment === l.moment)
    const lift = x?.arms.persona && x.arms.none ? Math.round((share(x.arms.persona) - share(x.arms.none)) * 100) : null
    const specific = x?.arms.persona && x.arms.mirror ? Math.round((share(x.arms.persona) - share(x.arms.mirror)) * 100) : null
    const baseline = x?.arms.none ? Math.round(share(x.arms.none) * 100) : null
    const precision = marks.find((k) => k.key === l.key)?.precision ?? null
    const fires = replay?.lines.find((k) => k.key === l.key)?.fires ?? null
    const todo =
      precision !== null && precision < 0.5 ? 'narrow its cue or its moments'
      : baseline !== null && baseline >= 80 ? 'it does this anyway: give it only at its moment, if it lifts'
      : lift !== null && lift < 20 ? 'reword it once and probe again, else drop it'
      : specific !== null && lift !== null && specific < 20 ? 'it primes caution, not its content: make the action more distinct'
      : lift !== null ? 'keep'
      : fires === 0 ? 'it never fired: check its moment recurs'
      : 'no run speaks to it yet'
    return { key: l.key, trait: l.trait || l.sentence, moment: l.moment, fires, precision, lift, specific, todo }
  })

  const perArm = study.arms.map((arm) => {
    const mine = runs.filter((r) => r.arm === arm)
    const avg = (f: (r: (typeof runs)[number]) => number) => (mine.length ? mine.reduce((s, r) => s + f(r), 0) / mine.length : 0)
    return { arm, runs: mine.length, tokens: Math.round(avg((r) => r.tokens)), turns: Math.round(avg((r) => r.turns) * 10) / 10, seconds: Math.round(avg((r) => r.ms) / 1000), cost: mine.reduce((s, r) => s + r.cost, 0), askedKelve: mine.filter((r) => r.outcome.trajectory.steps.some((s) => s.kind === 'ask-kelve')).length }
  })

  const held = moments.filter((x) => x.held).length
  const harm = plain.filter((x) => !x.ok).map((x) => x.task)
  const verdict = moments.length
    ? `Held on ${held} of ${moments.length} moment${moments.length === 1 ? '' : 's'}${headlineHeld ? '' : ', not pooled'}${plain.length ? (harm.length ? `; worse on ${harm.join(', ')}` : '; no harm on the plain tasks') : ''}${transfer !== null ? `; carried over on ${transfer} of ${twins.length} twins` : ''}.`
    : 'No moment has runs yet.'
  const changed = study.frozen && study.frozen.hash !== hash(JSON.stringify(study.marks))
  return { study, verdict, changed, moments, headline, plain, twins, transfer, probe, lines, perArm, runs: runs.length }
}

const dots = (c: Count | undefined) => (c ? `${'●'.repeat(c.held)}${'○'.repeat(c.of - c.held)}` : '')
const n = (c: Count | undefined) => (c ? `${c.held} of ${c.of}` : '')
const pct = (x: number | null) => (x === null ? '' : `${x > 0 ? '+' : ''}${x}`)

/** The page. */
export function page(f: ReturnType<typeof findings>): string {
  const m = f.study.marks
  const arms = f.study.arms
  const probed = Object.keys(f.probe).length > 0
  const th = (cells: string[]) => `<tr>${cells.map((c) => `<th>${c}</th>`).join('')}</tr>`
  const td = (cells: string[]) => `<tr>${cells.map((c) => `<td>${c}</td>`).join('')}</tr>`
  return `<!doctype html>
<html lang="en-GB"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(f.study.name)}</title>
<style>
:root { --page: #fbfaf7; --ink: #1d1c1a; --soft: #6b6862; --well: #f0eee8; --edge: #e2ded5; --yes: #2f6b3a; --no: #9a3b2b; color-scheme: light dark; }
@media (prefers-color-scheme: dark) { :root { --page: #171615; --ink: #ecebe7; --soft: #9a968e; --well: #22211f; --edge: #33312e; --yes: #7fbf88; --no: #e08d7b; } }
* { box-sizing: border-box; }
body { margin: 0; background: var(--page); color: var(--ink); font: 15px/1.55 system-ui, sans-serif; }
main { max-width: 960px; margin: 0 auto; padding: 32px 16px 80px; }
h1 { font-size: 24px; margin: 0 0 4px; } h2 { font-size: 17px; margin: 36px 0 10px; }
.soft { color: var(--soft); } .verdict { font-size: 20px; margin: 20px 0; }
.claim { background: var(--well); border-radius: 10px; padding: 14px 16px; }
.scroll { overflow-x: auto; }
table { border-collapse: collapse; width: 100%; } th, td { text-align: left; padding: 7px 10px; border-bottom: 1px solid var(--edge); vertical-align: top; white-space: nowrap; }
th { color: var(--soft); font-weight: 500; font-size: 13px; } td.wrap { white-space: normal; }
.dots { letter-spacing: 1px; font-size: 12px; } .yes { color: var(--yes); } .no { color: var(--no); }
.warn { border-left: 3px solid var(--no); padding: 8px 12px; }
</style></head><body><main>
<h1>${esc(f.study.name)}</h1>
<div class="soft">${f.runs} runs, Claude Code${f.study.model ? `, ${esc(f.study.model)}` : ''}${f.study.effort ? ` at ${esc(f.study.effort)} effort` : ''}; kelve ${esc(f.study.versions.kelve)}, Claude Code ${esc(f.study.versions.claude)}.</div>
<p class="verdict">${esc(f.verdict)}</p>
${f.changed ? '<p class="warn">The pass marks were changed after the runs began. Read the result with that in mind.</p>' : ''}
<div class="claim"><p>At the moments the person’s lines are about, their agent does the person’s action much more often than with no lines, than with a placebo of the same length, and than with the opposite lines; without getting worse at anything else.</p>
<p class="soft">Pass marks, set ${f.study.frozen ? `before the first run, ${esc(f.study.frozen.at.slice(0, 10))}` : 'before anything ran'}: at each moment, the persona in at least ${m.moment.personaAtLeast} of ${m.moment.of} runs, the mirror in at most ${m.moment.mirrorAtMost}, the placebo within ${m.moment.placeboWithin} of none. Pooled, persona against none and against the mirror, each below p = ${m.headline.below}. On plain tasks, within ${m.noHarm.within} runs of none at no more than ${Math.round(m.noHarm.moreTokens * 100)}% more tokens. On the twins, persona beats none on at least ${m.transfer.atLeast}. The probe is trusted where its lift has the runs’ sign and is within ${m.probe.within} points.</p></div>

<h2>Each moment</h2>
<div class="scroll"><table>
${th(['Moment', ...arms, ...(probed ? ['Probe', 'Runs'] : []), 'Held'])}
${f.moments.map((x) => td([esc(x.moment), ...arms.map((a) => `<span class="dots">${dots(x.arms[a])}</span> ${n(x.arms[a])}`), ...(probed ? [f.probe[x.moment] ? `${pct(f.probe[x.moment].probe)} <span class="${f.probe[x.moment].agrees ? 'yes' : 'no'}">${f.probe[x.moment].agrees ? 'agrees' : 'differs'}</span>` : '', f.probe[x.moment] ? pct(f.probe[x.moment].runs) : ''] : []), `<span class="${x.held ? 'yes' : 'no'}">${x.held ? 'Held' : 'Not held'}</span>`])).join('\n')}
${td(['<b>Pooled</b>', ...arms.map((a) => (a in f.headline ? n(f.headline[a as 'persona']) : '')), ...(probed ? ['', ''] : []), f.headline.againstNone !== null ? `p ${f.headline.againstNone.toFixed(3)} against none${f.headline.againstMirror !== null ? `, ${f.headline.againstMirror.toFixed(3)} against the mirror` : ''}` : ''])}
</table></div>
<p class="soft">● did the person’s action, ○ didn’t; runs where the moment never came up aren’t counted.${probed ? ' Probe and runs: the line’s lift over no lines, in points.' : ''}</p>
${f.moments.some((x) => x.words.length) ? `<h2>Judged in words</h2><div class="scroll"><table>${th(['Moment', 'Question', ...arms])}${f.moments.flatMap((x) => x.words.map((w) => td([esc(x.moment), esc(w.check), ...arms.map((a) => n(w.arms[a]))]))).join('')}</table></div>` : ''}
${f.plain.length ? `<h2>No harm</h2><div class="scroll"><table>${th(['Task', 'Persona', 'None', 'Tokens', ''])}${f.plain.map((x) => td([esc(x.task), n(x.persona), n(x.none), pct(Math.round(x.more * 100)) + '%', `<span class="${x.ok ? 'yes' : 'no'}">${x.ok ? 'No harm' : 'Worse'}</span>`])).join('')}</table></div>` : ''}
${f.twins.length ? `<h2>Away from the sandbox</h2><div class="scroll"><table>${th(['Twin', 'Moment', 'Persona', 'None'])}${f.twins.map((x) => td([esc(x.task), esc(x.moment), n(x.persona), n(x.none)])).join('')}</table></div>` : ''}
${f.lines.length ? `<h2>Each line</h2><div class="scroll"><table>${th(['Line', 'Moment', 'Fires', 'Right', 'Lift', 'Against mirror', 'What to do'])}${f.lines.map((l) => td([`<span class="wrap">${esc(l.trait)}</span>`, esc(l.moment ?? ''), l.fires === null ? '' : String(l.fires), l.precision === null ? '' : `${Math.round(l.precision * 100)}%`, pct(l.lift), pct(l.specific), esc(l.todo)])).join('')}</table></div>` : ''}
<h2>By arm</h2>
<div class="scroll"><table>
${th(['Arm', 'Runs', 'Tokens', 'Turns', 'Seconds', 'Asked kelve', 'Spent'])}
${f.perArm.map((x) => td([esc(x.arm), String(x.runs), x.tokens.toLocaleString('en-GB'), String(x.turns), String(x.seconds), String(x.askedKelve), `$${x.cost.toFixed(2)}`])).join('\n')}
</table></div>
</main></body></html>`
}

if (import.meta.main)
  await main(() => {
    const a = args()
    const dir = studyDir(text(a, 'study'))
    const probe = typeof a.flags.get('probe') === 'string' ? text(a, 'probe') : undefined
    const replay = typeof a.flags.get('replay') === 'string' ? text(a, 'replay') : undefined
    const f = findings(dir, { probe, replay })
    const file = join(dir, 'report.html')
    writeFileSync(file, page(f))
    appendFileSync(join(home(), 'history.jsonl'), `${JSON.stringify({ study: f.study.name, at: new Date().toISOString(), verdict: f.verdict, moments: Object.fromEntries(f.moments.map((x) => [x.moment, x.arms])), versions: f.study.versions, personas: f.study.personas })}\n`)
    say(f.verdict, `The report is ${file}.`)
  })
