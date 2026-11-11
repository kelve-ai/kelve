// Home, its jobs session line and the first run, as the example shows them
// with no server (boards LoopHome, JobsSessionLine and LoopFirstRun).
// `#/example/home?as=…` draws each state: `checking` (the default: a check
// going, Teach Rust next), `held`, `flat`, `no-session`, `three`, `score`,
// `many`, `how` (only How you work has questions waiting), `working` (the agent at work), `first-held` (the first part held: Meet your agent), `met` (home
// after), `quiet` (a session gone quiet), `sign-in` (a check waiting for
// Claude Code's command line to be signed in), `stopping` (a check stopped,
// its runs ending), `attention`, `model` (kelve's own jobs waiting for a key)
// and `new`.
// `#/example/first-run?as=none` is the plain screen when nothing fits, and
// `#/example/q/1?as=first|first-answered|first-checking|first-sign-in|first-needs`
// the first question's page as the first run has it, the last two with
// Claude Code unable to sign in for a check's runs: apart from the person's
// own set-up, and on it.

import type { FirstRunView, HomeNext, HomeView, JobsSession, SkillTrack, TimelineItem } from '../api/types'
import { EXAMPLE_NEEDS } from './agent'

/** A time today, or `days` before, at `hh:mm`, in this browser's time. */
function at(hhmm: string, days = 0): string {
  const [h, m] = hhmm.split(':').map(Number)
  const d = new Date()
  d.setDate(d.getDate() - days)
  d.setHours(h, m, 0, 0)
  return d.toISOString()
}

const item = (id: string, kind: TimelineItem['kind'], title: string, when: string, to: string, squares: TimelineItem['squares'] = []): TimelineItem =>
  ({ id, kind, title, at: when, act: 'open', to, squares, note: null, edit: null })

const HANDED = item('handed:1', 'pile', 'Handed over: skills from every folder', at('14:40'), 'q/1')
const ADDED = item('added:1', 'skill', 'Added to Rust: Walk folders with walkdir', at('14:52'), 'skills/rust')
const HELD = item('checked:1', 'check', 'Checked in Rust: Walk folders with walkdir, changes what your agent does', at('15:31'), 'skills/rust?part=1', ['better', 'better', 'better', 'same'])
const FLAT = item('checked:2', 'check', 'Checked in Rust: `spawn_blocking` for blocking work, your agent already does this', at('16:20'), 'skills/rust?part=2', ['same', 'same', 'same', 'same'])
const CACHE = item('checked:3', 'check', 'Checked in Rust: One cache behind a static `Mutex`, changes what your agent does', at('11:05'), 'skills/rust?part=3', ['better', 'better', 'same', 'better'])
const SCORE = item('score:1', 'score', 'Verified score for Rust: +18%, Claude Code on Sonnet 5.5, November 2026', at('12:40'), 'agent')
const SQL = item('added:2', 'skill', 'Added to SQL: An index goes in the migration', at('11:20', 1), 'skills/sql')

const today = (...items: TimelineItem[]): HomeView['days'] => [{ label: 'Today', items }]

const track = (holds: number, score: string | null = null, skill = 'rust', title = 'Rust'): SkillTrack => ({
  skill,
  title,
  work: skill,
  holds,
  needs: 3,
  ready: holds >= 3,
  scored: score !== null,
  score,
  // Holding is on a model: the one its parts were checked with.
  line: score ? (holds === 1 ? '1 part holds on Sonnet 5.5' : `${holds} parts hold on Sonnet 5.5`) : holds === 0 ? 'None hold yet. 3 for a verified score.' : holds >= 3 ? `${holds} parts hold on Sonnet 5.5. Ready for a verified score.` : `${holds} ${holds === 1 ? 'part holds' : 'parts hold'} on Sonnet 5.5. ${3 - holds} more for a verified score.`,
  model: holds > 0 ? 'claude-sonnet-5-5' : null,
  modelName: holds > 0 ? 'Sonnet 5.5' : null,
})

const next = (id: string, kind: HomeNext['kind'], title: string, sub: string, go: string | null, to: string | null, squares: HomeNext['squares'] = []): HomeNext =>
  ({ id, kind, title, sub, go, to, squares })

const TEACH = next('teach:rust:3', 'teach', 'Teach Rust', 'Questions from your work, best first.', 'Open Rust’s questions', 'teach/rust')
const HELD_NEXT = next('result:1', 'held', 'Changes what your agent does', 'Your “Walk folders with walkdir” part: with it, your agent walked folders with walkdir on 3 past tasks. Without it, on 1.', 'Open the part in Rust', 'skills/rust?part=1', ['better', 'better', 'better', 'same'])

/** Home, as the example draws it: `as` picks a state. Rust has questions waiting, so its track opens them; the others open their skill. */
export function exampleHome(as: string | null): HomeView {
  const home = drawn(as)
  return { ...home, trackTo: home.tracks.map((t) => (t.skill === 'rust' && as !== 'how' ? 'teach/rust' : `skills/${t.skill}`)) }
}

function drawn(as: string | null): HomeView {
  const base: HomeView = { state: 'normal', name: 'Sam’s agent', moving: 'idle', next: TEACH, tracks: [track(0)], trackTo: [], also: [], days: today(ADDED, HANDED), firstRun: null }
  switch (as) {
    case 'held':
      return { ...base, moving: 'happy', next: HELD_NEXT, tracks: [track(1)], days: today(HELD, ADDED, HANDED) }
    case 'flat':
      return {
        ...base, tracks: [track(1)], days: today(FLAT, HELD, ADDED),
        next: next('result:2', 'flat', 'Your agent already does this', 'Your “`spawn_blocking` for blocking work” part changed nothing: your agent did it anyway, with the part and without.', 'Open the part and its question', 'skills/rust?part=2', ['same', 'same', 'same', 'same']),
      }
    case 'no-session':
    case 'quiet':
    case 'sign-in':
    case 'stopping':
      return { ...base, next: null }
    case 'three':
      return {
        ...base, tracks: [track(3)], days: today(HELD, CACHE),
        next: next('ready:rust:3', 'ready', '3 Rust parts hold', 'Your agent can get a verified score.', 'Open the score in Your agent', 'agent'),
      }
    case 'score':
      return {
        ...base, tracks: [track(3, '+18%')], also: ['SQL'], days: today(SCORE, CACHE),
        next: next('score:1', 'score', 'Your agent’s verified score: +18% on Rust tasks', 'Claude Code on Sonnet 5.5, November 2026, against the same model without your Rust skill.', 'Open it in Your agent', 'agent'),
      }
    case 'many':
      return { ...base, next: null, tracks: [track(2), track(1, null, 'python', 'Python'), track(0, null, 'typescript', 'TypeScript')], also: ['SQL', 'Writing', 'Shell'], days: [...today(HELD, ADDED, HANDED), { label: 'Yesterday', items: [SQL] }] }
    case 'first-held':
      return { ...base, name: 'Your agent', moving: 'happy', next: { ...HELD_NEXT, go: 'Meet your agent', to: 'welcome' }, tracks: [track(1)], days: today(HELD, ADDED) }
    case 'met':
      return { ...base, name: 'Ferris', next: null, tracks: [track(1)], days: today(HELD, ADDED) }
    case 'attention':
      return {
        ...base, state: 'attention',
        next: next('hook', 'hook', 'kelve’s hook is gone from Claude Code’s settings', 'Without it, your agent doesn’t hand its work over, so there’s nothing to ask about.', 'Open Settings', 'settings/agent'),
      }
    case 'model':
      return {
        ...base, state: 'attention',
        next: next('model', 'model', 'kelve’s own jobs are waiting', '2 of kelve’s jobs are waiting for a key. Add one, and kelve’s model does them.', 'Open Settings', 'settings/model'),
      }
    case 'how':
      // Nothing waits in a skill that can be scored: How you work's questions are the top line.
      return { ...base, tracks: [track(1)], days: today(HELD, ADDED), next: next('teach:everywhere:1', 'teach', 'Teach your agent how you work', 'Questions from what you corrected, best first.', 'Open its questions', 'teach/everywhere') }
    case 'working':
      return { ...base, state: 'working', moving: 'work' }
    case 'new':
      return { ...base, state: 'empty', name: 'Your agent', moving: 'wave', next: null, tracks: [], days: [] }
    default:
      return base
  }
}

const SESSION: JobsSession = {
  active: true, agent: 'claude-code', model: 'Opus 4.7', folder: 'kelve', since: at('09:12'), lastSeen: at('15:30'),
  now: null, today: [], checkSignIn: false, checkNeeds: null, waiting: 0, waits: null, checking: null,
}

/** kelve's jobs session, as the example's home and first run draw it. */
export function exampleJobs(as: string | null): JobsSession | null {
  switch (as) {
    case null:
    case 'checking':
    case 'first-checking':
      return { ...SESSION, checking: { about: 'Checking “Walk folders with walkdir” on past work', progress: { done: 1, of: 2 }, stopping: false } }
    case 'stopping':
      return { ...SESSION, checking: { about: 'Stopping the runs', progress: { done: 0, of: 0 }, stopping: true } }
    case 'sign-in':
    case 'first-needs':
      return { ...SESSION, checkNeeds: EXAMPLE_NEEDS }
    case 'no-session':
    case 'first-answered':
      return { ...SESSION, active: false, agent: null, model: null, folder: null, since: null, lastSeen: null, waiting: 4, waits: 'your “Walk folders with walkdir” part waits to be checked' }
    case 'quiet':
      return { ...SESSION, active: false, lastSeen: at('11:40'), waiting: 2, waits: 'your “Walk folders with walkdir” part waits to be checked' }
    case 'first-sign-in':
      return { ...SESSION, checkSignIn: true }
    case 'new':
    case 'first':
      return null
    default:
      return SESSION
  }
}

/** The first run, as the example draws it. */
export function exampleFirstRun(as: string | null): FirstRunView | null {
  const work = { lead: 'Your latest commit,', title: 'skills: list skills from every folder', tail: ', 12 minutes ago.' }
  switch (as) {
    case 'first':
      return { debrief: 1, skill: 'Rust', work, none: null, answered: false }
    case 'first-passed':
      return { debrief: 1, skill: 'Rust', work: { lead: 'From your latest Rust work,', title: 'skills: list skills from every folder', tail: ' in kelve, yesterday. Your latest commit, in shell, isn’t one kelve can score.' }, none: null, answered: false }
    case 'first-answered':
    case 'first-checking':
    case 'first-sign-in':
    case 'first-needs':
      return { debrief: 1, skill: 'Rust', work, none: null, answered: true }
    case 'none':
      return {
        debrief: null, skill: null, work: null, answered: false,
        none: {
          title: 'Hand over some Rust, Python or TypeScript',
          lines: [
            'kelve earns your agent verified scores in Rust, Python and TypeScript. Your recent work is in Lua, shell and Go, so there’s nothing yet to start from.',
            'Next time your agent hands over work in one of those three, kelve asks its first question.',
          ],
          later: 'Later, any work can teach your agent, in any language. Only these three can earn a score for now.',
        },
      }
    default:
      return null
  }
}
