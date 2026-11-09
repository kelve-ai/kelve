// Home, debriefs and their change, as the example shows them with no server
// (boards Home, Debrief and ChangeView): fetch retries failed downloads with
// a growing wait. `#/example/home?as=working|empty|attention` draws home's
// other states, and `?as=today|later|one|sat` the day's sitting from home;
// `#/example/debrief/1` the debrief, `/2` a small one and `/3` a large one,
// `?as=writing|queued|failed|sent` the debrief's other states, and
// `#/example/debrief/today` the day's sitting (board SittingOnePage);
// `#/example/change/1` its change. In kelve, `#/debrief/example` is the same
// debrief, to try. What's done in them changes only what the page shows.

import type {
  CaughtView, CodeFound, CodePlaces, DebriefChangeView, DebriefDiffView, DebriefFolder, DebriefLine, DebriefLineKind, DebriefView,
  DecisionView, EarlierWork, HomeNext, HomeView, IdeaView, SendLine, TaughtPart, TeachingView, TimelineItem, UsedPart,
} from '../api/types'
import { EXAMPLE_FIRST } from './agent'

/** A time today, or `days` before, at `hh:mm`, in this browser's time. */
function at(hhmm: string, days = 0): string {
  const [h, m] = hhmm.split(':').map(Number)
  const d = new Date()
  d.setDate(d.getDate() - days)
  d.setHours(h, m, 0, 0)
  return d.toISOString()
}

// ---------------------------------------------------------------- home

const item = (id: string, kind: TimelineItem['kind'], title: string, when: string, act: TimelineItem['act'], to: string | null, squares: TimelineItem['squares'] = [], note: string | null = null): TimelineItem =>
  ({ id, kind, title, at: when, act, to, squares, note, edit: act === 'undo' ? 1 : null })

const DAYS: HomeView['days'] = [
  {
    label: 'Today',
    items: [
      item('debrief:6', 'debrief', 'Read the timeout from the config file', at('15:20'), 'open', 'debrief/1', [], '1 for Rust'),
      item('added:1', 'skill', 'Added to Rust: bad arguments exit 1, failures exit 2', at('10:42'), 'undo', 'skills/rust'),
      item('debrief:1', 'debrief', 'Retry failed downloads with a growing wait', at('09:52'), 'open', 'debrief/1', [], '2 for Rust, 1 for Tests'),
      item('handover:7', 'small', 'Fixed a typo in the README', at('09:40'), 'debriefIt', null),
      item('debrief:4', 'done', 'Add a --quiet flag to fetch', at('09:15'), 'open', 'debrief/1'),
    ],
  },
  {
    label: 'Yesterday',
    items: [
      item('score:1', 'score', 'Beat a standard agent on 10 of 12 Rust tasks', at('16:30', 1), null, null, [...Array(10).fill('better'), 'same', 'worse']),
      item('part:1', 'part', 'Made itself a party hat', at('14:02', 1), 'tryItOn', 'agent/look'),
      item('made:2', 'skill', 'Started a new skill: Retrying network calls', at('11:20', 1), 'seeIt', 'skills/retrying-network-calls'),
    ],
  },
]

/** Home's one offer a day, and what happened, as board SittingOnePage draws them. */
const TODAY_NEXT: HomeNext = { id: 'today:2026-11-08', kind: 'debrief', title: 'Debrief today’s work', sub: '5 choices I made in 3 pieces of work, the best first.', to: 'debrief/today', alt: 'Not today' }
const SAT_TODAY: HomeView['days'][number] = {
  label: 'Today',
  items: [
    item('debrief:6', 'debrief', 'Read the timeout from the config file', at('15:20'), 'open', 'debrief/1'),
    item('debrief:5', 'debrief', 'Show progress while downloading', at('11:40'), 'open', 'debrief/1'),
    item('debrief:1', 'debrief', 'Retry failed downloads with a growing wait', at('09:52'), 'open', 'debrief/1'),
    item('handover:7', 'small', 'Fixed a typo in the README', at('09:40'), 'debriefIt', null),
  ],
}
const SAT_YESTERDAY: HomeView['days'][number] = {
  label: 'Yesterday',
  items: [
    item('debrief:3', 'done', 'Read the timeout in whole seconds', at('14:05', 1), 'open', 'debrief/1'),
    item('added:1', 'skill', 'Added to Rust: bad arguments exit 1, failures exit 2', at('13:58', 1), 'undo', 'skills/rust'),
  ],
}

const DEBRIEF_NEXT: HomeNext = { id: 'teach:rust:3', kind: 'teach', title: 'Teach Rust', sub: '3 choices from your work. The first: When does a retry crate earn its place over a loop by hand?', to: 'teach/rust', alt: 'Not now' }
const TEACH: HomeView['teach'] = [
  { skill: { name: 'rust', title: 'Rust', new: false }, count: 3, first: 'When does a retry crate earn its place over a loop by hand?' },
  { skill: { name: 'tests', title: 'Tests', new: true }, count: 1, first: 'Where do a module’s tests live?' },
]
const FIRST_CHOICE: NonNullable<HomeView['pick']> = {
  current: null,
  suggested: 'rust',
  kinds: [
    { name: 'rust', label: 'Rust', verified: true, common: true },
    { name: 'typescript', label: 'TypeScript', verified: false, common: true },
    { name: 'python', label: 'Python', verified: false, common: true },
    { name: 'go', label: 'Go', verified: false, common: true },
    { name: 'javascript', label: 'JavaScript', verified: false, common: true },
    { name: 'sql', label: 'SQL', verified: false, common: false },
    { name: 'shell', label: 'Shell', verified: false, common: false },
  ],
}
const METER = '6 parts taught, 3 work. Next, a score you can show anyone.'

/** Home, as the example draws it: `as` picks a state. */
/** The agent's earlier work, before a first debrief. */
const EARLIER: EarlierWork[] = [
  { key: 'against main\n/home/sam/fetch', title: 'Retry failed downloads with a growing wait', sub: 'The retry branch, 6 files', project: 'fetch', at: at('16:40', 1) },
  { key: 'uncommitted\n/home/sam/notes-site', title: 'What isn’t committed yet', sub: 'Not committed yet, 2 files', project: 'notes-site', at: at('10:20') },
  { key: 'commit 3f2a9c1\n/home/sam/notes-site', title: 'Move the build to Vite', sub: 'A commit, 11 files', project: 'notes-site', at: at('14:05', 3) },
]

export function exampleHome(as: string | null): HomeView {
  const base: HomeView = { state: 'normal', name: 'Sam’s agent', status: 'Waiting for you', workingSince: null, moving: 'idle', next: { ...DEBRIEF_NEXT }, days: DAYS, heldLine: 'Followed 4 things you taught it this week.', firstSkill: EXAMPLE_FIRST, meter: METER, earlier: [], teach: TEACH, pick: null }
  // Someone new (board DebriefPerSkill): what to get better at first, then the first debrief, then the first skill.
  const fresh = { ...base, firstSkill: null, meter: null, heldLine: null, teach: [] }
  if (as === 'pick')
    return {
      ...fresh, state: 'empty', status: 'New here', moving: 'wave', days: [], earlier: EARLIER, pick: FIRST_CHOICE,
      next: { id: 'pick-first', kind: 'pick', title: 'What should I get better at first?', sub: 'I looked at your latest work. Pick one, or type another.', to: null, alt: 'Not now' },
    }
  if (as === 'first-ready')
    return {
      ...fresh, firstSkill: { ...EXAMPLE_FIRST, taught: 0, works: 0, held: 0, checking: 0, stage: 'teach', done: 0 },
      meter: 'Nothing taught yet.',
      teach: [{ skill: { name: 'rust', title: 'Rust', new: true }, count: 3, first: 'When does a retry crate earn its place over a loop by hand?' }],
      days: [{ label: 'Today', items: [item('debrief:1', 'debrief', 'Your latest work: the retry branch in fetch', at('11:08'), 'open', 'debrief/1', [], '3 for Rust')] }],
      next: { id: 'teach:rust:3', kind: 'teach', title: 'Start your Rust skill', sub: '3 choices from your latest work. What you add becomes the skill.', to: 'teach/rust', alt: 'Not now' },
    }
  if (as === 'first-pick')
    return {
      ...base,
      next: { id: 'first:agent/score/new:6:3', kind: 'first', title: 'Get a verified score for Rust', sub: 'Secret tasks, done by me and by a standard agent. Hidden tests check both. You see what goes first.', to: 'agent/score/new', alt: 'Not yet' },
    }
  if (as === 'back')
    return {
      ...base,
      next: { id: 'back:1:1', kind: 'check', title: 'See what works', sub: '2 of the 3 Rust parts I checked change what I do. “A duration is a Duration, never a bare number” changed nothing: rewrite it, or let it go.', to: 'skills/rust', alt: 'Later' },
      meter: '8 parts taught, 5 work. Next, a score you can show anyone.',
    }
  if (as === 'first-new')
    return {
      ...base, heldLine: null, state: 'empty', status: 'New here', moving: 'wave', days: [], next: null,
      firstSkill: { ...EXAMPLE_FIRST, taught: 0, works: 0, held: 0, checking: 0, stage: 'teach', done: 0 },
      meter: 'Nothing taught yet. Teach me about Rust in a debrief.',
    }
  if (as === 'empty')
    return {
      ...base, firstSkill: null, meter: null, heldLine: null, state: 'empty', status: 'New here', moving: 'wave', days: [],
      next: { id: 'example', kind: 'debrief', title: 'Try the example', sub: 'Give me something to do, as you usually would, and I’ll show you what I did here. Or see what that looks like first.', to: 'debrief/1', alt: 'Not now' },
    }
  if (as === 'offer' || as === 'earlier') {
    const offer = as === 'offer'
    return {
      ...base, firstSkill: null, meter: null, heldLine: null, state: 'empty', status: 'New here', moving: 'wave', days: [], earlier: EARLIER,
      next: offer
        ? { id: `offer:${EARLIER[0].key}`, kind: 'earlier', title: 'Say yes where you talk to me', sub: 'I asked if I should debrief “Retry failed downloads with a growing wait”, the latest work in fetch. Say yes there, or here.', to: null, alt: 'Not now' }
        : { id: `earlier:${EARLIER[0].key}`, kind: 'earlier', title: 'Debrief the latest work in fetch', sub: '“Retry failed downloads with a growing wait”, yesterday. I write it up in about a minute, then you teach me from the choices in it.', to: null, alt: 'Not now' },
    }
  }
  if (as === 'first-writing')
    return {
      ...base, heldLine: null, state: 'working', status: 'Working', moving: 'work', workingSince: new Date(Date.now() - 48_000).toISOString(),
      firstSkill: { ...EXAMPLE_FIRST, taught: 0, works: 0, held: 0, checking: 0, stage: 'teach', done: 0 }, meter: 'Nothing taught yet.', teach: [],
      days: [{ label: 'Today', items: [item('debrief:1', 'debrief', 'Writing up Retry failed downloads with a growing wait', at('11:08'), 'open', 'debrief/1')] }],
      next: { id: 'writing-first', kind: 'debrief', title: 'Rust, first.', sub: 'I’m going through your latest work for choices worth a rule. About a minute.', to: null, alt: 'Not now' },
    }
  if (as === 'clear') return { ...base, firstSkill: null, meter: null, status: 'All set', next: null, teach: [] }
  // The day's sitting, from home (boards SittingOnePage and SittingParts).
  if (as === 'today') return { ...base, next: { ...TODAY_NEXT }, days: [SAT_TODAY, SAT_YESTERDAY] }
  if (as === 'later')
    return {
      ...base, meter: '8 parts taught, 3 work.',
      next: { ...TODAY_NEXT, id: 'today:2026-11-09', sub: '3 choices I made in 2 pieces of work, the best first.' },
      days: [
        { label: 'Today', items: [item('debrief:8', 'debrief', 'Stream large downloads to disk', at('11:05'), 'open', 'debrief/1'), item('debrief:7', 'debrief', 'Resume a download that was cut off', at('10:20'), 'open', 'debrief/1')] },
        { label: 'Friday 6 November', items: [item('added:3', 'skill', 'Added to Rust: a crate is worth it when two callers need the same limit', at('16:52', 3), 'undo', 'skills/rust'), item('debrief:6', 'debrief', 'Read the timeout from the config file', at('15:20', 3), 'open', 'debrief/1'), item('debrief:5', 'done', 'Show progress while downloading', at('11:40', 3), 'open', 'debrief/1')] },
      ],
    }
  if (as === 'one')
    return {
      ...base,
      next: { id: 'debrief:4', kind: 'debrief', title: 'Debrief Add a --quiet flag to fetch', sub: '1 choice you could teach me from. About a minute.', to: 'debrief/2', alt: 'Not this one' },
      days: [{ label: 'Today', items: [item('handover:7', 'small', 'Fixed a typo in the README', at('09:40'), 'debriefIt', null), item('debrief:4', 'debrief', 'Add a --quiet flag to fetch', at('09:15'), 'open', 'debrief/2')] }, SAT_YESTERDAY],
    }
  if (as === 'sat')
    return {
      ...base, status: 'All set', next: null, meter: '8 parts taught, 3 work.',
      days: [{
        label: 'Today',
        items: [
          item('added:4', 'skill', 'Added to Rust: a crate is worth it when two callers need the same limit', at('16:52'), 'undo', 'skills/rust'),
          item('added:5', 'skill', 'Added to Rust: a loop, not a function that calls itself', at('16:52'), 'undo', 'skills/rust'),
          item('debrief:6', 'debrief', 'Read the timeout from the config file', at('15:20'), 'open', 'debrief/1'),
          item('debrief:5', 'done', 'Show progress while downloading', at('16:51'), 'open', 'debrief/1'),
          item('debrief:1', 'done', 'Retry failed downloads with a growing wait', at('16:51'), 'open', 'debrief/1'),
        ],
      }, SAT_YESTERDAY],
    }
  if (as === 'next')
    return {
      ...base, status: 'All set',
      next: { id: 'jobs:1', kind: 'jobs', title: 'Tell me to do kelve’s jobs', sub: 'Next time I work, I’ll look into your question. To start now, tell me: Do kelve’s jobs.', to: null, alt: 'Later' },
    }
  if (as === 'working')
    return { ...base, state: 'working', status: 'Working', moving: 'work', workingSince: new Date(Date.now() - 252_000).toISOString() }
  if (as === 'attention')
    return {
      ...base, state: 'attention', status: 'Needs you',
      next: { id: 'hook', kind: 'hook', title: 'Put kelve’s hook back', sub: 'It’s gone from Claude Code’s settings, so I can’t send you debriefs.', to: null, alt: 'Not now' },
    }
  return base
}

// ---------------------------------------------------------------- the debrief

const L = (n: number | null, kind: DebriefLineKind, text: string, folded = 0): DebriefLine => ({ n, kind, text, folded })
const fold = (folded: number) => L(null, 'fold', '', folded)

const CODE: Record<string, DebriefLine[]> = {
  d1: [
    L(59, 'added', '/// Whether a failure might pass if the same request is sent again.'),
    L(60, 'added', 'pub fn should_retry(err: &FetchError) -> bool {'),
    L(61, 'added', '    match err {'),
    L(62, 'added', '        FetchError::Timeout | FetchError::Connection(_) => true,'),
    L(63, 'added', '        FetchError::Status(code) => (500..600).contains(code),'),
    L(64, 'added', '        _ => false,'),
    L(65, 'added', '    }'),
    L(66, 'added', '}'),
  ],
  d2: [
    L(26, 'added', 'fn wait_before(attempt: u32) -> Duration {'),
    L(27, 'added', '    let ceiling = BASE * 2u32.pow(attempt);'),
    L(28, 'added', '    // Spread clients out, so ones that failed together don’t retry together.'),
    L(29, 'added', '    let jitter = random_between(0, ceiling.as_millis() as u64 / 2);'),
    L(30, 'added', '    ceiling + Duration::from_millis(jitter)'),
    L(31, 'added', '}'),
  ],
  d3: [
    L(8, 'added', 'const MOST_TRIES: u32 = 5;'),
    fold(4),
    L(13, 'added', '    for attempt in 0..MOST_TRIES {'),
    L(14, 'added', '        match download(url) {'),
    L(15, 'added', '            Ok(body) => return Ok(body),'),
    L(16, 'added', '            Err(e) if should_retry(&e) => {'),
  ],
  d4: [
    L(13, 'context', '    let Some(url) = args.get(1) else {'),
    L(14, 'context', '        eprintln!("Give the address to download: fetch https://example.com/file.zip");'),
    L(15, 'removed', '        std::process::exit(2);'),
    L(15, 'yours', '        std::process::exit(1);'),
    L(16, 'context', '    };'),
  ],
}

const RESEARCH = '#### What your agent found\n\nRetry **429** too. It means the server is busy, not that the request is wrong, and its `Retry-After` header says when to come back. Wait at least that long, up to a minute.\n\nSources: [RFC 6585](https://www.rfc-editor.org/rfc/rfc6585), [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110)'

const RUST = { name: 'rust', title: 'Rust', new: false }
const RETRYING = { name: 'retrying-network-calls', title: 'Retrying network calls', new: true }

type Seed = Partial<DecisionView> & { title: string; why: string }

/** Where it is, from how the page says it: "src/fetch.rs, lines 59 to 66". */
function linesOf(place?: string, path?: string | null): DecisionView['lines'] {
  if (!path) return []
  const m = /lines? (\d+)(?: to (\d+))?/.exec(place ?? '')
  return [{ path, ranges: m ? [{ from: Number(m[1]), to: Number(m[2] ?? m[1]) }] : [] }]
}

const teaching = (key: string, skill: typeof RUST, draft = ''): TeachingView => ({ key, words: '', taught: false, skill, draft })

function decision(n: number, s: Seed): DecisionView {
  return {
    n, from: 'own', group: null, place: '', couldHave: [], restsOn: [], choice: null, status: 'yourCall', note: '', question: QUESTION,
    research: null, lines: linesOf(s.place, s.path), teaching: null, ask: null, hints: [], ways: [], heading: null, section: null, notes: '', questions: s.research?.markdown ? [{ id: n * 10, question: s.question ?? QUESTION, state: 'ready', markdown: s.research.markdown, suggests: s.research.suggests ?? null, placed: false }] : [], code: [], path: null, lang: 'rust', ...s,
  }
}

/** What the person asks their agent first, when they look into a decision. */
export const QUESTION = 'Is this the best way here, or would another be better?'

const CHOICE = (n: number, skill: typeof RUST, s: Seed): DecisionView => decision(n, { ...s, teaching: teaching(`approach:${s.title}`, skill) })
export const D1 = (): DecisionView => CHOICE(1, RUST, {
  title: 'Retry only failures that might pass next time', place: 'src/fetch.rs, lines 59 to 66', path: 'src/fetch.rs', code: CODE.d1, restsOn: ['HTTP status codes'],
  why: '**I retry timeouts, dropped connections and 5xx**, which [often pass by themselves](src/fetch.rs:59-66), and never a 4xx.',
  couldHave: ['retried every failure', 'retried 429 too'],
  ask: 'I don’t retry a 429. Which failures would you have me try again?',
  hints: [
    { kind: 'mistake', text: 'treating a busy server’s 429 like a wrong request?' },
    { kind: 'default', text: 'which status codes to retry, as [here](src/fetch.rs:59-66)?' },
  ],
})
export const A1 = (): DecisionView => decision(5, {
  title: 'Write the waiting by hand, with no retry library', place: 'src/retry.rs, lines 26 to 31', path: 'src/retry.rs', code: CODE.d2, restsOn: ['Thundering herd'],
  why: '**I wrote the waiting by hand**, [about 20 lines](src/retry.rs:26-31), rather than add `backoff`. It keeps clients from causing a [[Thundering herd]].',
  couldHave: ['used the backoff crate', 'used tokio-retry'],
  teaching: teaching('approach:Write the waiting by hand, with no retry library', RUST),
  ask: 'Where’s your line for adding a crate?',
  hints: [
    { kind: 'mistake', text: 'adding a crate for what a loop does? Next time I’d as likely add `backoff`.' },
    { kind: 'default', text: 'how many lines before a crate earns its place? This was [20](src/retry.rs:26-31).' },
    { kind: 'step', text: 'should I look in `Cargo.toml` for one first? I didn’t.' },
  ],
})
const A2 = (): DecisionView => decision(6, {
  title: 'Leave 429 to the person, as a failed request', place: 'src/fetch.rs, lines 59 to 66', path: 'src/fetch.rs', code: CODE.d1, restsOn: ['HTTP status codes'],
  why: 'A 429 says the server is busy, but I [treat it as any other 4xx](src/fetch.rs:59-66), because the task didn’t mention it.',
  couldHave: ['retried it as Retry-After says'],
  choice: 'lookInto', status: 'researchReady', question: 'Should fetch retry 429 too?',
  research: { state: 'ready', markdown: RESEARCH, suggests: 'Retry 429 too, waiting as long as Retry-After says, up to a minute.' },
  teaching: teaching('approach:Leave 429 to the person, as a failed request', RETRYING),
})
export const CAUGHT = (): CaughtView => ({
  id: 41, kind: 'message', heading: 'use a loop here', said: 'I’d written `wait_before()` as a function that called itself. [It’s a loop now](src/retry.rs:26-31).', path: null, left: false, from: null,
  teaching: teaching('caught:41', RUST, 'Prefer a loop to a function that calls itself, unless the data is itself nested.'),
})
const USED = (): UsedPart[] => [
  { skill: RUST, heading: 'Errors are one enum, with a message for each', followed: 'followed', works: true, how: '[`RetryError`](src/retry.rs:8-16) has a message for each.', teaching: null },
  { skill: RUST, heading: 'Name tests as sentences', followed: 'notFollowed', works: false, how: 'The new tests are named after what they call.', teaching: teaching('used:rust:Name tests as sentences', RUST) },
]
const D2 = (): DecisionView => CHOICE(2, RUST, {
  title: 'Wait twice as long each time, plus a little at random', place: 'src/retry.rs, lines 26 to 31', path: 'src/retry.rs', code: CODE.d2, from: 'said', restsOn: ['Exponential backoff', 'Jitter'],
  why: 'Doubling gives a struggling server room to recover. [The random part](src/retry.rs:26-31) keeps clients that failed together from coming back together.',
  ask: 'How much should a client back off by itself?',
})
const D3 = (): DecisionView => CHOICE(3, RUST, {
  title: 'Stop after 5 tries, about 30 seconds in all', place: 'src/retry.rs, lines 8 to 16', path: 'src/retry.rs', code: CODE.d3,
  why: 'Long enough to [ride out a short outage](src/retry.rs:8-16), short enough that nobody is left waiting.',
  couldHave: ['added a --retries flag'],
  ask: 'How long should something keep trying before it tells you?',
})
const D4 = (): DecisionView => CHOICE(4, RUST, {
  title: 'Bad arguments exit with 1, and only its own failures with 2', place: 'src/args.rs, line 15', path: 'src/args.rs', code: CODE.d4, from: 'edit',
  why: 'You changed `exit(2)` to `exit(1)`. `1` says fetch was called wrong. `2` says fetch itself failed.',
  ask: 'What should an exit status say?',
})
const X = (n: number, title: string, why: string, ask: string): DecisionView => CHOICE(n, RUST, { title, why, ask, path: null, lang: null })

const IDEAS: IdeaView[] = [
  { name: 'Exponential backoff', what: 'Waiting longer after each failure, usually twice as long: 1, 2, 4, 8 seconds.', newToYou: true, explanation: null },
  {
    name: 'Jitter', what: 'A little randomness added to a wait, so many clients don’t all act at once.', newToYou: true,
    explanation: { state: 'ready', markdown: 'In this change, `wait_before()` adds up to half of each wait at random:\n\n```rust\nlet jitter = random_between(0, ceiling.as_millis() as u64 / 2);\n```\n\nWithout it, a thousand copies of fetch that failed together would retry together, and hit the server in waves. With it, they spread out.' },
  },
  { name: 'Thundering herd', what: 'Many clients retrying at once, knocking a server that’s just recovered straight back over.', newToYou: true, explanation: null },
  { name: 'HTTP status codes', what: 'The number a server answers with: 5xx is the server’s problem, 4xx the request’s.', newToYou: false, explanation: null },
]

const file = (path: string, added: number, removed: number, decisions: number[] = [], yours = false) => ({ path, added, removed, decisions, yours, shown: true })
const folder = (name: string, count: number, open: boolean, files: ReturnType<typeof file>[]): DebriefFolder => ({ name, count, open, files })

const MEDIUM_FOLDERS: DebriefFolder[] = [
  folder('src/', 6, true, [file('src/retry.rs', 69, 0, [2, 3]), file('src/fetch.rs', 9, 0, [1]), file('src/args.rs', 1, 1, [4], true), file('src/clock.rs', 18, 0), file('src/main.rs', 4, 2), file('src/lib.rs', 2, 0)]),
  folder('tests/', 3, false, [file('tests/retry_waits.rs', 44, 0), file('tests/retry_gives_up.rs', 38, 0), file('tests/status_codes.rs', 52, 0)]),
  folder('docs/', 1, false, [file('docs/retries.md', 36, 0)]),
  folder('the top folder', 4, false, [file('README.md', 12, 3), file('CHANGELOG.md', 4, 0), file('Cargo.toml', 1, 1), file('.github/workflows/test.yml', 3, 1)]),
]

function base(id: string): DebriefView {
  return {
    id, title: 'Retry failed downloads with a growing wait', state: 'ready', example: false, steps: [], files: 14, added: 293, removed: 8,
    did: 'When a download fails because of the network or the server, fetch now [tries again, up to 5 times](src/retry.rs:8-16), waiting longer each time. A missing page still stops it at once.',
    how: 'Every download now goes through `with_retries()`, in `src/retry.rs`. It asks `should_retry()` whether a failure might pass:\n\n- timeouts and dropped connections: **yes**\n- server errors, 5xx: **yes**\n- a wrong request, 4xx: **no**\n\nBefore each try it waits about 0.5, 1, 2, 4, then 8 seconds, plus up to half again at random. After 5 tries it gives up and reports the last error.',
    parts: [], approach: [A1(), D1(), D3(), A2()], reached: 0, caught: [CAUGHT()], skills: [RUST], suggested: null, used: USED(), firstSkill: EXAMPLE_FIRST, askedHow: false, ideas: IDEAS.map((i) => ({ ...i })), folders: MEDIUM_FOLDERS,
    onSend: [], problems: [], sentAt: null, became: [], check: null, follows: null, since: null, sitting: null,
  }
}

// ---------------------------------------------------------------- the day's sitting

/** The pieces of work in the day's sitting, by the folder their files are under. */
const WORKS = [{ key: '1', title: 'Retry failed downloads' }, { key: '5', title: 'Show progress while downloading' }, { key: '6', title: 'Read the timeout from the config file' }]
const RETRY_W = WORKS[0].title
const PROGRESS_W = WORKS[1].title
const TIMEOUT_W = WORKS[2].title

/**
 * The day's sitting, as kelve would draw it (board SittingOnePage): five
 * choices from three pieces of work, the best first, two near-duplicates one.
 * `as`: `written`, on the first with what's written; `second`, on the
 * correction; `ending`, at the end, two things taught; `sent-checking` and
 * `sent-checked`, sent, its parts checked.
 */
function exampleSitting(as: string | null): DebriefView {
  const crate = decision(1, {
    title: 'Wrote the waiting by hand, with no retry library', path: '1/src/retry.rs', code: CODE.d2, restsOn: ['Thundering herd'],
    lines: [{ path: '1/src/retry.rs', ranges: [{ from: 26, to: 31 }] }, { path: '5/src/progress.rs', ranges: [{ from: 9, to: 13 }] }],
    why: '**The waiting is [a few lines](1/src/retry.rs:26-31)**, and the project adds no dependency it can do without. I drew [the progress bar](5/src/progress.rs:9-13) by hand too, for the same reason.',
    couldHave: ['used the backoff crate for one', 'indicatif for the other'],
    teaching: teaching('1:approach:Wrote the waiting by hand, with no retry library', RUST),
    ask: 'I wrote these by hand twice today. Where’s your line for adding a crate?',
    hints: [
      { kind: 'mistake', text: 'adding a crate for what a loop does? Next time I’d as likely add `backoff`.' },
      { kind: 'default', text: 'how many lines before a crate earns its place? The bar was [5](5/src/progress.rs:9-13).' },
    ],
  })
  const loop: CaughtView = { ...CAUGHT(), said: 'I’d written `wait_before()` as a function that called itself. [It’s a loop now](1/src/retry.rs:26-31).', teaching: teaching('1:caught:41', RUST, 'Prefer a loop to a function that calls itself, unless the data is itself nested.') }
  const quiet = decision(2, {
    title: 'Drew the bar only when someone’s watching', path: '5/src/main.rs', lines: [{ path: '5/src/main.rs', ranges: [{ from: 42, to: 46 }] }],
    why: '**With `--quiet`, or when the output goes to [a file or a pipe](5/src/main.rs:42-46), there’s no bar**, so logs stay clean.',
    teaching: teaching('5:approach:Drew the bar only when someone’s watching', RUST), ask: 'When should a command show progress?',
  })
  const failures = { ...D1(), n: 3, path: '1/src/fetch.rs', lines: [{ path: '1/src/fetch.rs', ranges: [{ from: 59, to: 66 }] }], why: D1().why.replace('](src/', '](1/src/'), hints: D1().hints.map((h) => ({ ...h, text: h.text.replace('](src/', '](1/src/') })), teaching: teaching('1:approach:Retry only failures that might pass next time', RUST) }
  const env = decision(4, {
    title: 'Let FETCH_TIMEOUT win over the config file', path: '6/src/config.rs', lines: [{ path: '6/src/config.rs', ranges: [{ from: 22, to: 25 }] }],
    why: '**Something set for one run [beats](6/src/config.rs:22-25) what’s set for every run.** Most command-line tools work this way.',
    teaching: teaching('6:approach:Let FETCH_TIMEOUT win over the config file', RUST), ask: 'Which should win: the environment, or a file?',
  })
  let v: DebriefView = {
    ...base('today'), title: 'Today’s work', files: 9, added: 214, removed: 6, how: '', askedHow: true, folders: [],
    did: 'Three pieces of work in fetch. These are the choices most worth teaching me from, the best first, each with the work it came from. Stop whenever you like: the rest won’t pile up.',
    approach: [crate, quiet, failures, env], caught: [loop], used: [],
    ideas: IDEAS.filter((i) => i.name === 'Thundering herd' || i.name === 'HTTP status codes').map((i) => ({ ...i })),
    sitting: {
      order: [
        { id: 'a1', from: [RETRY_W, PROGRESS_W] }, { id: 'c41', from: [RETRY_W] }, { id: 'a2', from: [PROGRESS_W] },
        { id: 'a3', from: [RETRY_W] }, { id: 'a4', from: [TIMEOUT_W] },
      ],
      works: WORKS,
    },
  }
  const crateTaught = 'A crate is worth it when two callers need the same limit, or it would be over 50 lines.'
  const loopTaught = 'A loop, not a function that calls itself, unless the data is itself nested.'
  const taughtCrate = (x: DebriefView): DebriefView => ({ ...x, approach: x.approach.map((a) => (a.n === 1 && a.teaching ? { ...a, teaching: { ...a.teaching, taught: true, words: crateTaught } } : a)) })
  if (as === 'written') v = { ...v, approach: v.approach.map((a) => (a.n === 1 ? { ...a, notes: 'A crate is worth it when:\n\n- two callers need the **same limit**\n- it would be over `50 lines`' } : a)) }
  if (as === 'second') v = { ...taughtCrate(v), reached: 1 }
  // Sam stopped after two: what wasn't reached isn't on the page's end, or counted.
  if (as === 'ending' || as === 'sent-checking' || as === 'sent-checked') {
    v = { ...taughtCrate(v), reached: 99, caught: v.caught.map((c) => ({ ...c, teaching: { ...c.teaching, taught: true, words: loopTaught } })) }
    v = { ...v, approach: v.approach.filter((a) => a.n === 1), sitting: v.sitting && { ...v.sitting, order: v.sitting.order.slice(0, 2) } }
  }
  if (as === 'sent-checking' || as === 'sent-checked') {
    v = sendIn(withOnSend(v))
    return checkIn(v, v.check?.keys ?? [], as === 'sent-checking' ? 'checking' : 'done')
  }
  return withOnSend(v)
}

/** The example's debriefs: `1` medium, `2` small, `3` large; `example` the one to try in kelve. */
export function exampleDebrief(id: string, as: string | null): DebriefView {
  if (id === 'today') return exampleSitting(as)
  let v = base(id)
  if (id === '2') {
    v = {
      ...v, title: 'Bad arguments exit with 1', files: 1, added: 1, removed: 1,
      did: 'You changed one line after your agent handed over.', how: 'Where the address to download is missing, fetch now exits with `1`, not `2`.',
      approach: [{ ...D4(), n: 1 }], caught: [], used: [],
      ideas: [{ name: 'Exit status', what: 'The number a program ends with: 0 means it worked, anything else says how it failed.', newToYou: false, explanation: null }],
      folders: [folder('src/', 1, true, [file('src/args.rs', 1, 1, [1], true)])],
    }
  } else if (id === '3') {
    v = {
      ...v, title: 'Resume interrupted downloads, and store them by contents', files: 86, added: 2914, removed: 611,
      did: 'Downloads now pick up where they stopped, and every file is stored once, named by its contents.',
      how: 'A download is now a series of pieces. Each request asks for the next part with a `Range` header, so a dropped connection loses one piece, not all of it.\n\nWhen the last piece arrives, the file is checked and stored under the hash of its contents. Past 5 GB, the oldest files go first. The command line gains `--resume`, `--store` and `--no-progress`.',
      approach: [
        D1(), D2(), D3(),
        X(4, 'Resume from where a download stopped', 'It asks for the rest with a `Range` header, so a file that fails at 90% doesn’t start again.', 'When is it worth resuming, rather than starting again?'),
        X(5, 'Name each stored file by the hash of its contents', 'The same file is stored once, and a corrupted one is caught when its hash doesn’t match.', 'What should a stored file be named by?'),
        X(6, 'Write to a temporary file, then move it into place', 'Nobody ever sees half a file, even if fetch is stopped.', 'When does a write need to be all or nothing?'),
        X(7, 'Keep at most 5 GB, removing the oldest first', 'Enough for a week of typical use.', 'What should a cache give up first?'),
        { ...D4(), n: 8 },
        X(9, 'Show progress only when someone is watching', 'In a file or a script, a progress bar is only noise.', 'When is output noise?'),
      ],
      folders: [
        folder('src/net/', 14, true, [file('src/net/retry.rs', 69, 0, [2, 3]), file('src/net/range.rs', 142, 0, [4]), file('src/net/fetch.rs', 9, 0, [1])]),
        folder('src/store/', 12, false, [file('src/store/hash.rs', 88, 0, [5])]),
        folder('src/cli/', 9, false, [file('src/cli/args.rs', 1, 1, [8], true)]),
        folder('src/ui/', 18, false, []), folder('tests/', 16, false, []), folder('docs/', 7, false, []),
        folder('migrations/', 3, false, []), folder('scripts/', 2, false, []), folder('the top folder', 5, false, []),
      ],
    }
  }
  if (id === 'example') v.example = true
  if (as === 'nothing') v = { ...v, approach: [], caught: [], used: [] }
  // What's new since the person read another debrief of the same work.
  if (as === 'since') v = { ...v, title: 'Cap the wait at 30 seconds', files: 1, added: 6, removed: 1, follows: { id: '1', title: 'Retry failed downloads with a growing wait' } }
  if (as === 'notebook') v = { ...v, approach: v.approach.map((a, i) => (i ? a : { ...a, notes: 'I’d normally reach for a crate here. `fetch` has **no dependencies**, though, and I like that.\n\n? Does a crate do anything these 20 lines don’t\n\nA few lines by hand while one thing retries. Once two callers need it, use a crate.', questions: [{ id: 501, question: 'Does a crate do anything these 20 lines don’t', state: 'ready', markdown: '**A few lines hold up while one thing retries.** A crate starts to pay once several calls share a limit on how long they may try.\n\n| Way | For | Against |\n|---|---|---|\n| **By hand** | Nothing added | Yours to get right |\n| A crate | Limits and jitter done | One more thing to update |', suggests: null, placed: false }] })) }
  // Part of the way through, as the gallery shows it.
  if (as === 'going' || as === 'writing-on' || as === 'asking' || as === 'stop' || as === 'ending') {
    const learnt = 'A loop, not a function that calls itself, unless the data is itself nested.'
    v = { ...v, reached: as === 'stop' ? 4 : as === 'ending' ? 99 : 1, caught: v.caught.map((c) => ({ ...c, teaching: { ...c.teaching, taught: true, words: learnt } })) }
    if (as === 'writing-on') v = { ...v, approach: v.approach.map((a, i) => (i ? a : { ...a, notes: '## When a crate is worth it\n\n- two callers need the **same limit**\n- it would be `over 50 lines`' })) }
    if (as === 'asking') v = { ...v, approach: v.approach.map((a, i) => (i ? a : { ...a, notes: 'I’d normally reach for a crate here.\n\n? Does a crate do anything these lines don’t', questions: [{ id: 502, question: 'Does a crate do anything these lines don’t', state: 'asked', markdown: null, suggests: null, placed: false }] })) }
    if (as === 'ending') v = { ...v, approach: v.approach.map((a, i) => (i ? a : { ...a, teaching: a.teaching && { ...a.teaching, taught: true, words: 'A crate is worth it when two callers need the same limit.' } })) }
  }
  if (as === 'writing') v = { ...v, did: '', state: 'writing', steps: [{ text: 'Read the 14 files', done: true, now: false }, { text: 'Found 4 choices', done: true, now: false }, { text: 'Writing it up', done: false, now: true }] }
  if (as === 'queued') v = { ...v, did: '', state: 'waiting', steps: [{ text: 'Waiting for your agent', done: false, now: true }, { text: 'Reading the 14 files', done: false, now: false }, { text: 'Writing it up', done: false, now: false }] }
  if (as === 'failed') v = { ...v, state: 'failed', problems: ['Choice 2, “Wait twice as long each time”, has no lines. Add `- lines:` with the path and the line ranges in the change.'] }
  if (as === 'sent') v = { ...v, state: 'sent', sentAt: at('11:05') }
  if (as === 'sent-checking' || as === 'sent-checked') {
    v = becameIn(withOnSend(sendIn(exampleDebrief(id, 'ending'))))
    return checkIn(v, v.check?.keys ?? [], as === 'sent-checking' ? 'checking' : 'done')
  }
  return withOnSend(v)
}

// ---------------------------------------------------------------- what's done in it

/** What happens when it's sent, or, once it's sent, what's happening: as kelve says it (`server::debriefs`). */
/** What's being taught from a debrief. */
const teachings = (v: DebriefView): TeachingView[] => [
  ...v.approach.flatMap((d) => (d.teaching ? [d.teaching] : [])),
  ...v.used.flatMap((u) => (u.teaching ? [u.teaching] : [])),
  ...v.caught.map((c) => c.teaching),
]

export function onSend(v: DebriefView): SendLine[] {
  const sent = v.state === 'sent'
  const out: SendLine[] = []
  const line = (kind: SendLine['kind'], text: string, action: string | null = null, to: string | null = null): SendLine => ({ kind, text, action, to })
  const taught = teachings(v).filter((t) => t.taught)
  const skills = taught.map((t) => t.skill).filter((s, i, all) => all.findIndex((x) => x.name === s.name) === i).sort((a, b) => Number(a.new) - Number(b.new))
  if (skills.length) {
    const names = skills.map((s) => (s.name === 'new' ? s.title : s.new ? `a new ${s.title} skill` : `your ${s.title} skill`))
    const one = skills.length === 1 && !skills[0].new
    out.push(line(skills.some((s) => s.new) ? 'newSkill' : 'skill', `What you taught me goes into ${names.join(' and ')}, next time I work.`, sent ? (one ? 'See the skill' : 'See your skills') : null, sent ? (one ? `skills/${skills[0].name}` : 'skills') : null))
  }
  const looking = v.approach.filter((d) => d.status === 'researching').length
  if (looking) out.push(line('research', `I’ll look into ${looking === 1 ? '1 thing' : `${looking} things`} next time I work. You don’t have to wait: home will tell you when it’s ready.`, sent ? 'Open the debrief' : null, sent ? `debrief/${v.id}` : null))
  const unfinished = [...v.approach.flatMap((d) => (d.teaching ? [d.teaching] : [])), ...v.used.flatMap((u) => (u.teaching ? [u.teaching] : []))].filter((t) => !t.taught && t.words.trim()).length
  if (unfinished && !sent) out.push(line('open', unfinished === 1 ? 'You started teaching me something and haven’t finished. It won’t go in a skill unless you do.' : `You started teaching me ${unfinished} things and haven’t finished. They won’t go in a skill unless you do.`))
  const caught = v.caught.filter((c) => !c.left && !c.teaching.taught).length
  if (caught && !sent) out.push(line('open', caught === 1 ? 'What you corrected and didn’t teach comes back in your next debrief.' : `The ${caught} things you corrected and didn’t teach come back in your next debrief.`))
  if (!skills.length) out.push(line('open', 'Nothing goes into your skills this time, and that’s fine.'))
  return out
}

function withOnSend(v: DebriefView): DebriefView {
  return { ...v, onSend: onSend(v) }
}

export function lookIn(v: DebriefView, n: number, question: string): DebriefView {
  return withOnSend({
    ...v,
    approach: v.approach.map((d) => (d.n === n ? { ...d, choice: 'lookInto', status: 'researching', question, research: { state: 'asked', markdown: null, suggests: null, placed: false }, questions: [...d.questions, { id: Date.now(), question, state: 'asked', markdown: null, suggests: null, placed: false }] } : d)),
  })
}

export function notesIn(v: DebriefView, title: string, notes: string, placed: number[] = []): DebriefView {
  const on = (d: DecisionView) => (d.title === title ? { ...d, notes, questions: d.questions.map((q) => (placed.includes(q.id) && q.state === 'ready' ? { ...q, placed: true } : q)) } : d)
  return { ...v, approach: v.approach.map(on) }
}

export function forgetIn(v: DebriefView, n: number, id: number): DebriefView {
  const on = (d: DecisionView) => (d.n === n ? { ...d, questions: d.questions.filter((q) => q.id !== id) } : d)
  return { ...v, approach: v.approach.map(on) }
}

/** What's taught from one place, as kelve would keep it. */
function withTeaching(v: DebriefView, key: string, change: (t: TeachingView) => TeachingView): DebriefView {
  const on = (t: TeachingView) => (t.key === key ? change(t) : t)
  return withOnSend({
    ...v,
    approach: v.approach.map((d) => (d.teaching ? { ...d, teaching: on(d.teaching) } : d)),
    used: v.used.map((u) => (u.teaching ? { ...u, teaching: on(u.teaching) } : u)),
    caught: v.caught.map((c) => ({ ...c, teaching: on(c.teaching) })),
  })
}

export function teachIn(v: DebriefView, t: { key: string; words: string; taught: boolean; target: string | null }): DebriefView {
  const named = t.target === 'new' ? { name: 'new', title: 'a new skill', new: true } : v.skills.find((s) => s.name === t.target)
  return withTeaching(v, t.key, (was) => ({ ...was, words: t.words, taught: t.taught, skill: named ?? was.skill }))
}

export function takeBackIn(v: DebriefView, key: string): DebriefView {
  return withTeaching(v, key, (was) => ({ ...was, taught: false }))
}

export function leaveIn(v: DebriefView, candidate: number, left: boolean): DebriefView {
  return withOnSend({ ...v, caught: v.caught.map((c) => (c.id === candidate ? { ...c, left } : c)) })
}

export function explainIn(v: DebriefView, idea: string): DebriefView {
  return { ...v, ideas: v.ideas.map((i) => (i.name === idea && !i.explanation ? { ...i, explanation: { state: 'asked', markdown: null } } : i)) }
}

export function knowIn(v: DebriefView, idea: string): DebriefView {
  return { ...v, ideas: v.ideas.map((i) => (i.name === idea ? { ...i, newToYou: false } : i)) }
}

export function sendIn(v: DebriefView): DebriefView {
  return becameIn(withOnSend({ ...v, state: 'sent', sentAt: new Date().toISOString() }))
}

/** What a heading reads as, from what was taught: its first line, plainly. */
const headingOf = (words: string) => (words.split('\n').find((l) => l.trim()) ?? '').replace(/[*`#]/g, '').replace(/\.$/, '').trim()

/** A sent example: each thing taught, as a part of the Rust skill, not checked yet; from the day's sitting, with the work it came from. */
function becameIn(v: DebriefView): DebriefView {
  const from = new Map<string, string>()
  for (const o of v.sitting?.order ?? []) {
    const key = o.id.startsWith('a') ? v.approach.find((a) => `a${a.n}` === o.id)?.teaching?.key : v.caught.find((c) => `c${c.id}` === o.id)?.teaching.key
    if (key) from.set(key, o.from.length > 1 ? `${o.from.slice(0, -1).join(', ')} and ${o.from[o.from.length - 1]}` : o.from[0])
  }
  const became: TaughtPart[] = teachings(v).filter((t) => t.taught && t.words.trim()).map((t) => {
    const heading = headingOf(t.words)
    return { skill: 'rust', skillTitle: 'Rust', key: `rust#${heading.toLowerCase()}`, heading, placed: true, check: 'notChecked', hint: '', progress: null, from: from.get(t.key) ?? null }
  })
  const keys = became.map((p) => p.key)
  return { ...v, became, check: keys.length ? { skill: 'rust', keys, tasks: 2, runs: 4 * keys.length, when: 'ask', held: null } : null }
}

/** The example's check of what a debrief taught: waiting for the agent, then
 *  checking, then what it found, the second part changing nothing. */
export function checkIn(v: DebriefView, keys: string[], phase: 'waiting' | 'checking' | 'done'): DebriefView {
  const became = v.became.map((p, i): TaughtPart => {
    if (!keys.includes(p.key)) return p
    if (phase === 'waiting') return { ...p, check: 'waiting', hint: '', progress: null }
    const found = i === 1 ? { check: 'noDifference' as const, hint: 'The same on 2 of 2 past tasks' } : { check: 'works' as const, hint: 'Better on 2 of 2 past tasks' }
    if (phase === 'done') return { ...p, ...found, progress: null }
    return i === 0 ? { ...p, ...found, progress: null } : i === 1 ? { ...p, check: 'checking', hint: '', progress: { done: 1, of: 2 } } : { ...p, check: 'waiting', hint: '', progress: null }
  })
  return { ...v, became, check: v.check && { ...v.check, keys: [] } }
}

// ---------------------------------------------------------------- the change

export function exampleChange(id: string): DebriefChangeView {
  if (id === 'today') {
    const v = exampleSitting(null)
    const under = (key: string, f: DebriefFolder): DebriefFolder => ({ ...f, name: `${key}/${f.name === 'the top folder' ? '' : f.name}`, open: true, files: f.files.map((x) => ({ ...x, path: `${key}/${x.path}`, decisions: [] })) })
    return {
      id, title: v.title, files: v.files, added: v.added, removed: v.removed,
      folders: [
        under('1', folder('src/', 3, true, [file('src/retry.rs', 31, 0), file('src/fetch.rs', 9, 0), file('src/args.rs', 1, 1, [], true)])),
        under('5', folder('src/', 2, true, [file('src/progress.rs', 5, 0), file('src/main.rs', 5, 0)])),
        under('6', folder('src/', 1, true, [file('src/config.rs', 4, 1)])),
      ],
    }
  }
  const v = exampleDebrief(id, null)
  return { id, title: v.title, files: v.files, added: v.added, removed: v.removed, folders: v.folders.map((f) => ({ ...f, open: true })) }
}

const A = (n: number, text: string) => L(n, 'added', text)
const C = (n: number, text: string) => L(n, 'context', text)

const FILES: Record<string, Omit<DebriefDiffView, 'path'>> = {
  'src/fetch.rs': {
    lang: 'rust', kind: 'changed', shown: true,
    lines: [
      fold(17), C(18, '/// One request, one answer: no retrying here.'), C(19, 'pub fn download(url: &str) -> Result<Body, FetchError> {'),
      C(20, '    let response = http::get(url).map_err(FetchError::Connection)?;'), C(21, '    Ok(response.into_body())'), C(22, '}'), fold(13),
      C(36, 'pub enum FetchError {'), C(37, '    Timeout,'), C(38, '    Connection(io::Error),'), C(39, '    Status(u16),'), A(40, '    GaveUp,'), C(41, '}'), fold(17),
      ...CODE.d1, fold(412),
      C(479, 'impl fmt::Display for FetchError {'), C(480, '    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {'), C(481, '        match self {'),
      A(482, '            FetchError::GaveUp => write!(f, "fetch tried 5 times and gave up. Check your connection, then try again."),'),
      C(483, '            FetchError::Timeout => write!(f, "The server took too long to answer."),'), fold(157),
    ],
    notes: [{ at: 15, n: 1, title: 'Retry only failures that might pass next time', status: 'researchReady', approach: false }],
  },
  'src/retry.rs': {
    lang: 'rust', kind: 'new', shown: true,
    lines: [
      A(1, 'use std::thread::sleep;'), A(2, 'use std::time::Duration;'), A(3, ''), A(4, 'use crate::clock::random_between;'), A(5, 'use crate::fetch::{download, should_retry, Body, FetchError};'), A(6, ''),
      A(7, 'const BASE: Duration = Duration::from_millis(500);'), A(8, 'const MOST_TRIES: u32 = 5;'), A(9, ''), A(10, '/// Downloads `url`, trying again when a failure might pass.'),
      A(11, 'pub fn with_retries(url: &str) -> Result<Body, FetchError> {'), A(12, '    let mut last = None;'), A(13, '    for attempt in 0..MOST_TRIES {'), A(14, '        match download(url) {'),
      A(15, '            Ok(body) => return Ok(body),'), A(16, '            Err(e) if should_retry(&e) => {'), A(17, '                last = Some(e);'), A(18, '                sleep(wait_before(attempt));'),
      A(19, '            }'), A(20, '            Err(e) => return Err(e),'), A(21, '        }'), A(22, '    }'), A(23, '    Err(last.unwrap_or(FetchError::GaveUp))'), A(24, '}'), A(25, ''),
      ...CODE.d2,
    ],
    notes: [
      { at: 8, n: 3, title: 'Stop after 5 tries, about 30 seconds in all', status: 'yourCall', approach: true },
      { at: 26, n: 2, title: 'Wait twice as long each time, plus a little at random', status: 'yourCall', approach: true },
    ],
  },
  'src/args.rs': {
    lang: 'rust', kind: 'your edit', shown: true,
    lines: [fold(12), ...CODE.d4, fold(2)],
    notes: [{ at: 5, n: 4, title: 'Bad arguments exit with 1, and only its own failures with 2', status: 'yourCall', approach: true }],
  },
  // The day's sitting's other pieces of work (board SittingOnePage).
  'src/progress.rs': {
    lang: 'rust', kind: 'new', shown: true,
    lines: [
      fold(8),
      A(9, 'pub fn draw(done: u64, total: u64, out: &mut impl Write) -> io::Result<()> {'),
      A(10, '    let filled = (done * WIDTH / total.max(1)) as usize;'),
      A(11, '    let bar = "=".repeat(filled) + &" ".repeat(WIDTH as usize - filled);'),
      A(12, '    write!(out, "\\r[{bar}] {}%", done * 100 / total.max(1))'),
      A(13, '}'), fold(4),
    ],
    notes: [],
  },
  'src/main.rs': {
    lang: 'rust', kind: 'changed', shown: true,
    lines: [
      fold(40), C(41, '    let total = response.content_length();'),
      A(42, '    let progress = if args.quiet || !io::stderr().is_terminal() {'), A(43, '        None'), A(44, '    } else {'), A(45, '        Some(Progress::new(total))'), A(46, '    };'),
      C(47, '    let mut body = Vec::new();'), fold(22),
    ],
    notes: [],
  },
  'src/config.rs': {
    lang: 'rust', kind: 'changed', shown: true,
    lines: [
      fold(20), C(21, 'pub fn timeout(config: &Config) -> Duration {'),
      A(22, '    let secs = env::var("FETCH_TIMEOUT")'), A(23, '        .ok()'), A(24, '        .and_then(|s| s.parse().ok())'), A(25, '        .or(config.timeout)'),
      C(26, '        .unwrap_or(30);'), C(27, '    Duration::from_secs(secs)'), C(28, '}'), fold(14),
    ],
    notes: [],
  },
  'src/clock.rs': {
    lang: 'rust', kind: 'new', shown: true,
    lines: [
      A(1, '//! Time, and a little randomness, with no crate.'), A(2, ''), A(3, 'use std::time::{SystemTime, UNIX_EPOCH};'), A(4, ''),
      A(5, '/// A number from `low` up to, but not including, `high`.'), A(6, 'pub fn random_between(low: u64, high: u64) -> u64 {'),
      A(7, '    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();'), A(8, '    low + now.subsec_nanos() as u64 % (high - low).max(1)'), A(9, '}'), fold(9),
    ],
    notes: [],
  },
  // A file the work didn't change, for going to a name defined in it.
  'src/http.rs': {
    lang: 'rust', kind: 'unchanged', shown: true,
    lines: [
      C(1, '//! One request over HTTP, and its answer.'), C(2, ''), C(3, 'use std::io;'), C(4, ''), C(5, 'use crate::fetch::Response;'), C(6, ''),
      C(7, '/// Sends a GET request for `url` and waits for the whole answer.'), C(8, 'pub fn get(url: &str) -> io::Result<Response> {'),
      C(9, '    let stream = connect(url)?;'), C(10, '    Response::read_from(stream)'), C(11, '}'),
    ],
    notes: [],
  },
  'README.md': {
    lang: 'markdown', kind: 'changed', shown: true,
    lines: [fold(41), C(42, '## Options'), C(43, ''), L(44, 'removed', 'fetch gives up on the first failure.'), A(44, 'When a download fails because of the network or the server, fetch tries'), A(45, 'again, up to 5 times, waiting longer each time.'), C(46, ''), fold(20)],
    notes: [],
  },
}

/** A file of the example's change: those it has, else its lines as added. In the day's sitting, under its work's folder. */
export function exampleDiff(path: string): DebriefDiffView {
  const under = /^\d+\/(.+)$/.exec(path)
  const f = FILES[path] ?? (under ? FILES[under[1]] : undefined)
  if (f) return { path, ...f }
  return { path, lang: null, kind: 'new', shown: true, lines: [A(1, `// ${path}`), fold(40)], notes: [] }
}

// ---------------------------------------------------------------- exploring the example's code

/** What the example's Rust defines, found as kelve finds it (`core::names`), for the few lines it has. */
const DEFINES = /^\s*(?:pub(?:\([^)]*\))?\s+)?(?:(?:async|const|unsafe)\s+)*(fn|struct|enum|trait|type|const|static|mod)\s+([A-Za-z_]\w*)/
const DEFINES_WHAT: Record<string, string> = { fn: 'function', struct: 'type', enum: 'type', trait: 'type', type: 'type', const: 'constant', static: 'constant', mod: 'module' }

const liveLines = (f: Omit<DebriefDiffView, 'path'>) => f.lines.filter((l) => l.kind !== 'removed' && l.kind !== 'fold' && l.n !== null)

function exampleDefs(): Array<{ name: string; kind: string; line: number; path: string }> {
  return Object.entries(FILES).flatMap(([path, f]) => liveLines(f).flatMap((l) => {
    const m = DEFINES.exec(l.text)
    return m ? [{ name: m[2], kind: DEFINES_WHAT[m[1]], line: l.n ?? 0, path }] : []
  }))
}

/** The places the letters match, in order, case aside: none if they don't all. */
function lettersIn(query: string, text: string): number[] | null {
  // A file's own name first, then its whole path.
  const own = text.lastIndexOf('/') + 1
  return (own > 0 && lettersFrom(query, text, own)) || lettersFrom(query, text, 0)
}

function lettersFrom(query: string, text: string, start: number): number[] | null {
  const t = text.toLowerCase()
  const out: number[] = []
  let from = start
  for (const c of query.toLowerCase().replace(/\s/g, '')) {
    const i = t.indexOf(c, from)
    if (i < 0) return null
    out.push(i)
    from = i + 1
  }
  return out
}

const inChange = (path: string) => FILES[path]?.kind !== 'unchanged'

export function exampleFind(query: string): CodeFound {
  const files = Object.keys(FILES).flatMap((path) => {
    const hits = lettersIn(query, path)
    const f = FILES[path]
    const added = f.lines.filter((l) => l.kind === 'added' || l.kind === 'yours').length
    const removed = f.lines.filter((l) => l.kind === 'removed').length
    return hits ? [{ path, name: null, kind: null, line: null, changed: inChange(path), added, removed, hits }] : []
  })
  const names = exampleDefs().flatMap((d) => {
    const hits = lettersIn(query, d.name)
    return hits ? [{ path: d.path, name: d.name, kind: d.kind, line: d.line, changed: inChange(d.path), added: 0, removed: 0, hits }] : []
  })
  // Letters in a file's own name first, as kelve ranks them.
  const own = (f: { path: string; hits: number[] }) => Number(f.hits[0] <= f.path.lastIndexOf('/'))
  files.sort((a, b) => own(a) - own(b))
  return { found: [...files.filter((f) => f.changed), ...names, ...files.filter((f) => !f.changed)], whole: true }
}

export function examplePlaces(name: string, path: string, uses: boolean): CodePlaces {
  const under = /^(\d+\/)/.exec(path)?.[1] ?? ''
  const defs = exampleDefs().filter((d) => d.name === name)
  const at = (text: string) => [...text.matchAll(new RegExp(`(?<![\\w$])${name.replace(/[$]/g, '\\$')}(?![\\w$])`, 'g'))].map((m) => m.index ?? 0)
  const places = Object.entries(FILES).flatMap(([p, f]) => liveLines(f).flatMap((l) => {
    const d = defs.find((x) => x.path === p && x.line === l.n)
    if (!uses && !d) return []
    const where = at(l.text)
    if (!where.length) return []
    return [{ path: `${under}${p}`, line: l.n ?? 0, text: l.text, lang: f.lang, kind: f.kind, defines: d?.kind ?? null, at: where }]
  }))
  places.sort((a, b) => Number(!a.defines) - Number(!b.defines) || Number(a.kind === 'unchanged') - Number(b.kind === 'unchanged') || a.path.localeCompare(b.path) || a.line - b.line)
  return { name, places, total: places.length, files: new Set(places.map((p) => p.path)).size, whole: true }
}

export function exampleNames(path: string): string[] {
  const own = FILES[path] ?? FILES[path.replace(/^\d+\//, '')]
  if (!own) return []
  const defined = new Set(exampleDefs().map((d) => d.name))
  return [...new Set(liveLines(own).flatMap((l) => l.text.match(/[A-Za-z_]\w*/g) ?? []))].filter((w) => defined.has(w)).sort()
}
