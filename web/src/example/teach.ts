// The one-question loop, as the example shows it with no server (boards
// LoopHandOver, LoopGoDeeper, PartHintsAsk). `#/example/q/7` is the question
// at a hand-over, after a correction: `?as=choice` one without a correction,
// drafted from the agent's reason; `?as=taken` the draft taken with Tab;
// `?as=own` your own words; `?as=part` answered, a part of Rust being
// checked, and One more; `?as=more` the next question, from another pile;
// `?as=stopped` stopped; `?as=asked` one question under the part, drafting,
// and `?as=asked-draft` with its draft; `?as=writing` while the agent writes
// its question; `?as=none` with nothing worth asking. A `?` line asks the
// agent: `?as=looking` while it looks into it, `?as=waiting` with no jobs
// session, `?as=found` what it found, faint, `?as=found-taken` taken with
// Tab, and `?as=asked-found` under a part. `#/example/teach/rust` is going
// deeper in Rust, with `?as=taken`, `?as=part`, `?as=more`, `?as=found`,
// `?as=stopped` and `?as=empty`, nothing to ask in it. `#/example/teach/everywhere` goes deeper in
// How you work, and `?as=part` is its answer, which is never checked. What's done in them changes only the page.

import type { AnsweredView, CheckVerdict, DebriefChangeView, PartAskView, QuestionPage, QuestionView, ResearchAskView } from '../api/types'
import { VERDICT_WORDS } from '../ui/partWords'

const at = (hhmm: string, days = 0) => {
  const [h, m] = hhmm.split(':').map(Number)
  const d = new Date()
  d.setDate(d.getDate() - days)
  d.setHours(h, m, 0, 0)
  return d.toISOString()
}

const RUST = { name: 'rust', title: 'Rust', new: false }
const SQL = { name: 'sql', title: 'SQL', new: false }

/** The question after a correction (board LoopHandOver, The question). */
const WALK = (): QuestionView => ({
  debrief: 7, key: 'approach:Walk folders with walkdir', skill: RUST, file: 'rust/SKILL.md', from: 'corrected',
  work: 'skills from every folder', project: 'kelve', at: at('14:40'), recurs: 1,
  context: 'I listed `.kelve/skills` with [a function that calls itself over `read_dir`](src/skills.rs:88-100). You stopped me and said to use `walkdir`.',
  question: 'How should I walk a folder?',
  draft: 'Don’t recurse over `read_dir` by hand; use `walkdir`, with a `max_depth` when only the top levels matter.',
  heading: 'Walk folders with walkdir', section: 'watchOutFor', firstSkill: false,
})

/** One without a correction: the choice that mattered most, drafted from the agent's reason. */
const RETRY = (): QuestionView => ({
  debrief: 1, key: 'approach:Write the waiting by hand', skill: RUST, file: 'rust/SKILL.md', from: 'choice',
  work: 'retry failed downloads', project: 'fetch', at: at('16:05'), recurs: 1,
  context: 'I wrote the retry in `fetch.rs` [by hand](src/retry.rs:26-31): three tries, doubling the wait. I didn’t add the backoff crate, because the loop is 12 lines.',
  question: 'When should a retry be a loop by hand, and when a crate?',
  draft: 'Write a retry as a loop by hand while it’s a fixed number of tries, and use the `backoff` crate once it needs jitter or a cap on the total wait, because by then the loop is longer than the call.',
  heading: 'Retry by hand until it needs jitter', section: 'howYouLikeIt', firstSkill: false,
})

/** One more, from another pile (board LoopHandOver, One more). */
const INDEX = (): QuestionView => ({
  debrief: 5, key: 'approach:Index the jobs table in its migration', skill: SQL, file: 'sql/SKILL.md', from: 'choice',
  work: 'the jobs table', project: 'kelve', at: at('17:10', 1), recurs: 1,
  context: 'I added the index [in the migration](src/retry.rs:26-31), beside the table, named for the query that needs it.',
  question: 'Where should an index go: in the query, or in the migration?',
  draft: 'Put `CREATE INDEX` in the migration, beside its table, named for the query that needs it, never in the code that runs the query.',
  heading: 'Indexes live in migrations', section: 'howYouLikeIt', firstSkill: false,
})

/** Going deeper in Rust: what was corrected first (board LoopGoDeeper). */
const ERRORS = (): QuestionView => ({
  debrief: 8, key: 'caught:41', skill: RUST, file: 'rust/SKILL.md', from: 'corrected',
  work: 'graph errors', project: 'kelve-graph', at: at('11:20', 2), recurs: 1,
  context: 'I returned `anyhow::Error` from `graph-api`. You said a library should say what went wrong in its own type.',
  question: 'Should a library crate’s errors be `anyhow`, or an enum of its own?',
  draft: 'Don’t return `anyhow::Error` from a library crate; give it an enum of its own, a variant a cause, because it should say what went wrong. `anyhow` is for binaries.',
  heading: 'A library crate’s errors are its own enum', section: 'watchOutFor', firstSkill: false,
})

/** The next most worth teaching in Rust: a choice made often. */
const BLOCKING = (): QuestionView => ({
  debrief: 9, key: 'approach:Walk the repository in spawn_blocking', skill: RUST, file: 'rust/SKILL.md', from: 'choice',
  work: 'reading skills', project: 'kelve', at: at('10:05', 1), recurs: 5,
  context: 'I read skill files straight on the runtime in 3 of them, and moved the walk into `spawn_blocking` in 2.',
  question: 'When should blocking file work leave the async runtime?',
  draft: 'Walk a folder in `spawn_blocking`, because it holds the thread the runtime needs; one file read is fine on the runtime.',
  heading: 'Blocking file work in spawn_blocking', section: 'howYouLikeIt', firstSkill: false,
})

/** How you work, kept as `everywhere`: only what you corrected goes in it, and it's never checked. */
const HOW = { name: 'everywhere', title: 'How you work', new: false }

/** Going deeper in How you work: a correction about how to work itself. */
const ASK_FIRST = (): QuestionView => ({
  debrief: 10, key: 'approach:Ask before going further', skill: HOW, file: 'everywhere/SKILL.md', from: 'corrected',
  work: 'the retry module', project: 'fetch', at: at('09:30', 1), recurs: 1,
  context: 'I rewrote the whole retry module while I was fixing one wait. You stopped me and said to ask first.',
  question: 'When should I stop and ask before changing more than I was asked to?',
  draft: 'Ask before changing anything I didn’t ask for, however small it looks.',
  heading: 'Ask before going further', section: 'howYouLikeIt', firstSkill: false,
})

export type ExampleLoop = {
  page: QuestionPage
  /** Answered already, as `as` draws the page. */
  answered: Array<{ q: QuestionView; part: AnsweredView; taken: boolean }>
  /** One more, asked under what was answered. */
  more?: QuestionView
  /** Skipped before any was answered. */
  gone?: QuestionView[]
  /** What the page is doing: asking, offering one more, or stopped. */
  phase: 'asking' | 'more' | 'stopped'
  /** The answer as it's drawn: the draft taken, or your own words; with what a `?` line in it asked, and whether that was taken. */
  answer: ExampleAnswer | null
}

export type ExampleAnswer = { text: string; taken: boolean; looks?: ResearchAskView[]; took?: number[] }

/** What the example's agent finds, for a `?` line: about walkdir and links, whatever's asked. */
export function exampleFound(question: string): string {
  if (/error|anyhow|enum/i.test(question)) {
    return [
      'A library’s callers match on what went wrong, so its errors are an enum of its own. `anyhow` hides the cause, which suits a binary that only reports it.',
      '- **An enum, with `thiserror`**: callers can match, for a few lines per variant.',
      '- `anyhow::Error`: least code, but callers can’t tell causes apart.',
      '**It suggests** an enum with `thiserror` in `graph-api`, and `anyhow` only in the binary.',
      'Sources: [thiserror](https://docs.rs/thiserror), [anyhow](https://docs.rs/anyhow)',
    ].join('\n\n').replace('\n\n- `anyhow', '\n- `anyhow')
  }
  if (/unwrap|panic|build/i.test(question)) {
    return [
      '**Yes, in a build script.** A panic in `build.rs` stops the build with its message, which is what you want there.',
      '- **`expect` in build scripts**: fails at once, saying what was missing.',
      '- Return a `Result` from `main`: the same, for a few more lines.',
      '**It suggests** `expect`, with a line that says what was missing.',
      'Sources: [Build scripts](https://doc.rust-lang.org/cargo/reference/build-scripts.html)',
    ].join('\n\n').replace('\n\n- Return', '\n- Return')
  }
  return [
    '**Not by default.** `walkdir` follows a link only with `follow_links(true)`, and then it stops at a link that loops back.',
    '- **Leave links alone**: no surprises, but a linked skills folder is skipped.',
    '- `follow_links(true)`: finds linked folders, for one more line.',
    '**It suggests** `follow_links(true)` with the `max_depth` you have.',
    'Sources: [walkdir’s docs](https://docs.rs/walkdir/latest/walkdir/struct.WalkDir.html)',
  ].join('\n\n').replace('\n\n- `follow', '\n- `follow')
}

/** A `?` line, as the example draws it: asked, waiting, or what came back. */
export function looked(question: string, how: 'looking' | 'waiting' | 'found'): ResearchAskView {
  return { id: 41, question, found: how === 'found' ? exampleFound(question) : null, looking: how === 'looking', failed: false }
}

/** A part as the example answers it: being checked, 0 of 4 past tasks redone. */
export function answeredIn(q: QuestionView, body: string, done = 0, ask: PartAskView | null = null): AnsweredView {
  return {
    skill: q.skill, file: q.file, key: `${q.skill.name}#${q.heading.toLowerCase()}`, heading: q.heading, body,
    check: ask ? 'notChecked' : 'checking', hint: '', progress: ask ? null : { done, of: 4 }, held: null, ask, verdict: null, run: null,
  }
}

/** A part as the example answers it, once its check has found something: in the verdict's own words. */
function decided(q: QuestionView, body: string, verdict: CheckVerdict, line: string): AnsweredView {
  return { ...answeredIn(q, body), check: verdict === 'notEnough' ? 'notChecked' : 'works', progress: null, verdict: { verdict, words: VERDICT_WORDS[verdict], line, used: null, partial: null, checkedWith: null, at: '2026-11-09T15:31:00Z' } }
}

/** The page for the question at a hand-over, as `as` draws it. */
export function exampleHandOver(as: string | null): ExampleLoop {
  const walk = WALK()
  const page = (question: QuestionView | null, writing = false): QuestionPage => ({ work: question?.work ?? 'skills from every folder', at: at('14:40'), writing, stopped: false, question, pile: null })
  const own = 'Use `walkdir` with a `max_depth`. A function that calls itself over `read_dir` is for nested data only.'
  // The first run's question (board LoopFirstRun): on the latest commit, before anything's set up.
  if (as?.startsWith('first')) {
    const first = { ...walk, debrief: 1, firstSkill: true }
    if (as === 'first-answered' || as === 'first-checking' || as === 'first-sign-in' || as === 'first-needs') {
      return { page: page(first), answered: [{ q: first, part: as === 'first-checking' ? answeredIn(first, own, 1) : { ...answeredIn(first, own), check: 'waiting', progress: null }, taken: false }], phase: 'more', answer: null }
    }
    return { page: page(first), answered: [], phase: 'asking', answer: null }
  }
  switch (as) {
    case 'choice':
      return { page: { ...page(RETRY()), at: at('16:05') }, answered: [], phase: 'asking', answer: null }
    case 'writing':
      return { page: page(null, true), answered: [], phase: 'asking', answer: null }
    case 'none':
      return { page: { work: 'renamed SkillRow to SkillItem', at: at('15:12'), writing: false, stopped: false, question: null, pile: null }, answered: [], phase: 'asking', answer: null }
    case 'taken':
      return { page: page(walk), answered: [], phase: 'asking', answer: { text: walk.draft, taken: true } }
    case 'own':
      return { page: page(walk), answered: [], phase: 'asking', answer: { text: 'Use `walkdir` with a `max_depth`. A function that calls itself over `read_dir` is for nested data only', taken: false } }
    case 'part':
      return { page: page(walk), answered: [{ q: walk, part: answeredIn(walk, own), taken: false }], phase: 'more', answer: null }
    case 'more':
      return { page: page(walk), answered: [{ q: walk, part: answeredIn(walk, own, 1), taken: false }], more: INDEX(), phase: 'asking', answer: null }
    case 'stopped':
      return { page: page(walk), answered: [{ q: walk, part: answeredIn(walk, own, 2), taken: false }], phase: 'stopped', answer: null }
    case 'let-go':
      return { page: page(walk), answered: [], gone: [walk], phase: 'more', answer: null }
    case 'held':
      return { page: page(walk), answered: [{ q: walk, part: decided(walk, own, 'changes', 'With it, your agent walked folders with walkdir on 3 past tasks. Without it, on 1.'), taken: false }], phase: 'stopped', answer: null }
    case 'not-enough':
      return { page: page(walk), answered: [{ q: walk, part: decided(walk, own, 'notEnough', 'None of your past work so far touches what the part is about. It’s tried again as you work.'), taken: false }], phase: 'stopped', answer: null }
    case 'agent-stopped':
      return { page: { ...page(null), stopped: true }, answered: [], phase: 'asking', answer: null }
    case 'looking':
    case 'waiting':
    case 'found':
    case 'found-taken': {
      const asked = 'does walkdir follow links'
      const text = `With \`walkdir\` and a \`max_depth\`.\n? ${asked}\n`
      const look = looked(asked, as === 'found-taken' ? 'found' : as)
      if (as === 'found-taken') return { page: page(walk), answered: [], phase: 'asking', answer: { text: `${text}${look.found}`, taken: false, looks: [look], took: [look.id] } }
      return { page: page(walk), answered: [], phase: 'asking', answer: { text, taken: false, looks: [look] } }
    }
    case 'asked-found': {
      const short = 'Use `walkdir`.'
      const question = 'When does it apply? A part that says when, and why, usually changes what your agent does.'
      const ask: PartAskView = { id: 3, question, draft: 'Only when a walk goes more than one level down; for one level, `read_dir` is fine.', drafting: false }
      const asked = 'does walkdir follow links'
      return { page: page(walk), answered: [{ q: walk, part: answeredIn(walk, short, 0, ask), taken: false }], phase: 'more', answer: { text: `When a walk goes more than one level down.\n? ${asked}\n`, taken: false, looks: [looked(asked, 'found')] } }
    }
    case 'asked':
    case 'asked-draft': {
      const short = 'Use `walkdir`.'
      const question = 'When does it apply? A part that says when, and why, usually changes what your agent does.'
      const ask: PartAskView = as === 'asked'
        ? { id: 3, question, draft: null, drafting: true }
        : { id: 3, question, draft: 'Only when a walk goes more than one level down; for one level, `read_dir` is fine.', drafting: false }
      return { page: page(walk), answered: [{ q: walk, part: answeredIn(walk, short, 0, ask), taken: false }], phase: 'more', answer: null }
    }
    default:
      return { page: page(walk), answered: [], phase: 'asking', answer: null }
  }
}

/** The page going deeper in a skill, as `as` draws it. */
export function exampleDeeper(skill: string, as: string | null): ExampleLoop {
  // How you work's pile: what you corrected about how to work; answered, it's never checked.
  if (skill === HOW.name) {
    const ask = ASK_FIRST()
    const page: QuestionPage = { work: null, at: null, writing: false, stopped: false, question: ask, pile: HOW.title }
    if (as === 'part') return { page, answered: [{ q: ask, part: { ...answeredIn(ask, ask.draft), check: 'notChecked', progress: null }, taken: true }], phase: 'more', answer: null }
    return { page, answered: [], phase: 'asking', answer: null }
  }
  const errors = ERRORS()
  const page = (question: QuestionView | null): QuestionPage => ({ work: null, at: null, writing: false, stopped: false, question: question && { ...question, skill: { ...question.skill, name: skill, title: skill === 'rust' ? 'Rust' : question.skill.title } }, pile: skill === 'rust' ? 'Rust' : skill })
  switch (as) {
    case 'taken':
      return { page: page(errors), answered: [], phase: 'asking', answer: { text: errors.draft, taken: true } }
    case 'part':
      return { page: page(errors), answered: [{ q: errors, part: answeredIn(errors, errors.draft), taken: true }], phase: 'more', answer: null }
    case 'more':
      return { page: page(BLOCKING()), answered: [], phase: 'asking', answer: null }
    case 'found': {
      const asked = 'what do other Rust libraries do'
      return { page: page(errors), answered: [], phase: 'asking', answer: { text: `An enum of its own.\n? ${asked}\n`, taken: false, looks: [{ ...looked(asked, 'found'), found: exampleFound('enum') }] } }
    }
    case 'stopped':
      return { page: page(errors), answered: [{ q: errors, part: answeredIn(errors, errors.draft, 2), taken: true }], phase: 'stopped', answer: null }
    case 'empty':
      return { page: page(null), answered: [], phase: 'asking', answer: null }
    default:
      return { page: page(errors), answered: [], phase: 'asking', answer: null }
  }
}

/** One more, in the example: from another pile at a hand-over, the next in the skill going deeper. */
export function exampleNext(deeper: boolean, not: string[]): QuestionView | null {
  const next = deeper ? [ERRORS(), BLOCKING()] : [WALK(), INDEX(), BLOCKING()]
  return next.find((q) => !not.includes(q.key)) ?? null
}

/** The work a question's lines are in, as the code beside shows it. */
export function exampleQuestionChange(debrief: number): DebriefChangeView | null {
  if (debrief !== 7) return null
  return {
    id: '7', title: 'Skills from every folder', files: 1, added: 13, removed: 9,
    folders: [{ name: 'src/', count: 1, open: true, files: [{ path: 'src/skills.rs', added: 13, removed: 9, decisions: [], yours: false, shown: true }] }],
  }
}
