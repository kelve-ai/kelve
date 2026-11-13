// The ship's day. The standard agents keep a routine by the clock on the
// person's computer: breakfast from six, the gym from nine, lunch at twelve,
// a quiet afternoon, dinner at six, winding down from eight, and from eleven
// they are asleep in the pods. A happening is what they are all doing in the
// rooms with no job: which parts of the day it belongs to, how many of them
// are in the gym and the cafeteria and what they are doing there, whether
// the pods are full, and how they all take it when yours walks through
// (`pass`). It is only seen, never said. One is picked each time the card is
// seen again, never the same twice running; `rare` ones seldom.
//
// Adding one is adding a line here; a new thing for them to do is a few
// lines of drawing in card.ts.

/** What the standard ones can be doing. */
export type Doing = 'lift' | 'jog' | 'jump' | 'stare' | 'line' | 'eat' | 'queue' | 'toast' | 'party' | 'read' | 'sleepq'

/** How they all take it when yours comes through their room. */
export type Pass = 'watch' | 'wave' | 'still' | 'dots' | 'hop' | 'none' | 'stir'

/** A part of the day. */
export type Period = 'breakfast' | 'morning' | 'lunch' | 'afternoon' | 'dinner' | 'evening' | 'night'

export interface Happening {
  id: string
  when: readonly Period[]
  gym?: readonly [number, Doing]
  cafe?: readonly [number, Doing]
  pods?: boolean
  pass: Pass
  /** Which room a line about it is about, when it fills both. */
  of?: 'gym' | 'cafe'
  rare?: boolean
}

/** Which part of the day each hour belongs to: from this hour, this part. */
export const DAY: ReadonlyArray<readonly [number, Period]> = [[6, 'breakfast'], [9, 'morning'], [12, 'lunch'], [14, 'afternoon'], [18, 'dinner'], [20, 'evening'], [23, 'night']]

export const HAPPENINGS: readonly Happening[] = [
  { id: 'breakfast', when: ['breakfast'], cafe: [5, 'eat'], pass: 'watch' },
  { id: 'early', when: ['breakfast'], cafe: [6, 'queue'], pass: 'dots' },
  { id: 'early-gym', when: ['breakfast'], gym: [3, 'jog'], cafe: [2, 'queue'], pass: 'none', of: 'gym' },
  { id: 'legs', when: ['morning', 'evening'], gym: [4, 'lift'], pass: 'watch' },
  { id: 'step', when: ['morning', 'afternoon'], gym: [5, 'jog'], pass: 'none' },
  { id: 'jumps', when: ['morning', 'evening'], gym: [6, 'jump'], pass: 'still' },
  { id: 'alone', when: ['morning', 'afternoon', 'evening'], gym: [1, 'lift'], pass: 'watch' },
  { id: 'lunch', when: ['lunch'], cafe: [5, 'eat'], pass: 'wave' },
  { id: 'lunch-queue', when: ['lunch', 'dinner'], cafe: [5, 'queue'], pass: 'hop' },
  { id: 'menu', when: ['lunch', 'dinner', 'afternoon'], cafe: [4, 'read'], pass: 'none' },
  { id: 'about', when: ['afternoon'], gym: [2, 'lift'], cafe: [3, 'eat'], pass: 'watch' },
  { id: 'clock', when: ['afternoon', 'evening'], gym: [5, 'stare'], pass: 'none' },
  { id: 'dinner', when: ['dinner'], cafe: [5, 'eat'], pass: 'dots' },
  { id: 'stretch', when: ['evening'], gym: [2, 'jump'], cafe: [4, 'eat'], pass: 'wave', of: 'gym' },
  { id: 'asleep', when: ['night'], pods: true, pass: 'none' },
  { id: 'stir', when: ['night'], pods: true, pass: 'stir' },
  { id: 'dream', when: ['night'], pods: true, pass: 'dots' },
  /* seldom */
  { id: 'toast', rare: true, when: ['breakfast', 'lunch', 'dinner'], cafe: [6, 'toast'], pass: 'none' },
  { id: 'birthday', rare: true, when: ['lunch', 'afternoon', 'dinner'], cafe: [5, 'party'], pass: 'wave' },
  { id: 'drill', rare: true, when: ['morning', 'afternoon', 'evening'], gym: [6, 'line'], pass: 'none' },
  { id: 'first', rare: true, when: ['night'], cafe: [6, 'sleepq'], pass: 'none' },
]

/** The part of the day an hour is in. */
export function periodOf(hour: number): Period {
  let p: Period = 'night'
  for (const [from, name] of DAY) if (hour >= from) p = name
  return p
}

/** A happening by its name. */
export function happening(id: string): Happening | undefined {
  return HAPPENINGS.find((h) => h.id === id)
}

/**
 * The happening for this hour: the one last seen if it still belongs to this
 * part of the day, or one picked from those that do, never the one last seen,
 * the rare ones a seventh as often. `random` is a number in [0, 1).
 */
export function pickHappening(hour: number, last: string | null, random: number, force = false): Happening {
  const p = periodOf(hour), was = last ? happening(last) : undefined
  if (!force && was && was.when.includes(p)) return was
  const pool = HAPPENINGS.filter((h) => h.when.includes(p) && h.id !== last), wt = (h: Happening) => (h.rare ? 0.14 : 1)
  let r = random * pool.reduce((n, h) => n + wt(h), 0)
  return pool.find((h) => (r -= wt(h)) <= 0) ?? pool[0]
}

/** Where the standard agents are at this happening: the gym or the cafeteria (asleep, the pods are over the gym). */
export function greyRoom(h: Happening): 'gym' | 'cafe' {
  return h.cafe && !h.gym ? 'cafe' : 'gym'
}
