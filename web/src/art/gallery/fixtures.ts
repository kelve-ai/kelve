// What the gallery plays: the people out in the street and who stands
// where in it, and a short session. These are the gallery's own copies, to
// show the art moving; a session comes from the agent's own record.

import { GREY_LOOK, type Actor, type Look, type Person, type Step } from '../index'

/** Two people out in the real world: the host at the stand, and the café's owner. */
export const PEOPLE: Record<'host' | 'owner', Person> = {
  host: { skin: '#e8b98f', hair: '#3a2a22', top: '#2f4a3e', legs: '#24262f', lan: '#e9b44c', long: 1 },
  owner: { skin: '#c68e62', hair: '#2b2320', top: '#e9e2d0', legs: '#4a4038', long: 1 },
}

/** The street on a Friday evening: its props, and everyone in it, a queue of standard ones at the host's stand. */
export const STREET = {
  props: { book: 36, board: 'menu', card: 'free' },
  cast: (look: Look): Actor[] => [
    { id: 'you', look, x: 30, z: 3 },
    { id: 'host', look: GREY_LOOK, h: PEOPLE.host, x: 183, z: 2 },
    { id: 'owner', look: GREY_LOOK, h: PEOPLE.owner, x: 70, z: 2 },
    ...[160, 148, 136, 124, 112].map((x, i): Actor => ({ id: `q${i + 1}`, look: GREY_LOOK, clone: true, x, z: 1 })),
  ],
}

/** A short session: asked, read, a reminder from kelve, an edit, a test that fails, an edit, a pass, and the report. */
export const SESSION: Step[] = [
  { do: 'you' },
  { do: 'read', i: 2 },
  { do: 'think' },
  { do: 'kelve', then: { next: 'run', way: 'careful' } },
  { do: 'edit', slot: 1 },
  { do: 'run', lamps: 'ggr' },
  { do: 'edit', slot: 2 },
  { do: 'run', lamps: 'ggg' },
  { do: 'say', n: 2 },
]
