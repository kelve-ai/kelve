// Sam's agent, as the example shows it with no server: its character, a
// party hat it drew, what it knows, Fits you, and its settings (boards
// YourAgent, Customise and Settings).

import type { AgentSettings, CharacterView, DrawingView, DrawnPart, FirstSkillView, YourAgentView } from '../api/types'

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
  work: 'rust', label: 'Rust', skill: 'rust', taught: 6, works: 3, held: 1, checking: 1, stage: 'pick', done: 2,
  picked: 0, of: 0, hasTasks: true, better: 0, tasks: 0, run: null,
}

export const EXAMPLE_AGENT: YourAgentView = {
  character: EXAMPLE_CHARACTER,
  knows: [
    { name: 'everywhere', title: 'Everywhere', kind: 'like', parts: parts('wwwwwzn') },
    { name: 'rust', title: 'Rust', kind: 'like', parts: parts('wcwnwf') },
    { name: 'words', title: 'Words', kind: 'like', parts: parts('wwwwwwnnn') },
    { name: 'adding-a-cli-flag', title: 'Adding a CLI flag', kind: 'do', parts: parts('wwn') },
    { name: 'fetch', title: 'fetch', kind: 'project', parts: parts('wwwnn') },
  ],
  firstSkill: EXAMPLE_FIRST,
  fits: { picked: 9, of: 11, tests: [true, true, true, true, true, true, true, true, true, false, false] },
  fitsReady: 0,
  fitsOpen: true,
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
  jobsInSessions: true,
  checks: 'whenFree',
  checksAWeek: 20,
  checksThisWeek: 4,
}

export const EXAMPLE_DRAWINGS: DrawingView[] = [
  { id: 'd2', asked: 'a cat with a bell', state: 'waiting', made: null, why: null, at: AT },
  { id: 'd1', asked: 'a party hat', state: 'done', made: 'made-party', why: null, at: AT },
]
