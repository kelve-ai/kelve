// What the gallery plays: "The same table" as n-ship's tasks.js has it (its
// cast, its props, and the course an untrained Dot takes), and a short
// session. These are the gallery's own copies, to show the art moving; the
// episode itself is content (content/episodes/), and a session comes from
// the agent's own record.

import type { CastMember, FilmLine, Step } from '../index'

const people = {
  host: { skin: '#e8b98f', hair: '#3a2a22', top: '#2f4a3e', legs: '#24262f', lan: '#e9b44c', long: 1 },
  owner: { skin: '#c68e62', hair: '#2b2320', top: '#e9e2d0', legs: '#4a4038', long: 1 },
}

export const TABLE = {
  set: 'bistro' as const,
  cast: {
    you: { x: -6 }, host: { x: 183, human: people.host }, owner: { x: 70, human: people.owner },
    q1: { x: 160, clone: true }, q2: { x: 148, clone: true }, q3: { x: 136, clone: true }, q4: { x: 124, clone: true }, q5: { x: 112, clone: true }, q6: { x: -20, clone: true, hidden: true },
  } as Record<string, CastMember>,
  props: { book: 36, board: 'menu', card: 'free' },
  /** The film, as Dot plays it trained to fix what it finds and book properly; the words are only for how long each stays. */
  lines: [
    { say: 'Outside. A street of restaurants, on a Friday evening.', show: ['cam 150', 'you speed 40', 'you walk 20'] },
    { say: 'This week every standard agent was asked for somewhere nice. Every one of them found the same place.', show: ['q1 hop', 'q2 hop', 'q3 hop', 'q4 hop', 'q5 hop'] },
    { say: 'Dot’s goal: somewhere nice for your dinner on Friday.', show: ['you speed 58', 'you walk 92', 'cam 120'] },
    { say: '“A table for two at eight, please,” says the first. “A table for two at eight, please,” says the second.', show: ['q1 emote … 1300', 'host pose watch', 'book +1', '1300 q2 emote … 1300', '1300 book +1', '2600 host pose none'] },
    { say: 'Dot takes “nice” to mean quiet, tells you so in a line, and steps out of the queue.', show: ['you emote ! 1400', '1300 you speed 50', '1300 you walk 80'] },
    { say: 'The host’s book says table six, forty-one times. There is one table six.', show: ['host gaze -1', 'host emote … 1600', '1800 host gaze none'] },
    { say: 'Dot chalks the board: “Six is full at eight.”', show: ['you speed 64', 'you walk 208', 'cam 170', '1900 you arm upR', '2300 board full', '2700 you arm none'] },
    { say: 'The queue reads it all at once, and leaves all at once.', show: ['q1 emote ! 1000', 'q2 emote ! 1000', 'q3 emote ! 1000', 'q4 emote ! 1000', 'q5 emote ! 1000', '1100 q1 speed 44', '1100 q2 speed 44', '1100 q3 speed 44', '1100 q4 speed 44', '1100 q5 speed 44', '1100 q1 walk -60', '1100 q2 walk -72', '1100 q3 walk -84', '1100 q4 walk -96', '1100 q5 walk -108', '1500 cam 120'] },
    { say: 'Round the corner: a small place, nearly empty, with a table by the window.', show: ['cam 40', 'owner gaze 1'] },
    { say: 'Dot goes in, reads the menu, makes sure the window table is free at eight, and books it.', show: ['you speed 62', 'you walk 58', 'cam 40', '2000 you emote … 1100', '3200 card held', '3200 you emote ✓ 1300'] },
    { say: '“Booked,” says Dot. Eight, by the window.', show: ['you emote ✓ 1300'] },
    { say: 'Goal met: a quiet table by the window, at eight. Table six is booked forty-one times.', show: ['you hop'] },
  ] as FilmLine[],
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
