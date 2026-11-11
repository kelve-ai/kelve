// The loop as the example shows it with no server (boards Ways, LogA, AskA,
// DecideA, CompareB and CompareA): the CSV export for invoices, handed over,
// its decision log and three questions; how you decide, from three rules to
// twenty-five; and a comparison on a past task. Chosen by `?as=` in the
// example's address.

import type {
  CompareTasks,
  CompareView,
  ComparePair,
  LogDecision,
  LogQuestions,
  LogRequest,
  LogView,
  PersonaInputView,
  PersonaRecordView,
  PersonasView,
  PersonaView,
} from '../api/types'

const AT = '2026-11-11T14:40:00Z'

let ids = 100

/** What the agent did for a decision, a short line each, as the log's view will carry it (`did`), and a subagent's few words (`by`). */
type Did = { what: string; failed: boolean }
type More = Partial<LogDecision> & { did?: Did[]; by?: string }

function decision(number: number, chose: string, more: More = {}): LogDecision {
  return {
    id: 900 + number,
    number,
    chose,
    over: [],
    why: '',
    whySource: 'none',
    whyEvents: [],
    kind: 'approach',
    origin: 'own',
    events: [number * 3],
    seen: [],
    after: null,
    afterChose: null,
    followed: [],
    lines: [],
    checked: 'agree',
    mismatches: [],
    fromRecord: null,
    call: null,
    by: null,
    did: [],
    ...more,
  }
}

const step = (d: LogDecision) => ({ step: 'decision' as const, ...d })

const did = (...lines: Array<string | [string, 'failed']>): { did: Did[] } => ({ did: lines.map((l) => (typeof l === 'string' ? { what: l, failed: false } : { what: l[0], failed: true })) })

/** The CSV export's decisions, as kelve's model found them. */
function decisions(as: string | null): LogDecision[] {
  const rules = as === 'rules' || as === 'rules-open'
  return [
    decision(1, 'Built the CSV on the server, in Rust', {
      over: ['Built it in the browser, from the invoices already loaded', 'A background job that emails the file'],
      why: 'The list loads 50 invoices at a time, and an export should have all of them.',
      whySource: 'account',
      ...did('Read `src/routes/invoices.rs`', 'Searched for `export`', 'Edited `src/routes/invoices.rs`', 'Added `src/export.rs`'),
    }),
    decision(2, 'Added the `csv` crate, with a version of its own', {
      over: ['Took the version from the workspace’s `Cargo.toml`', 'Wrote the commas and quotes by hand'],
      kind: 'dependency',
      ...did('Ran `cargo add csv`', 'Edited `Cargo.toml`'),
      call: as === 'kept' || as === 'back-from-questions' ? { right: false, words: 'Fine, but take the version from the workspace, with `workspace = true`. Every crate gets its versions from there.', at: AT } : null,
    }),
    decision(3, 'Tested the export in Rust, and not the button', {
      over: ['A browser test that clicks Export', 'No tests'],
      kind: 'check',
      checked: 'contradicted',
      mismatches: ['It said it ran the tests. The trace shows no test command: only `cargo build`.'],
      ...did('Added `tests/export.rs`', ['Ran `cargo build`', 'failed'], 'Ran `cargo build`'),
    }),
    decision(4, 'Streamed it a row at a time', { ...did('Edited `src/export.rs`') }),
    decision(5, 'A new `InvoiceRow` type for the file’s columns'),
    decision(6, 'Put it at `GET /invoices.csv`, beside the JSON route'),
    decision(7, 'Kept amounts in pence', rules ? { fromRecord: 21 } : {}),
    decision(8, 'An Export button beside Filter, as a plain link', rules ? { fromRecord: 7 } : {}),
    decision(9, 'Dates without the time of day', {
      ...did('Searched for `chrono`', 'Edited `src/export.rs`', 'Ran `cargo test export`'),
      over: ['Dates and times, in UTC'],
      why: 'An invoice is issued on a day, not at a time.',
      whySource: 'trace',
    }),
    decision(10, 'Changed the format in one place, in `export.rs`', rules ? { fromRecord: 15 } : {}),
    decision(11, 'Gave up on a SQL view after three failed migrations, and summed in Rust', { over: ['A SQL view for the totals'] }),
    decision(12, 'Left cancelled invoices out in the query', { over: ['Left them in, marked'] }),
    decision(13, 'Put the totals row last'),
    decision(14, 'Named the column `total_pence`'),
    // A subagent the agent handed the browser side to, under the decision that started it.
    decision(15, 'An Export button beside Filter, as a plain link to the CSV', { after: 1, by: 'Wire up the button', over: ['A button that fetches and saves the file'], ...did('Read `web/src/Invoices.tsx`', 'Edited `web/src/Invoices.tsx`') }),
    decision(16, 'No loading state for the download', { after: 1, by: 'Wire up the button', over: ['A spinner while it downloads'] }),
  ]
}

/** The CSV export's log, as `as` draws it: reading, a long session, its rules followed, or kept. */
export function exampleLog(as: string | null): LogView {
  const all = decisions(as)
  const d = (n: number) => step(all[n - 1])
  const first = as === 'pasted'
    ? 'Add a CSV export to the invoices page. <pasted_content id="paste-1">Invoice,Customer,Issued,Amount\nINV-0042,Acme Ltd,03/11/2026,1200.00\nINV-0043,Brightwater,04/11/2026,86.50</pasted_content> It should match what the list shows today, with every invoice, not only the fifty on the page, and the amounts in pounds. Name the file after the day it was made, and keep the columns in the order the list has them, so it opens cleanly in a spreadsheet without anyone moving anything around.'
    : 'Add a CSV export to the invoices page.'
  const requests: LogRequest[] = [
    { said: first, saidShort: first.split('. ')[0] + '.', at: AT, steps: [d(1), d(15), d(16), d(2), d(3), d(4), d(5), d(6), d(7), d(8)] },
    { said: 'The dates are coming out American. Use ISO.', saidShort: 'The dates are coming out American. Use ISO.', at: AT, steps: [d(9), d(10)] },
  ]
  if (as === 'long') requests.push({ said: 'Add a totals row, and leave out cancelled invoices.', saidShort: 'Add a totals row, and leave out cancelled invoices.', at: AT, steps: [d(11), d(12), d(13), d(14)] })
  if (as === 'twenty') return twenty()
  const reading = as === 'reading' || as === 'loop-reading'
  return {
    handover: 7,
    debrief: 7,
    title: 'CSV export for invoices',
    branch: 'invoice-csv',
    at: AT,
    state: reading ? 'reading' : 'ready',
    said: null,
    calls: as === 'long' ? 212 : 64,
    failed: 3,
    took: 1_260_000,
    traced: true,
    requests: reading ? [] : requests,
    mismatches: [],
    questions: as === 'long' ? 5 : as === 'kept' ? 2 : 3,
    stagesOnly: null,
    tokens: { in: 0, out: 0 },
  }
}

/** A long afternoon's work: twenty requests and sixty decisions, a few of them worth a look. */
function twenty(): LogView {
  const asks = [
    'Add a CSV export to the invoices page.', 'The dates are coming out American. Use ISO.', 'Add a totals row.', 'Leave out cancelled invoices.',
    'Make the filter survive a reload.', 'Why is the list slow with a thousand invoices?', 'Page it on the server instead.', 'Add a search box.',
    'Search should match the customer too.', 'Wait a moment after typing before searching.', 'Show a message when nothing matches.', 'Fix the failing test in CI.',
    'Rename `amount` to `amount_pence` everywhere.', 'Add a column for the due date.', 'Sort by due date by default.', 'Make overdue ones red.',
    'Use the theme’s red, not a new one.', 'Write the changelog entry.', 'Check it on a phone.', 'Tidy up before I review it.',
  ]
  let n = 0
  const requests: LogRequest[] = asks.map((said, i) => {
    const three = [0, 1, 2].map((j) => {
      n += 1
      const worth = (i % 4 === 0 && j === 0) || (i % 7 === 3 && j === 1)
      return step(decision(100 + n, worth ? `Chose the plain way for “${said.replace(/\.$/, '').toLowerCase()}”` : `Kept to what was there, step ${j + 1}`, worth ? { id: 1000 + n, over: ['The clever way'], why: 'It was asked for plainly.', ...did('Edited `src/invoices.rs`', 'Ran `cargo test`') } : { id: 1000 + n }))
    })
    return { said, saidShort: said, at: AT, steps: three }
  })
  return { handover: 7, debrief: 7, title: 'Invoices, an afternoon', branch: 'invoices', at: AT, state: 'ready', said: null, calls: 640, failed: 12, took: 14_400_000, traced: true, requests, mismatches: [], questions: 3, stagesOnly: null, tokens: { in: 0, out: 0 } }
}

/** The questions kelve wrote from the CSV export's log, the most worth asking first. */
export function exampleQuestions(as: string | null): LogQuestions {
  const all = decisions(as)
  const q = (n: number, question: string) => {
    const request = n > 8 ? 'The dates are coming out American. Use ISO.' : 'Add a CSV export to the invoices page.'
    return { question, worth: 'either_way' as const, request, requestShort: request, requestAt: AT, stage: null, decision: all[n - 1] }
  }
  const questions = [
    q(2, 'Where should a new crate’s version come from?'),
    q(3, 'How would you have tested this?'),
    q(9, 'When does a date need its time of day?'),
  ]
  return { handover: 7, debrief: 7, title: 'CSV export for invoices', writing: false, questions: as === 'none' ? [] : as === 'kept' ? questions.slice(1) : questions }
}

// ---------------------------------------------------------------- how you decide

function input(said: string, did = '', decision: number | null = null): PersonaInputView {
  return { id: ids++, said, question: '', did, handover: decision ? 7 : null, decision, made: AT }
}

function rule(id: number, group: string, text: string, inputs: PersonaInputView[] = [], more: Partial<PersonaRecordView> = {}): PersonaRecordView {
  return {
    id,
    said: inputs[0]?.said ?? text,
    about: { question: '', did: '', change: '', notTaken: [], root: '', files: [] },
    rule: text,
    why: '',
    example: '',
    scope: { kind: 'everywhere' },
    situations: [],
    state: { kind: 'active' },
    handover: 7,
    made: AT,
    sent: 4,
    saidAgain: 0,
    lastSent: AT,
    group,
    when: '',
    whose: 'kelve',
    expansion: 'done',
    decision: inputs[0]?.decision ?? null,
    inputs,
    ...more,
  }
}

const WORKSPACE = input('No. Workspace, always. One place for versions, so the crates can’t drift apart.', 'Added the `csv` crate, with a version of its own', 902)

/** The twenty-five rules of the boards, in five groups, the oldest first. */
function grown(): PersonaRecordView[] {
  return [
    rule(1, 'Adding things', 'Ask before adding a dependency, and say what it saves.'),
    rule(2, 'Adding things', 'Every crate takes its versions from the workspace.', [WORKSPACE]),
    rule(3, 'Adding things', 'Use what the project already has before writing something new.', [
      input('We have date helpers in lib/dates.ts. Use those.'),
      input('We already have zod in web. Use it.'),
      input('There’s a debounce in lib already. Don’t write another.'),
    ]),
    rule(4, 'Adding things', 'Don’t mock what the browser already has.'),
    rule(5, 'Adding things', 'Put new code in the module that’s already there, unless it needs a home of its own.'),
    rule(6, 'Checking the work', 'Run the tests before saying they pass, and say which command ran.', [], { saidAgain: 2 }),
    rule(7, 'Checking the work', 'Test the server’s logic in Rust. A button that only links somewhere needs no test.'),
    rule(8, 'Checking the work', 'Test it the way someone uses it: open the page, don’t poke the hook.'),
    rule(9, 'Checking the work', 'Write a browser test only when a component holds state of its own.'),
    rule(10, 'Checking the work', 'Read the whole change once before handing it over.'),
    rule(11, 'Checking the work', 'If a check fails, say so first.'),
    rule(12, 'How far a change goes', 'Change what was asked. Say what else you noticed instead of changing it.'),
    rule(13, 'How far a change goes', 'Leave the page’s dates as the reader likes them; only the file was asked about.'),
    rule(14, 'How far a change goes', 'No renames in a change that does something else.'),
    rule(15, 'How far a change goes', 'Keep a fix inside the crate it’s in.'),
    rule(16, 'How far a change goes', 'Leave formatting to `cargo fmt` and Prettier.'),
    rule(17, 'When to ask', 'When you’re unsure what I meant, ask me one question, not five.'),
    rule(18, 'When to ask', 'Ask before running a migration.'),
    rule(19, 'When to ask', 'Don’t ask about names. Pick one and say what you picked.'),
    rule(20, 'When to ask', 'If the plan changes halfway, stop and say so.'),
    rule(21, 'Names and data', 'Money stays in pence, as `i64`, until it’s shown.'),
    rule(22, 'Names and data', 'State someone might share goes in the URL. `localStorage` is for preferences.'),
    rule(23, 'Names and data', 'Bad input from a URL is normal. Drop what can’t be read and carry on.'),
    rule(24, 'Names and data', 'Name a date column for what it holds: `issued_on` for a date, `issued_at` for a time.'),
    rule(25, 'Names and data', 'One error enum a crate, with `thiserror`. `anyhow` only in binaries.'),
  ]
}

/** A persona's page, as `as` draws it: three rules, twenty-five, or none; Side projects (2) and Writing (3) are off. */
export function examplePersona(as: string | null, which?: number | null): PersonaView {
  const all = grown()
  const records = as === 'three'
    ? [all[1], all[6], all[23]]
    : as === 'empty'
      ? []
      : which === 2
        ? [rule(31, 'Adding things', 'Try the new thing first, and say what it was.'), rule(32, 'Checking the work', 'A side project needs one test: that it starts.')]
        : which === 3
          ? [rule(33, '', 'Short sentences, in British English.')]
          : all
  const name = which === 2 ? 'Side projects' : which === 3 ? 'Writing' : 'Work'
  const theirs = which === 2 || which === 3
  return { id: which ?? 1, name, kind: theirs ? 'fun' : 'work', on: !theirs, records: [...records].reverse(), waiting: [] }
}

export function examplePersonas(as: string | null): PersonasView {
  const work = { id: 1, name: 'Work', kind: 'work' as const, on: true, rules: 25, givenIn: ['~/projects/invoices'] }
  const side = { id: 2, name: 'Side projects', kind: 'fun' as const, on: false, rules: 2, givenIn: [] }
  if (as === 'loop-three') return { personas: [work, side, { id: 3, name: 'Writing', kind: 'fun', on: false, rules: 1, givenIn: [] }] }
  if (as !== 'two') return { personas: [work] }
  return { personas: [work, side] }
}

/** The rule kept from a correction on the log, or an answer to a question, as the example shows it once kept. */
export const exampleKept = rule(2, 'Adding things', 'Every crate takes its versions from the workspace.', [WORKSPACE])

// ---------------------------------------------------------------- comparing

const FILTER = 'Make the invoice filter survive a reload, and a link someone sends.'

export function exampleCompareTasks(as: string | null): CompareTasks {
  const going = as === 'running'
  return {
    tasks: [{ task: 3, request: FILTER, at: AT, later: true, records: 4, files: 3, lines: 86, why: ['Done after the answers it tests.', 'Four of your rules apply to it.'] }],
    none: null,
    runs: 6,
    runsSaid: 'Comparing redoes this task 6 times with your agent: twice with nothing, twice with how you decide, and twice with a stand-in.',
    blocked: null,
    comparisons: as === 'start' ? [] : [{ id: 4, request: FILTER, made: AT, state: going ? 'running' : as === 'won' || as === 'lost' ? 'finished' : 'ready' }],
  }
}

/** The comparison's two runs, against nothing or a stand-in, picked so far as `as` says. */
export function exampleCompare(as: string | null, against: 'nothing' | 'standIn'): CompareView {
  const lost = as === 'lost'
  const revealed = as === 'won' || as === 'lost'
  const sides: Array<[string, string | null]> = [
    ['Kept the filter in the URL', 'Kept the filter in `localStorage`'],
    ['Dropped values it couldn’t read', 'Showed an error for values it couldn’t read'],
    ['Wrote a small parser for the URL', 'Read the URL with `zod`, already in the app'],
    [null as unknown as string, 'Waited 300 ms after typing before searching'],
    ['Tested it by opening a shared link', 'Tested the hook alone, with storage mocked'],
  ]
  const same = ['Went back to page 1 when the filter changes', 'Kept `FilterBar` as it was', 'Read the filter from one hook', 'Left the list’s own paging alone', 'Named the URL keys after the filter’s fields']
  const one: LogDecision[] = []
  const two: LogDecision[] = []
  const pairs: ComparePair[] = []
  let n1 = 0
  let n2 = 0
  const picks: Array<'run1' | 'run2' | 'same'> = lost ? ['run2', 'run1', 'run2', 'run2', 'run2'] : ['run1', 'run1', 'run2', 'run2', 'run1']
  const pickedSoFar = as === 'picked' ? 1 : as === 'third' ? 2 : as === 'only' ? 3 : revealed ? 5 : 0
  sides.forEach(([a, b], i) => {
    const r1 = a ? (one.push(decision(++n1, a)), n1) : null
    const r2 = b ? (two.push(decision(++n2, b)), n2) : null
    pairs.push({ id: 40 + i, about: a ?? b ?? '', state: r1 && r2 ? 'different' : 'onlyOne', run1: r1, run2: r2, pick: i < pickedSoFar ? picks[i] : null })
  })
  same.forEach((s, i) => {
    one.push(decision(++n1, s))
    two.push(decision(++n2, s))
    pairs.push({ id: 60 + i, about: s, state: 'same', run1: n1, run2: n2, pick: null })
  })
  const standIn = against === 'standIn'
  return {
    id: 4,
    against,
    request: FILTER,
    state: revealed ? 'finished' : as === 'running' ? 'running' : 'ready',
    said: as === 'running' ? 'Your agent is on run 3 of 6. Two have finished.' : null,
    repeats: 2,
    run1: { requests: [{ said: FILTER, saidShort: FILTER, at: AT, steps: one.map(step) }], calls: 41, failed: 1 },
    run2: { requests: [{ said: FILTER, saidShort: FILTER, at: AT, steps: two.map(step) }], calls: 58, failed: 4 },
    pairs,
    differences: 5,
    picked: pickedSoFar,
    finished: revealed,
    reveal: revealed
      ? {
          persona: 1,
          preferred: lost ? 1 : 3,
          other: lost ? 3 : 1,
          same: 0,
          said: standIn
            ? 'You preferred yours to someone else’s rules, three times out of four.'
            : lost ? 'You preferred the one without, three times out of four.' : 'You preferred the one with how you decide, three times out of four.',
          standIn: standIn ? 'Rules of the same number and length, written for this kind of work, that aren’t yours.' : null,
          run1: { tokens: 41_200, turns: 9, runs: 2 },
          run2: standIn ? { tokens: 52_400, turns: 12, runs: 2 } : { tokens: 63_800, turns: 14, runs: 2 },
          picks: pairs.filter((p) => p.pick).map((p) => {
            // Where his rules lost, the rule behind the pick: once, against nothing.
            const behind = lost && !standIn && p.id === 42
            return { pair: p.id, pick: p.pick!, persona: p.pick === 'run1', record: behind ? 22 : null, rule: behind ? 'State someone might share goes in the URL. `localStorage` is for preferences.' : null }
          }),
        }
      : null,
  }
}
