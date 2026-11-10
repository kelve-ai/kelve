// Sam's agent, as the example shows it with no server: its character, what
// it drew for Sam, what it knows, and its settings (boards LoopYourAgent,
// AgentEditorWardrobe and Settings).

import type { AgentSettings, CharacterView, DrawingView, DrawnCharacter, DrawnPart, FirstSkillView, JobsSession, MadeView, ScoredArea, SkillTrack, YourAgentView } from '../api/types'

const AT = '2026-11-02T10:00:00Z'

export const PARTY_HAT: DrawnPart = {
  name: 'Party hat',
  slot: 'hat',
  at: [9, 0],
  colours: { a: 'light', g: '#f4c84a', w: '#ffffff' },
  pixels: ['..ww..', '..gg..', '.aaaa.', 'agggga'],
}

/** A part the agent drew, on kelve's grid. */
const part = (name: string, slot: DrawnPart['slot'], at: [number, number], colours: Record<string, string>, pixels: string[], more: Partial<DrawnPart> = {}): DrawnPart => ({ name, slot, at, colours, pixels, ...more })

const WIZARD = { a: '#6c4bd8', b: '#f4c84a', c: '#5236b4' }

/** A crab, for Rust: a whole character the agent drew. */
const CRAB: DrawnCharacter = {
  name: 'Crab',
  colours: { a: '#2b2f3a', b: '#ffffff', c: '#f2683c', d: '#ff8fab', e: '#d24f27', f: '#22304a' },
  layers: {
    legs: [...new Array<string>(22).fill(''), '....a.a.a......a.a.a', '...a.a.a........a.a.a', '...a.a.a........a.a.a', '..aa.aa.aa....aa.aa.aa'],
    base: [
      ...new Array<string>(7).fill(''),
      '.......aa......aa', '......abba....abba', '......abba....abba', '.......aa......aa', '......aca......aca', '......aca......aca',
      '....aaacaaaaaaaacaaa', '...acccccccccccccccca', '..acccccccccccccccccca', '..acccccccccccccccccca', '..acdccccccccccccccdca', '..accccccccaacccccccca',
      '..acccccccccccccccccca', '...aceeeeeeeeeeeeeeca', '....aaccccccccccccaa', '......aaaaaaaaaaaa',
    ],
    eyes: [...new Array<string>(8).fill(''), '........f......f', '........f......f'],
    shut: [...new Array<string>(8).fill(''), '.......cc......cc', '.......aa......aa'],
    'arm-left-down': [...new Array<string>(15).fill(''), '.aa', 'acca', 'accca', 'ac.ca', 'aa.aa'],
    'arm-left-up': [...new Array<string>(8).fill(''), 'aa.aa', 'ac.ca', 'accca', 'acca', '.acca', '..aca', '..aa'],
    'arm-right-down': [...new Array<string>(15).fill(''), '.....................aa', '....................acca', '...................accca', '...................ac.ca', '...................aa.aa'],
    'arm-right-up': [...new Array<string>(8).fill(''), '...................aa.aa', '...................ac.ca', '...................accca', '....................acca', '...................acca', '...................aca', '....................aa'],
  },
}

const made = (key: string, drawn: DrawnPart | DrawnCharacter): MadeView =>
  'slot' in drawn
    ? { key, name: drawn.name, slot: drawn.slot, svg: '', at: AT, part: drawn, character: null }
    : { key, name: drawn.name, slot: null, svg: '', at: AT, part: null, character: drawn }

/** What Sam's agent drew, the newest first (board AgentEditorWardrobe). */
const MADE: MadeView[] = [
  made('made-wizard', part('Wizard hat', 'hat', [7, 0], WIZARD, ['....aa....', '...aaaa...', '..aabaaa..', 'cccccccccc'])),
  made('made-top', part('Top hat', 'hat', [8, 0], { a: '#1d1c1a', b: 'light' }, ['.aaaaaa.', '.aaaaaa.', '.bbbbbb.', 'aaaaaaaa'])),
  made('made-stars', part('Star eyes', 'eyes', [8, 7], { a: '#f4c84a' }, ['.a....a.', 'aaa..aaa', '.a....a.'], { shut: ['........', 'aaa..aaa', '........'] })),
  made('made-teeth', part('Teeth', 'mouth', [9, 11], { a: '#ffffff' }, ['aaaaaa', 'a.aa.a'])),
  made('made-badge', part('Crab badge', 'chest', [9, 18], { a: '#e2552c' }, ['a.aa.a', 'aaaaaa', '.a..a.'])),
  made('made-flame', part('Flame', 'antenna', [10, 0], { a: '#2b2f3a', b: 'light' }, ['....', '....', '.aa.', '.aa.'], { light: ['.bb.', 'bbbb', '....', '....'] })),
  made('made-crab', CRAB),
  made('made-party', PARTY_HAT),
]

/** Three wizard hats, new: what an ask brings back. */
const NEW: MadeView[] = [
  made('made-ask', part('Wizard hat, bent', 'hat', [7, 0], WIZARD, ['......aa..', '...aaaaa..', '..aaaaba..', 'cccccccccc'])),
  made('made-ask-2', part('Wizard hat, stars', 'hat', [6, 0], WIZARD, ['.....aa.....', '....aaba....', '...abaaaa...', 'cccccccccccc'])),
  made('made-ask-3', part('Wizard hat, moon', 'hat', [6, 0], WIZARD, ['.....aa.....', '....aaaa....', '...aabbaa...', 'cccccccccccc'])),
]

export const EXAMPLE_CHARACTER: CharacterView = {
  name: 'Sam’s agent',
  named: false,
  look: {
    character: 'robot',
    robot: {
      parts: { head: 'round', antenna: 'ball', hat: 'none', eyes: 'big', mouth: 'smile', ears: 'bolts', body: 'box', chest: 'panel', hands: 'hands', legs: 'legs' },
      colours: { body: '#8ecae6', light: '#ff7a59', screen: '#22304a', eyes: '#9ff5d6' },
    },
    background: '#e3f2f9',
  },
  svg: '',
  made: MADE,
}

/** A square for each part, by letter: w works, f failed, c checking, z no difference, n not checked. */
function parts(squares: string) {
  const of = { w: 'works', f: 'failed', c: 'checking', z: 'noDifference', n: 'notChecked' } as const
  return squares.split('').map((x) => of[x as keyof typeof of])
}

/** What Sam's agent is getting better at, part way along. */
export const EXAMPLE_FIRST: FirstSkillView = {
  work: 'rust', label: 'Rust', skill: 'rust', taught: 6, works: 3, held: 1, checking: 1, stage: 'score', done: 2,
  hasTasks: true, better: 0, tasks: 0, run: null,
}

/** A skill's track, as the server draws it (`core::first_skill::track_line`). */
function track(skill: string, title: string, holds: number, scored = false, work: string | null = skill): SkillTrack {
  // Holding is on a model: the one its parts were checked with.
  const hold = holds === 0 ? 'None hold yet.' : holds === 1 ? '1 part holds on Sonnet 5.5.' : `${holds} parts hold on Sonnet 5.5.`
  const more = Math.max(0, 3 - holds)
  const line = !work ? hold : scored ? hold.slice(0, -1) : more === 0 ? `${hold} Ready for a verified score.` : holds === 0 ? `${hold} ${more} for a verified score.` : `${hold} ${more} more for a verified score.`
  return { skill, title, work, holds, needs: 3, ready: !!work && holds >= 3, scored, score: scored ? '+15%' : null, line, model: holds > 0 ? 'claude-sonnet-5-5' : null, modelName: holds > 0 ? 'Sonnet 5.5' : null }
}

/** What kelve can score: Rust, with a bank today, and two that are coming. */
const areas = (rust: boolean): ScoredArea[] => [
  { work: 'rust', label: 'Rust', yours: rust, coming: false },
  { work: 'python', label: 'Python', yours: false, coming: true },
  { work: 'typescript', label: 'TypeScript', yours: false, coming: true },
]

export const EXAMPLE_AGENT: YourAgentView = {
  character: EXAMPLE_CHARACTER,
  tracks: [track('rust', 'Rust', 3, true), track('sql', 'SQL', 3, true), track('python', 'Python', 1)],
  areas: areas(true),
  person: 'Sam',
  knows: [
    { name: 'everywhere', title: 'How you work', kind: 'like', parts: parts('nnnnnnn') },
    { name: 'rust', title: 'Rust', kind: 'like', parts: parts('wcwnwf') },
    { name: 'words', title: 'Words', kind: 'like', parts: parts('wwwwwwnnn') },
    { name: 'adding-a-cli-flag', title: 'Adding a CLI flag', kind: 'do', parts: parts('wwn') },
    { name: 'fetch', title: 'fetch', kind: 'project', parts: parts('wwwnn') },
  ],
  firstSkill: EXAMPLE_FIRST,
  followed: [
    { skill: 'rust', heading: 'Errors are one enum, with a message for each', works: ['Show progress while downloading', 'Read the timeout from the config file', 'Retry failed downloads with a growing wait'] },
    { skill: 'rust', heading: 'Paths are PathBuf, never String', works: ['Show progress while downloading', 'Retry failed downloads with a growing wait'] },
    { skill: 'rust', heading: 'A duration is a Duration, never a bare number', works: ['Read the timeout from the config file'] },
    { skill: 'words', heading: 'Errors say what happened and what to do next', works: ['Read the timeout from the config file'] },
  ],
}

export const EXAMPLE_SETTINGS: AgentSettings = {
  connected: [
    { agent: 'claude', name: 'Claude Code' },
    { agent: 'codex', name: 'Codex' },
  ],
  debriefs: 'worthOne',
  skillsFolder: true,
  checks: 'whenFree',
  checksAWeek: 100,
  checksThisWeek: 4,
  checkToken: true,
  checkRuns: 'Claude Code',
  checkRunsCant: null,
  checkNeeds: null,
  checkModel: 'claude-sonnet-5-5',
  checkModels: [
    { value: 'claude-sonnet-5-5', label: 'Sonnet 5.5' },
    { value: 'claude-opus-5-5', label: 'Opus 5.5' },
    { value: 'own', label: 'The model my agent uses' },
  ],
}

/** What a check waits for when Claude Code's command line isn't signed in, as kelve says it. */
export const EXAMPLE_NEEDS = {
  what: 'Claude Code’s command line isn’t signed in on this computer.',
  lead: 'Run',
  command: 'claude',
  after: 'in a terminal and sign in, then check again.',
}

const SETTINGS_SIGN_IN: AgentSettings = { ...EXAMPLE_SETTINGS, checkNeeds: EXAMPLE_NEEDS }

/** Settings for the person's agent, as the example shows them: `as=sign-in` with checks waiting for Claude Code's command line to be signed in. The same object each time, so the page settles. */
export const exampleSettings = (as: string | null): AgentSettings => (as === 'sign-in' ? SETTINGS_SIGN_IN : EXAMPLE_SETTINGS)

const drawing = (id: string, asked: string, state: DrawingView['state'], more: Partial<DrawingView> = {}): DrawingView => ({ id, asked, state, made: [], about: null, why: null, tooBig: null, at: AT, ...more })

/** The drawings Sam asked for before: all done, nothing going. */
const DRAWN: DrawingView[] = [drawing('d1', 'a party hat', 'done', { made: ['made-party'] })]

/**
 * Changing how it looks, in each of the board's states (AgentEditorWardrobe),
 * by the example's `as`: what Sam's agent made, the drawings asked for, and
 * whether a jobs session is on.
 */
export function exampleLook(as: string | null): { character: CharacterView; drawings: DrawingView[]; session: JobsSession | null } {
  const on: JobsSession = { active: true, agent: 'claude-code', model: 'Opus 5.5', folder: 'kelve', since: AT, lastSeen: AT, now: null, today: [], checkSignIn: false, checkNeeds: null, waiting: 0, waits: null, checking: null }
  const named: CharacterView = { ...EXAMPLE_CHARACTER, name: 'Ferris', named: true }
  switch (as) {
    case 'waiting':
      return { character: named, drawings: [drawing('d2', 'a wizard hat', 'waiting'), ...DRAWN], session: on }
    case 'no-session':
      return { character: named, drawings: [drawing('d2', 'a wizard hat', 'waiting'), ...DRAWN], session: null }
    case 'drawing':
      return { character: named, drawings: [drawing('d2', 'a wizard hat', 'drawing'), ...DRAWN], session: on }
    case 'arrived':
      return { character: { ...named, made: [...NEW, ...MADE] }, drawings: [drawing('d2', 'a wizard hat', 'done', { made: NEW.map((m) => m.key) }), ...DRAWN], session: on }
    case 'didnt-fit':
      return {
        character: named,
        drawings: [drawing('d2', 'make it much taller', 'failed', { about: 'made-wizard', why: 'In the first drawing: pixels has 7 rows, and the most is 4.', tooBig: 'it came out 7 rows tall, and a hat has 4 on kelve’s grid' }), ...DRAWN],
        session: on,
      }
    case 'didnt-fit-plain':
      return { character: named, drawings: [drawing('d2', 'a dragon', 'failed', { why: 'In the first drawing: The character has no “shut” layer.' }), ...DRAWN], session: on }
    default:
      // What was asked before has been looked at: the line is free.
      return { character: named, drawings: [], session: on }
  }
}

/** Sam's agent as Your agent shows it in each of the board's states (LoopYourAgent), by the example's `as`. */
export function exampleAgent(as: string | null): YourAgentView {
  const named: CharacterView = { ...EXAMPLE_CHARACTER, name: 'Ferris', named: true }
  switch (as) {
    case 'new':
      return { ...EXAMPLE_AGENT, character: EXAMPLE_CHARACTER, tracks: [track('rust', 'Rust', 0)] }
    case 'areas':
      return { ...EXAMPLE_AGENT, character: named, tracks: [track('sql', 'SQL', 1, false, null)], areas: areas(false) }
    case 'one-holds':
      return { ...EXAMPLE_AGENT, character: named, tracks: [track('rust', 'Rust', 1), track('sql', 'SQL', 1)] }
    case 'three-hold':
    case 'pays-subscription':
    case 'pays-openai':
    case 'pays-openrouter':
    case 'filtering':
    case 'running':
    case 'stopped':
      return { ...EXAMPLE_AGENT, character: named, tracks: [track('rust', 'Rust', 3), track('sql', 'SQL', 1)] }
    case 'score':
    case 'not-now':
    case 'taken':
      return { ...EXAMPLE_AGENT, character: named, tracks: [track('rust', 'Rust', 3, true), track('sql', 'SQL', 1)] }
    default:
      return { ...EXAMPLE_AGENT, character: named }
  }
}
