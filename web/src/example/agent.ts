// Sam's agent, as the example shows it with no server: its character, a
// party hat it drew, what it knows, and its settings (boards LoopYourAgent,
// Customise and Settings).

import type { AgentSettings, CharacterView, DrawingView, DrawnPart, FirstSkillView, SkillTrack, YourAgentView } from '../api/types'

const AT = '2026-11-02T10:00:00Z'

export const PARTY_HAT: DrawnPart = {
  name: 'Party hat',
  slot: 'hat',
  at: [9, 0],
  colours: { a: 'light', g: '#f4c84a', w: '#ffffff' },
  pixels: ['..ww..', '..gg..', '.aaaa.', 'agggga'],
}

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
  made: [{ key: 'made-party', name: 'Party hat', slot: 'hat', svg: '', at: AT, part: PARTY_HAT, character: null }],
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

export const EXAMPLE_AGENT: YourAgentView = {
  character: EXAMPLE_CHARACTER,
  tracks: [track('rust', 'Rust', 3, true), track('sql', 'SQL', 3, true), track('python', 'Python', 1)],
  person: 'Sam',
  knows: [
    { name: 'everywhere', title: 'Everywhere', kind: 'like', parts: parts('wwwwwzn') },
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

export const EXAMPLE_DRAWINGS: DrawingView[] = [
  { id: 'd2', asked: 'a cat with a bell', state: 'waiting', made: null, why: null, at: AT },
  { id: 'd1', asked: 'a party hat', state: 'done', made: 'made-party', why: null, at: AT },
]

/** Sam's agent as Your agent shows it in each of the board's states (LoopYourAgent), by the example's `as`. */
export function exampleAgent(as: string | null): YourAgentView {
  const named: CharacterView = { ...EXAMPLE_CHARACTER, name: 'Ferris', named: true }
  switch (as) {
    case 'new':
      return { ...EXAMPLE_AGENT, character: EXAMPLE_CHARACTER, tracks: [track('rust', 'Rust', 0)] }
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
