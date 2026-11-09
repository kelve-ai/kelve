// Teaching a skill, as the example shows it with no server (board
// DebriefPerSkill): fetch retries failed downloads with a growing wait, and
// three choices wait for Rust, one for a Tests skill the person hasn't got.
// `#/example/teach/rust` is the page; `?as=new` a first skill, `?as=asked`
// with a question answered on the sheet, `?as=wrote` with an example the
// agent wrote for the skill, `?as=sent` a part sent and waiting for its
// check, `?as=unfinished` a part left hanging on "because", `?as=done`
// nothing left; `#/example/teach/tests` a skill the agent suggests. What's
// done in them changes only the page.

import type { DecisionView, TaughtPart, TeachItem, TeachView } from '../api/types'
import { A1, CAUGHT, D1 } from './debriefs'

const at = (hhmm: string) => {
  const [h, m] = hhmm.split(':').map(Number)
  const d = new Date()
  d.setHours(h, m, 0, 0)
  return d.toISOString()
}

const CRATE = (): DecisionView => ({
  ...A1(),
  ask: 'When does a retry crate earn its place over a loop by hand?',
  why: '**I wrote the waiting by hand**, [about 20 lines](src/retry.rs:26-31), rather than add `backoff`. Next time I’d as likely add the crate.',
  ways: [
    { text: 'a loop by hand, under a screenful', here: '[as here](src/retry.rs:26-31)' },
    { text: 'a retry crate, whenever one does the job', here: null },
    { text: 'look in the manifest for one first', here: null },
  ],
  heading: 'Crates or code by hand',
  section: 'howYouLikeIt',
})

const FAILURES = (): DecisionView => ({
  ...D1(),
  ask: 'Which failures are worth trying again?',
  ways: [
    { text: 'timeouts and server errors only', here: '[as here](src/fetch.rs:59-66)' },
    { text: 'a busy server’s 429 too, waiting as it says', here: null },
    { text: 'every failure, a few times', here: null },
  ],
  heading: 'Which failures to retry',
  section: 'watchOutFor',
})

const TESTS = (): DecisionView => ({
  ...A1(),
  n: 7,
  title: 'Keep the retry tests beside the code',
  ask: 'Where do a module’s tests live?',
  why: 'I put them [beside the code](src/retry.rs:26-31), in a `tests` module, rather than in `tests/`.',
  ways: [
    { text: 'beside the code, in a `tests` module', here: '[as here](src/retry.rs:26-31)' },
    { text: 'in `tests/`, through the public interface only', here: null },
  ],
  heading: 'Where tests live',
  section: 'howYouLikeIt',
})

const item = (choice: DecisionView, key: string, over: Partial<TeachItem> = {}): TeachItem => ({
  debrief: 1, key, work: 'Retry failed downloads with a growing wait', choice, caught: null, sheet: '',
  section: choice.section ?? 'howYouLikeIt', heading: choice.heading ?? choice.title, ...over,
})

const WORKS: TeachView['works'] = [
  { debrief: 1, title: 'Retry failed downloads with a growing wait', did: 'When a download fails because of the network or the server, fetch now [tries again, up to 5 times](src/retry.rs:8-16), waiting longer each time.', files: 3, at: at('09:52') },
  { debrief: 1, title: 'Read the timeout from the config file', did: 'fetch now [reads its timeout](src/fetch.rs:59-66) from the config file, in whole seconds.', files: 2, at: at('15:20') },
]

/** The skill's last parts, as the sheet shows them above what's new. */
const PARTS = ['Errors are one enum, with a message for each', 'Bad arguments exit 1, failures exit 2']

/** A part sent to Rust, and how its check stands. */
const SENT = (heading: string, check: TaughtPart['check']): TaughtPart => ({
  skill: 'rust', skillTitle: 'Rust', key: `rust/${heading}`, heading, placed: true, check, hint: '', progress: null, from: null,
})

const ASKED = 'Does Clippy catch a std guard held across `.await` by default?'
const ANSWER = '#### What your agent found\n\n**Yes.** `await_holding_lock` warns by default when a guard from std’s `Mutex` or `RwLock` is alive at an `.await`, and `-D warnings` makes that fail the build.\n\nSources: [Clippy’s lints](https://rust-lang.github.io/rust-clippy/master/index.html#await_holding_lock)'
const WROTE = '#### What your agent wrote\n\n```rust\nlet next = {\n    let mut seen = state.lock().unwrap_or_else(|p| p.into_inner());\n    seen.take()\n}; // the guard ends here\nsend(next).await;\n```'

export function exampleTeach(skill: string, as: string | null): TeachView {
  if (skill === 'tests')
    return {
      skill: { name: 'tests', title: 'Tests', new: true }, file: 'tests/SKILL.md', title: 'Tests',
      about: 'Use when writing or changing tests.',
      parts: [], items: [item(TESTS(), 'approach:Keep the retry tests beside the code')], added: 0, of: 1, works: [WORKS[0]],
      others: [{ skill: { name: 'rust', title: 'Rust', new: false }, count: 3, first: 'When does a retry crate earn its place over a loop by hand?' }], sent: null,
    }
  const isNew = as === 'new'
  const crate = CRATE()
  let first = item(crate, `approach:${crate.title}`)
  if (as === 'asked') {
    crate.questions = [{ id: 50, question: ASKED, state: 'ready', markdown: ANSWER, suggests: null, placed: false }]
    first = item(crate, `approach:${crate.title}`, { sheet: `Use a retry crate only when a loop by hand runs past a screenful, because a crate brings its own ideas.\n\n? ${ASKED}` })
  }
  if (as === 'wrote') {
    crate.questions = [{ id: 51, question: 'Write the example: the guard ended before an `.await`.', state: 'ready', markdown: WROTE, suggests: null, placed: false }]
    first = item(crate, `approach:${crate.title}`, { sheet: 'End a lock’s guard in a block of its own before any `.await`, because a guard held across one can deadlock.\n\n? Write the example: the guard ended before an `.await`.' })
  }
  if (as === 'unfinished') first = item(crate, `approach:${crate.title}`, { sheet: 'A loop by hand, under a screenful, because' })
  const failures = FAILURES()
  const caught = CAUGHT()
  const items = as === 'done' ? [] : [first, item(failures, `approach:${failures.title}`), { ...item(failures, 'caught:41'), choice: null, caught, section: 'watchOutFor' as const, heading: 'A loop, not a function that calls itself' }]
  return {
    skill: { name: 'rust', title: 'Rust', new: isNew }, file: 'rust/SKILL.md',
    title: isNew ? 'Rust' : '', about: isNew ? 'Use when reading, writing or reviewing Rust.' : '',
    parts: isNew ? [] : PARTS, items, added: as === 'done' ? 3 : 0, of: 3, works: isNew ? [WORKS[0]] : WORKS,
    others: isNew ? [] : [{ skill: { name: 'tests', title: 'Tests', new: true }, count: 1, first: 'Where do a module’s tests live?' }],
    sent: as === 'done' ? SENT('A loop, not a function that calls itself', 'checking') : as === 'sent' ? SENT('Which failures to retry', 'notChecked') : null,
  }
}

/** What adding a sheet does in the example: the page turns, and says it was sent. */
export function addIn(v: TeachView, i: TeachItem, body: { heading: string }): TeachView {
  return {
    ...v, items: v.items.filter((x) => x !== i), added: v.added + 1,
    skill: { ...v.skill, new: false }, title: '', about: '',
    sent: { ...SENT(body.heading, 'notChecked'), skill: v.skill.name, skillTitle: v.skill.title },
  }
}

/** Putting one off: it waits again tomorrow. */
export function laterIn(v: TeachView, i: TeachItem): TeachView {
  return { ...v, items: v.items.filter((x) => x !== i) }
}

/** A question asked on the sheet: it waits for an answer. */
export function lookIn(v: TeachView, i: TeachItem, question: string): TeachView {
  if (!i.choice) return v
  const choice = { ...i.choice, questions: [...i.choice.questions, { id: Date.now(), question, state: 'asked' as const, markdown: null, suggests: null, placed: false }] }
  return { ...v, items: v.items.map((x) => (x === i ? { ...x, choice } : x)) }
}
