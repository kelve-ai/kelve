// The example's skills, as the skills pages fetch them: Sam's Rust, which
// has a part of every state, How you work, Words, a procedure for adding a
// flag, the fetch project's own, and a suggested skill. With `as=empty`
// there are none; `as=confirm` draws Rust with three new parts not checked
// yet, and Check Rust; `as=waiting` while they wait for your agent's word
// on what to look for, `as=no-agent` when kelve doesn't start your agent for
// checks, `as=sign-in` when Claude Code's command line isn't signed in, so
// the check waits for the person, `as=running` while kelve checks them,
// `as=comparing` once the runs are done, and `as=stopping` from the moment
// the check is stopped till its runs are gone; `as=verdicts`
// draws a part of each of the six verdicts, each saying what it was checked
// with, one no longer sent, and one cut off mid-sentence.

import { VERDICT_WORDS } from '../ui/partWords'
import { EXAMPLE_NEEDS } from './agent'
import { type ExampleAnswer, looked } from './teach'
import type { CheckVerdict, PartAskView, PartCheck, SkillItem, SkillKind, SkillPartView, SkillSectionView, SkillView, SkillsView, SuggestedSkill, WorkKind } from '../api/types'

type Part = { md: string; check?: PartCheck; hint?: string; progress?: [number, number]; failed?: [string, string]; kept?: boolean; held?: number; real?: string; missed?: string; verdict?: [CheckVerdict, string, string?]; notSent?: boolean; uncheckable?: string; partial?: string; with?: string; ask?: PartAskView; id?: number }

/** The state a verdict leaves a part in, as kelve keeps it. */
const STATE_OF: Record<CheckVerdict, PartCheck> = { changes: 'works', alreadyDoes: 'noDifference', noClearChange: 'noDifference', notTakenUp: 'failed', worse: 'failed', notEnough: 'notChecked' }
type Section = { title: string; parts: Part[] }

const KINDS: Record<string, 'howYouLikeIt' | 'steps' | 'watchOutFor'> = {
  'How you like it': 'howYouLikeIt',
  Steps: 'steps',
  'Watch out for': 'watchOutFor',
}

/** A heading as kelve knows a part by. */
const key = (name: string, md: string) => `${name}#${md.split('\n')[0].replace(/^### /, '').replace(/^\d+\.\s+/, '').toLowerCase()}`

/** A skill's SKILL.md, written from its parts, with the line each part's heading is on. */
function skill(id: string, name: string, title: string, intro: string, description: string, kind: SkillKind, work: WorkKind | null, sections: Section[], project: string | null = null): SkillView {
  const lines = ['---', `name: ${name}`, `description: ${description}`, '---', '', `# ${title}`, '', intro, '']
  const views: SkillSectionView[] = sections.map((sec) => {
    lines.push(`## ${sec.title}`, '')
    const parts: SkillPartView[] = sec.parts.map((p) => {
      const line = lines.length + 1
      lines.push(...p.md.split('\n'), '')
      return {
        id: p.id ?? null,
        key: key(name, p.md),
        heading: p.md.split('\n')[0].replace(/^### /, ''),
        markdown: p.md,
        line,
        check: p.check ?? (p.verdict ? STATE_OF[p.verdict[0]] : 'notChecked'),
        kept: p.kept ?? false,
        hint: p.hint ?? '',
        progress: p.progress ? { done: p.progress[0], of: p.progress[1] } : null,
        failed: p.failed ? { what: p.failed[0], wording: p.failed[1] } : null,
        held: p.held ?? 0,
        missed: p.missed ? 1 : 0,
        real: p.missed ? { line: `Missed last time, in ${p.missed}`, missed: true } : p.real ? { line: p.real, missed: false } : null,
        evidence: [],
        verdict: p.verdict ? { verdict: p.verdict[0], words: VERDICT_WORDS[p.verdict[0]], line: p.verdict[1], used: p.verdict[2] ?? null, partial: p.partial ?? null, checkedWith: p.with ?? null, at: '2026-11-09T15:00:00Z' } : null,
        sent: !p.notSent,
        uncheckable: p.uncheckable ?? null,
        ask: p.ask ?? null,
      }
    })
    return { title: sec.title, kind: KINDS[sec.title] ?? null, parts }
  })
  while (lines[lines.length - 1] === '') lines.pop()
  const unchecked = views.flatMap((s) => s.parts).filter((p) => p.check === 'notChecked' && !p.uncheckable)
  return {
    id,
    name,
    title,
    intro,
    description,
    kind,
    work,
    project,
    markdown: `${lines.join('\n')}\n`,
    sections: views,
    lines: lines.length,
    mostLines: 150,
    waiting: [],
    problems: [],
    // How you work is never checked: nothing is offered.
    offer: name === 'everywhere' ? { parts: [], tasks: 6, runs: 0, when: 'ask', left: 40, waiting: 0, held: null } : { parts: unchecked.map((p) => ({ key: p.key, heading: p.heading })), tasks: 6, runs: unchecked.length * 13, when: 'ask', left: 40, waiting: 0, held: null },
    running: null,
    // Rust has questions from your work waiting: Teach Rust.
    teach: name === 'rust',
  }
}

/** What a verdict was checked with, as its margin says it, quietly. */
const WITH = 'Checked with Claude Code on Sonnet 5.5'

const ERRORS = '### Errors are one enum, with a message for each\n\nA string passed around loses what went wrong. `Display` turns each variant into a sentence a person can act on.\n\n```rust\npub enum FetchError {\n    Timeout,\n    Status(u16),\n}\n```'
const EXIT = '### Bad arguments exit 1, the tool’s own failures exit 2\n\nSo scripts can tell “you called it wrong” from “it broke”.'
const DURATION = '### A duration is a Duration, never a bare number\n\nA `u64` doesn’t say whether it means seconds or milliseconds.'
const ASYNC = '### Never block inside async code\n\nA `std::fs` call in an `async fn` stalls every other task on its thread. Use `tokio::fs`.'

function rust(as: string | null): SkillView {
  const intro = 'Rust that fails clearly and reads plainly, in any project.'
  const description = 'How Sam wants Rust written. Use when reading, writing or reviewing Rust.'
  if (as === 'confirm' || as === 'running' || as === 'comparing' || as === 'waiting' || as === 'no-agent' || as === 'sign-in' || as === 'stopping') {
    const now: Part = as === 'running' || as === 'comparing' ? { md: '', check: 'checking', progress: [1, 2] } : as === 'confirm' || as === 'stopping' ? { md: '' } : { md: '', check: 'waiting', progress: [0, 2] }
    const view = skill('rust', 'rust', 'Rust', intro, description, 'like', 'rust', [
      {
        title: 'How you like it',
        parts: [{ md: ERRORS, verdict: ['changes', 'Your agent did it with the part and not without it, on 4 of 4 past tasks.'] }, { ...now, md: EXIT }, { ...now, md: DURATION }, { ...now, md: ASYNC }],
      },
    ])
    if (as === 'running') view.running = { parts: 3, done: 5, runs: 12, stage: 'checking', quiet: false, agent: true, needs: null }
    if (as === 'comparing') view.running = { parts: 3, done: 12, runs: 12, stage: 'comparing', quiet: false, agent: true, needs: null }
    if (as === 'waiting' || as === 'no-agent') view.running = { parts: 3, done: 0, runs: 12, stage: 'waiting', quiet: false, agent: as === 'waiting', needs: null }
    // Waiting for the person: their agent's command line isn't signed in.
    if (as === 'sign-in') view.running = { parts: 3, done: 0, runs: 0, stage: 'waiting', quiet: false, agent: true, needs: EXAMPLE_NEEDS }
    // Stopped, its runs still ending: its parts aren't being checked any more.
    if (as === 'stopping') view.running = { parts: 0, done: 0, runs: 0, stage: 'stopping', quiet: false, agent: true, needs: null }
    return view
  }
  if (as === 'verdicts') {
    return skill('rust', 'rust', 'Rust', intro, description, 'like', 'rust', [
      {
        title: 'How you like it',
        parts: [
          { md: '### Walking directories\n\n`walkdir` with `max_depth`, for less code to get wrong.', with: WITH, verdict: ['changes', 'Your agent did it with the part and not without it, on 4 of 4 past tasks.', 'It loaded the skill in every run with it (4).'] },
          { md: '### Blocking work in async code\n\n`spawn_blocking`, with a process-wide `static` behind a `Mutex`, because', uncheckable: 'It ends mid-sentence. Finish it, and it can be checked.' },
          { md: ERRORS, with: WITH, verdict: ['noClearChange', 'Different on 1 past task, the same on 3.'] },
          { md: EXIT, with: WITH, verdict: ['notEnough', 'None of your past work so far touches what the part is about. It’s tried again as you work.'] },
          { md: DURATION, with: WITH, verdict: ['worse', 'With it, your agent’s change broke the build or the tests on 2 past tasks, where without it, it didn’t.'], partial: 'Your Cursor account’s own rules and plugins load in both runs: Cursor can’t run without them.' },
        ],
      },
      {
        title: 'Watch out for',
        parts: [
          { md: '### Don’t silence warnings\n\nCI treats them as errors.', with: WITH, verdict: ['notTakenUp', 'With the part, your agent still didn’t do it, on 2 past tasks.', 'It never loaded the skill in the 2 runs with it: the part didn’t reach it.'] },
          { md: '### Never unwrap outside tests\n\nReturn the error instead.', with: WITH, verdict: ['alreadyDoes', 'Without the part, your agent did it anyway, on 2 past tasks.'], notSent: true },
        ],
      },
    ])
  }
  return skill('rust', 'rust', 'Rust', intro, description, 'like', 'rust', [
    {
      title: 'How you like it',
      parts: [
        { md: ERRORS, verdict: ['changes', 'Your agent did it with the part and not without it, on 4 of 4 past tasks.', 'It loaded the skill in every run with it (4).'], real: 'Followed 3 times this week', held: 3 },
        { md: EXIT, check: 'checking', progress: [1, 2] },
        { md: DURATION, real: 'Followed once this week', held: 1 },
        { md: '### Paths are PathBuf, never String\n\nA path that isn’t UTF-8 still opens.', check: 'held', real: 'Followed 2 times this week', held: 2 },
        { md: '### Tests sit beside the code, named as sentences\n\nLike `retries_stop_after_five_tries`, so a failing test says what broke.', verdict: ['notEnough', 'Different with the part on 2 of 2 past tasks so far, and it takes 4. It’s tried again as you work.'], missed: 'Retry failed downloads' },
      ],
    },
    {
      title: 'Watch out for',
      parts: [
        { md: '### Don’t silence warnings\n\nCI treats them as errors.', verdict: ['notTakenUp', 'With the part, your agent still didn’t do it, on 2 past tasks.', 'It never loaded the skill in the 2 runs with it: the part didn’t reach it.'] },
        {
          md: '### Never unwrap outside tests\n\nReturn the error instead.', verdict: ['alreadyDoes', 'Without the part, your agent did it anyway, on 2 past tasks.'], notSent: true,
          // One question under it (board PartHintsAsk): `as=drafting` before its draft, `as=no-agent` with no agent to draft it.
          ask: ASK(),
          // As home's flat result opens it: `#/example/skills/rust?part=2`.
          id: 2,
        },
      ],
    },
  ])
}

/** The answer under the part that changed nothing, as the example's `as` draws it: `as=found`, a `?` line and what came back. */
export function exampleAskAnswer(): ExampleAnswer | null {
  const as = typeof location === 'undefined' ? null : new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')
  if (as !== 'found') return null
  const asked = 'is unwrap fine in a build script'
  return { text: `Only where input comes from outside.\n? ${asked}\n`, taken: false, looks: [looked(asked, 'found')] }
}

/** The one question under the part that changed nothing, as the example's `as` draws it. */
function ASK(): PartAskView {
  const as = typeof location === 'undefined' ? null : new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')
  const question = 'This changed nothing when the error came from a test. When should it apply?'
  if (as === 'drafting') return { id: 7, question, draft: null, drafting: true }
  if (as === 'no-agent') return { id: 7, question, draft: null, drafting: false }
  return { id: 7, question, draft: 'Only where input comes from outside: a file, a request or an argument. `unwrap` in a test, or on a constant, is fine.', drafting: false }
}

// How you work, kept as `everywhere`: never checked, so its parts have no state, and no Check is offered.
const EVERYWHERE = skill('everywhere', 'everywhere', 'How you work', 'How you want your agent to work, whatever the work is.', 'Use always, in any project.', 'like', 'everywhere', [
  {
    title: 'How you like it',
    parts: [
      { md: '### Ask before going further\n\nAsk before changing anything I didn’t ask for, however small it looks.' },
      { md: '### Say what changed and why before handing over\n\nSo the change can be reviewed without reading every line.', real: 'Followed 2 times this week', held: 2 },
    ],
  },
])

const WORDS = skill('words', 'words', 'Words', 'For the words people see in an app.', 'How Sam wants app copy written. Use when writing words people see.', 'like', 'words', [
  {
    title: 'How you like it',
    parts: [
      { md: '### Buttons say what they do\n\nLike “Delete note”, never “OK”.', verdict: ['changes', 'Your agent did it with the part and not without it, on 4 of 4 past tasks.'] },
      { md: '### Errors say what happened and what to do next\n\nIn full sentences.', verdict: ['changes', 'Your agent did it with the part and not without it, on 4 of 5 past tasks.'] },
    ],
  },
])

const FLAG = skill('adding-a-command-line-flag', 'adding-a-command-line-flag', 'Adding a command-line flag', 'In any language.', 'The steps Sam follows to add a flag to a command-line tool. Use when adding a flag.', 'do', null, [
  {
    title: 'Steps',
    parts: [
      { md: '### 1. Add it to the Args struct, with a doc comment\n\nThe comment is what `--help` shows.', verdict: ['changes', 'Your agent did it with the part and not without it, on 4 of 4 past tasks.'] },
      { md: '### 2. Parse it, and test a bad value\n\nName the test for what the person sees.', verdict: ['changes', 'Your agent did it with the part and not without it, on 4 of 5 past tasks.'] },
      { md: '### 3. Add it to the README and the changelog\n\nUnder Unreleased, in a line that says what someone can now do.', verdict: ['changes', 'Your agent did it with the part and not without it, on 4 of 4 past tasks.'] },
    ],
  },
])

const FETCH = skill(
  '12',
  'fetch',
  'fetch',
  'For anyone who works on fetch, and their agents.',
  'How fetch is worked on. Use in the fetch repository.',
  'project',
  null,
  [
    {
      title: 'Watch out for',
      parts: [
        { md: '### The test server runs on port 4810\n\nNever `8080`, which the docs server uses.', verdict: ['changes', 'Your agent did it with the part and not without it, on 4 of 4 past tasks.'] },
        { md: '### Big test files are made, never committed\n\n`make fixtures` makes them.' },
      ],
    },
  ],
  'fetch',
)

/** A skill in the list. */
function item(s: SkillView): SkillItem {
  const parts = s.sections.flatMap((x) => x.parts)
  return {
    id: s.id,
    name: s.name,
    title: s.title,
    kind: s.kind,
    work: s.work,
    project: s.project,
    parts: parts.length,
    failed: parts.filter((p) => p.check === 'failed').length,
    toChoose: 0,
    waiting: parts.some((p) => p.check === 'waiting') && !parts.some((p) => p.check === 'checking'),
    checking: parts.some((p) => p.check === 'checking'),
    followed: parts.some((p) => p.real && !p.real.missed),
  }
}

const RETRY = `---
name: retrying-network-calls
description: How Sam retries calls over the network. Use when a call over the network can fail.
---

# Retrying network calls

## How you like it

### Retry only failures that might pass

Timeouts, dropped connections and server errors often clear up. A 4xx won’t, so don’t retry it.

### Wait twice as long each time, plus a little at random

About 0.5, 1, 2, 4 and 8 seconds, so clients that failed together don’t come back together.

### Stop after five tries, and say why

Report the last error, so whoever runs it isn’t left waiting.

## Watch out for

### A 429 means wait, not stop

Wait at least as long as \`Retry-After\` asks.

### Only retry what’s safe to send twice

A download is. A payment isn’t.
`

function suggested(): SuggestedSkill {
  const lines = RETRY.split('\n')
  const sections: SkillSectionView[] = []
  let at: SkillSectionView | null = null
  lines.forEach((l, i) => {
    if (l.startsWith('## ')) {
      at = { title: l.slice(3), kind: KINDS[l.slice(3)] ?? null, parts: [] }
      sections.push(at)
    }
    if (l.startsWith('### ') && at) {
      const md = `${l}\n\n${lines[i + 2]}`
      at.parts.push({ id: null, key: key('retrying-network-calls', md), heading: l.slice(4), markdown: md, line: i + 1, check: 'notChecked', kept: false, hint: '', progress: null, failed: null, held: 0, missed: 0, real: null, evidence: [], verdict: null, sent: true, uncheckable: null, ask: null })
    }
  })
  return {
    id: '41',
    name: 'retrying-network-calls',
    title: 'Retrying network calls',
    description: 'How Sam retries calls over the network. Use when a call over the network can fail.',
    kind: 'do',
    why: 'A new skill from five of your decisions.',
    markdown: RETRY,
    sections,
    closeTo: null,
  }
}

/** The example's answers for the skills pages. */
export function skillsExample(as: string | null): Record<string, unknown> {
  const r = rust(as)
  const all = [EVERYWHERE, r, WORDS, FLAG, FETCH]
  const list: SkillsView =
    as === 'empty'
      ? { suggested: [], skills: [] }
      : {
          suggested: [{ id: '41', title: 'Retrying network calls' }],
          skills: [FLAG, EVERYWHERE, FETCH, r, WORDS].map(item),
        }
  const out: Record<string, unknown> = { '/api/skills': list, '/api/suggested/41': suggested() }
  for (const s of all) out[`/api/skills/${encodeURIComponent(s.id)}`] = s
  return out
}
