// The workshop's room. One room, six stations, always in the same places:
//
//   the hatch    hand                  a helper lives behind it
//   the shelves  read, search
//   the bench    edit                  three pieces in a cradle; the middle one is the job
//   the plate    you, ask, say         the person, as a hologram
//   the machine  run                   a lever, something that turns over, five lamps
//   the board    plan
//
// An area of skill is a skin: its colours, how each station is dressed, and
// what the things a hand can hold look like. A skin never moves a station or
// changes what a channel means, so every clip plays in every skin.
//
// The sandbox is a simulation and looks like one: the room puts itself
// together, a station at a time, from the floor up (`env.build`), its floor
// keeps a grid of light, and now and then a line of it shimmers. A skin may
// redraw the room's shell and each station's fixed parts, which is how the
// last skin, `desk`, is the person's own place out in the real world (a
// session in the log) and not a room of the ship at all.
//
// The prototype's room.js, typed.

import { FLOOR, H } from '../agent'
import { PAL } from '../palette'
import { ctx, disc, hash, line, P, R, rows } from '../pixels'
import { ITEMS, RW, wash, type Fig, type Item, type Rig } from './rig'
import type { Val } from './clip'

/** Where things are. Clips reach for these, so a skin can't move them. */
export const GEO = {
  spine: (i: number) => 40 + i * 4,
  rowY: [22, 33, 44],
  piece: [91, 94, 97],
  pieceY: 46,
  bin: 119,
  holo: 132,
  lever: [160, 51] as [number, number],
  lamp: (i: number) => 164 + i * 5,
  lampY: 17,
  slot: (i: number): [number, number] => [201 + (i >> 1) * 5, i % 2 ? 44 : 38],
  stand: { hand: 26, read: 49, edit: 80, talk: 143, run: 147, plan: 187 } as Record<string, number>,
  cam: { hand: 24, read: 58, edit: 96, talk: 139, run: 166, plan: 198 } as Record<string, number>,
}
/** The lever's knob, for how far it has been pulled. */
export function knob(k: number): [number, number] {
  const an = ((12 - 62 * k) * Math.PI) / 180
  return [GEO.lever[0] + Math.round(Math.sin(an) * 7), GEO.lever[1] - Math.round(Math.cos(an) * 7)]
}

/** What a station is drawn from, this frame. */
export interface Env {
  /** A channel's value now. */
  v: (key: string) => Val
  /** A channel's value now, as a number. */
  n: (key: string) => number
  /** The film's frame. */
  F: number
  left: number
  vw: number
  skin: Skin
  you: Rig
  actors: Fig[]
  /** How far the simulation has put itself together, 0 to 1. */
  build: number
  /** The person's own place by lamplight. */
  late: boolean
}

type Dress = { art?: readonly string[]; ax?: number; ay?: number; map?: Record<string, string>; frames?: ReadonlyArray<{ art: readonly string[]; ax: number; ay: number }> }

/** An area of skill: how each station is dressed. */
export interface Skin {
  name: string
  wall: readonly string[]
  page: string
  page2: string
  cover: string
  inkd: string
  faint: string
  wood: readonly string[]
  items: Record<string, Dress>
  real?: boolean
  dim?: number
  back?: string
  knob?: string
  map?: number
  string?: string
  spine(x: number, y: number, s: number, r: number): void
  pieces(env: Env, x: number, y: number, i: number, state: string): void
  bench(env: Env, sh: number): void
  machine(env: Env, sx: number, fly: number, run: number): void
  board(env: Env): void
  noteCol(i: number): string
  shell?(env: Env, a: number, w: number): void
  hatch?(env: Env): void
  door?(env: Env, hh: number): void
  bin?(env: Env): void
  person?(env: Env, h: number): void
  rail?(env: Env): void
  lamp?(env: Env, i: number, x: number, s: string, fl: boolean): void
  lever?(env: Env, kx: number, ky: number): void
  front?(env: Env, a: number, w: number): void
}

/* ---------- what a hand can hold ---------- */
const BASE: Record<string, Item & { drawOpen?: true }> = {
  file: { art: ['###..', '#####', '#ccc#', '#####', '#####', '#####'], ax: 0, ay: 5 },
  open: { drawOpen: true },
  torch: { art: ['w', '#', '#'], ax: 0, ay: 2, map: { '#': PAL.metal, w: PAL.cream } },
  tool: { frames: [{ art: ['###', '###', '.h.', '.h.'], ax: 1, ay: 3 }, { art: ['...##', 'hhh##', '...##'], ax: 0, ay: 1 }, { art: ['.h.', '.h.', '###', '###'], ax: 1, ay: 0 }], map: { '#': PAL.metal, h: PAL.warm2 } },
  piece: { art: ['l##', '#d#', '###', '###'], ax: 1, ay: 3 },
  old: { frames: [{ art: ['l##', '#r#', '##r', '###'], ax: 1, ay: 3 }, { art: ['####', 'l#r#', '##r#'], ax: 1, ay: 2 }] },
  note: { frames: [{ art: ['nnnn', 'nnnn', 'nkkn', 'nnnn'], ax: 0, ay: 0 }, { art: ['.nnnn', 'nkkn.', 'nnnn.'], ax: 0, ay: 0 }] },
  parcel: { art: ['bsbbb', 'sssss', 'bsbbb', 'bsbbb'], ax: 2, ay: 4, map: { b: '#b88c5f', s: PAL.cream2 } },
  report: { art: ['pppp', 'pggp', 'pppp', 'pkkp', 'pppp'], ax: 1, ay: 5, map: { p: PAL.cream, g: PAL.green2, k: PAL.cream2 } },
  /* what kelve sends: a slip with a red seal */
  slip: { frames: [{ art: ['ppppp', 'pkkkp', 'ppppp', 'pprpp'], ax: 0, ay: 3 }, { art: ['.ppp.', 'ppkpp', '.prp.'], ax: 0, ay: 2 }], map: { p: PAL.cream, k: PAL.cream2, r: PAL.kelve } },
  slipo: { art: ['ppppppp', 'pkkkkkp', 'ppppppp', 'pkkkppp', 'ppprppp'], ax: 0, ay: 4, map: { p: PAL.cream, k: PAL.ink, r: PAL.kelve } },
  tape: { art: ['ttttt', 'tutut'], ax: 2, ay: 1, map: { t: PAL.tape, u: PAL.tape2 } },
}
/* open: two pages, two lines on each, and how far down them it has read */
const drawOpen = (x: number, y: number, a: Fig, flip: boolean, k: Skin, rp: number) => {
  const pg = Math.round(a.hf || 0), X = flip ? x - 8 : x, Y = y - 5
  R(X, Y, 9, 6, k.page); R(X + 4, Y, 1, 6, k.page2); R(X, Y + 5, 9, 1, k.cover); P(X, Y, k.cover); P(X + 8, Y, k.cover)
  if (pg === 1) { R(X + 5, Y - 1, 3, 1, k.page); R(X + 7, Y, 2, 5, k.cover) }
  if (pg === 2) { R(X + 4, Y - 2, 1, 7, k.page); R(X + 5, Y, 4, 5, k.page2) }
  for (let i = 0; i < 4; i++) {
    const lx = X + 1 + (i > 1 ? 5 : 0), ly = Y + 1 + (i % 2) * 2
    if (pg && i > 1) continue
    R(lx, ly, 2, 1, rp >= i + 1 ? k.inkd : rp > i ? PAL.warm2 : k.faint)
  }
}

/* ---------- the three skins of the ship ---------- */
const workshop: Skin = {
  name: 'software', wall: [PAL.k2, PAL.k1, PAL.k3, PAL.k4],
  page: PAL.cream, page2: PAL.cream2, cover: '#c9a15a', inkd: PAL.ink, faint: '#e0d4b8',
  wood: [PAL.k4, PAL.k5, PAL.k1, PAL.k3],
  items: { file: { map: { '#': '#c9a15a', c: PAL.cream } }, piece: { map: { '#': PAL.teal, l: '#b6f0e6', d: PAL.teal2 } }, old: { map: { '#': PAL.metal3, l: PAL.metal2, r: PAL.red2 } }, note: { map: { n: PAL.cream, k: PAL.cream2 } } },
  spine(x, y, s, r) {
    const h = 6 + Math.floor(hash(s * 3 + 1) * 3)
    if (r === 2) { R(x, y - 6, 3, 7, '#c9a15a'); R(x, y - 6, 1, 7, '#dcb876'); P(x + 1, y - 4, [PAL.cream, PAL.teal, PAL.red, PAL.cream, PAL.warm][s % 5]); P(x + 2, y - 7, '#c9a15a'); return }
    const col = [PAL.k4, PAL.metal3, PAL.k5, PAL.k4, PAL.metal3][Math.floor(hash(s * 7) * 5)]
    R(x, y - h + 1, 3, h, col); R(x, y - h + 1, 1, h, PAL.k5); P(x + 1, y - h + 3, [PAL.teal2, PAL.warm2, PAL.cream2, PAL.teal2][s % 4])
  },
  pieces(_env, x, y, _i, state) {
    const m = state === 'new' ? frame0('piece') : state === 'old' ? frame0('old') : { art: ['l##', '#d#', '###', '###'], map: { '#': PAL.metal2, l: PAL.metal, d: PAL.metal3 } }
    rows(x, y, m.art, m.map ?? ITEMS.old.map ?? {})
  },
  bench(_env, sh) {
    const y = 50 + sh
    R(88, y, 28, 1, PAL.metal); R(88, y + 1, 28, 1, PAL.metal3); R(90, y + 2, 1, 2 - sh, PAL.metal3); R(113, y + 2, 1, 2 - sh, PAL.metal3); P(90, y - 1, PAL.k5); P(100, y - 1, PAL.k5); rows(104, y - 2, ['.##.#', '#####'], { '#': PAL.k4 })
    /* a board of tools on the wall, and a lamp on an arm */
    R(92, 27, 15, 11, PAL.k1); R(92, 27, 15, 1, PAL.k3); rows(94, 29, ['#.#..#...##', '###..#...##', '.#...#....#', '.#..###...#', '.#........#'], { '#': PAL.k4 })
    R(114, 30, 1, 5, PAL.k4); line(114, 34, 110, 36, PAL.k4); R(107, 36, 4, 1, PAL.warm2); R(106, 37, 6, 1, PAL.warm); R(107, 38, 4, 1, PAL.cream)
  },
  machine(_env, sx, fly, run) {
    R(162 + sx, 41, 27, 13, PAL.metal3); R(162 + sx, 41, 27, 1, PAL.metal2); R(162 + sx, 53, 27, 1, PAL.k4); R(163 + sx, 42, 1, 11, PAL.metal2)
    /* the flywheel: a rim, two spokes, and one bright rivet to show it turning */
    const cx = 170 + sx, cy = 47, an = fly * Math.PI * 2, ph = Math.floor(fly * 8) % 2
    disc(cx, cy, 4, PAL.k0); disc(cx, cy, 4, PAL.metal2); disc(cx, cy, 3, PAL.k1)
    if (ph) { line(cx - 2, cy - 2, cx + 2, cy + 2, PAL.k4); line(cx - 2, cy + 2, cx + 2, cy - 2, PAL.k4) } else { R(cx - 3, cy, 7, 1, PAL.k4); R(cx, cy - 3, 1, 7, PAL.k4) }
    P(cx, cy, PAL.metal); P(cx + Math.round(Math.cos(an) * 3), cy + Math.round(Math.sin(an) * 3), PAL.cream)
    R(175 + sx, 47, 3, 1, PAL.k4)
    /* the piston */
    R(178 + sx, 37, 8, 4, PAL.k4); R(178 + sx, 37, 8, 1, PAL.k5); R(180 + sx, 43, 4, 8, PAL.k0); const po = Math.round(2 + 2 * Math.sin(an)); R(180 + sx, 43 + po, 4, 2, PAL.warm2); R(181 + sx, 45 + po, 2, 6 - po, PAL.metal2)
    R(185 + sx, 33, 2, 8, PAL.metal3); R(184 + sx, 32, 4, 1, PAL.metal2); R(185 + sx, 33, 1, 8, PAL.metal2)
    P(187 + sx, 44, run === 2 ? PAL.red : run ? PAL.amber : PAL.green)
  },
  board() { R(201, 49, 1, 5, PAL.k4); R(216, 49, 1, 5, PAL.k4); R(199, 35, 20, 15, PAL.k4); R(200, 36, 18, 13, PAL.k1) },
  noteCol: (i) => [PAL.cream, PAL.warm, PAL.cream, '#bfe6df', PAL.cream, PAL.warm][i],
}
const research: Skin = {
  name: 'research', wall: ['#262340', '#1c1a31', '#33305a', '#4a4578'],
  page: PAL.cream, page2: PAL.cream2, cover: '#8a3a3a', inkd: PAL.ink, faint: '#e0d4b8',
  items: { file: { art: ['#####', '#ccc#', '#####', '#####', '#####', '#####'], ax: 0, ay: 5, map: { '#': '#8a3a3a', c: PAL.warm } }, piece: { art: ['nnn', 'ngn', 'nnn', 'ngn'], ax: 1, ay: 3, map: { n: PAL.cream, g: PAL.green2 } }, old: { frames: [{ art: ['nnn', 'nrn', 'nnn', 'nrn'], ax: 1, ay: 3 }, { art: ['nnnn', 'nrnr', 'nnnn'], ax: 1, ay: 2 }], map: { n: PAL.cream2, r: PAL.red } }, tool: { frames: [{ art: ['.q.', '.#.', '.#.', '.k.'], ax: 1, ay: 3 }, { art: ['....', 'k##q', '....'], ax: 0, ay: 1 }, { art: ['.k.', '.#.', '.#.', '.q.'], ax: 1, ay: 0 }], map: { '#': '#4a5a8c', q: PAL.cream2, k: PAL.ink } }, note: { map: { n: PAL.cream, k: PAL.warm2 } } },
  spine(x, y, s, r) { const h = r === 2 ? 7 : 5 + Math.floor(hash(s * 3 + 1) * 4), col = r === 2 ? '#8a3a3a' : ['#2f6f6a', '#b98a3a', '#4a5a8c', '#6b4a7a', '#7d7466', '#3f6a4a'][Math.floor(hash(s * 7) * 6)]; R(x, y - h + 1, 3, h, col); R(x, y - h + 1, 1, h, 'rgba(255,255,255,0.16)'); R(x, y - h + 3, 3, 1, r === 2 ? PAL.warm : 'rgba(255,244,220,0.5)'); if (r === 2) R(x, y - 1, 3, 1, PAL.warm2) },
  wood: ['#6a4632', '#8a6044', '#2a1f2c', '#553726'],
  pieces(_env, x, y, _i, state) { const m = state === 'new' ? frame0('piece') : state === 'old' ? frame0('old') : { art: ['nnn', 'nkn', 'nnn', 'nkn'], map: { n: PAL.cream, k: PAL.cream2 } }; rows(x, y, m.art, m.map ?? ITEMS.old.map ?? {}) },
  bench(_env, sh) {
    const y = 50 + sh, w = this.wood
    R(88, y, 28, 1, w[1]); R(88, y + 1, 28, 1, w[0]); R(89, y + 2, 2, 2 - sh, w[3]); R(113, y + 2, 2, 2 - sh, w[3]); R(90, y - 1, 11, 1, '#3f6a4a')
    /* a reading lamp with a green shade */
    R(111, 42 + sh, 1, 8, PAL.warm3); R(106, 41 + sh, 6, 1, '#3f9a6a'); R(105, 42 + sh, 8, 1, '#2f7d55'); R(107, 43 + sh, 4, 1, PAL.cream)
    R(92, 26, 16, 12, w[0]); R(93, 27, 14, 10, PAL.k1); rows(95, 29, ['#########', '.........', '#######..', '.........', '########.', '.........', '#####....'], { '#': '#5b5878' })
  },
  /* a reader: two reels, and the claim under a lens */
  machine(_env, sx, fly, run) {
    const w = this.wood
    R(162 + sx, 44, 27, 10, w[0]); R(162 + sx, 44, 27, 1, w[1]); R(162 + sx, 53, 27, 1, w[3])
    ;[168, 182].forEach((cx, j) => { const an = fly * Math.PI * 2 * (j ? 1 : -1) + j; disc(cx + sx, 38, 4, PAL.metal3); disc(cx + sx, 38, 3, PAL.k1); P(cx + sx, 38, PAL.metal); P(cx + sx + Math.round(Math.cos(an) * 3), 38 + Math.round(Math.sin(an) * 3), PAL.cream); P(cx + sx - Math.round(Math.cos(an) * 2), 38 - Math.round(Math.sin(an) * 2), PAL.k5) })
    R(168 + sx, 43, 15, 1, PAL.k0); R(172 + sx, 47, 7, 4, PAL.cream); R(173 + sx, 48, 5, 1, PAL.cream2); R(173 + sx, 50, 3, 1, PAL.cream2)
    R(175 + sx, 30, 1, 14, PAL.metal3); R(173 + sx, 44, 5, 2, run ? PAL.warm : PAL.metal3); if (run) { P(172 + sx, 46, PAL.warm2); P(178 + sx, 46, PAL.warm2) } P(187 + sx, 46, run === 2 ? PAL.red : run ? PAL.amber : PAL.green)
  },
  board() { const w = this.wood; R(201, 49, 1, 5, w[3]); R(216, 49, 1, 5, w[3]); R(199, 35, 20, 15, w[0]); R(200, 36, 18, 13, '#4a3a34') },
  noteCol: (i) => [PAL.cream, PAL.cream, PAL.warm, PAL.cream, '#cfe0c0', PAL.cream][i], string: PAL.red,
}
const planning: Skin = {
  name: 'planning', wall: ['#1f2a40', '#172033', '#2b3b5c', '#44598a'],
  page: '#e9dfc4', page2: '#cfc5a6', cover: '#cfc5a6', inkd: '#3f66a8', faint: '#d6ccb0', map: 1,
  wood: ['#3a4a6b', '#55688f', '#141b2c', '#2b3854'],
  items: { file: { art: ['.ooo.', 'o###o', 'o###o', 'o###o', 'o###o', '.ooo.'], ax: 0, ay: 5, map: { '#': '#e9dfc4', o: '#b9ad8c' } }, piece: { art: ['.gg', '.g.', '.#.', '###'], ax: 1, ay: 3, map: { '#': PAL.metal, g: PAL.green } }, old: { frames: [{ art: ['.rr', '.r.', '.#.', '###'], ax: 1, ay: 3 }, { art: ['#...', '##rr', '#...'], ax: 1, ay: 2 }], map: { '#': PAL.metal2, r: PAL.red } }, tool: { frames: [{ art: ['.#.', '.#.', '.#.', '.h.'], ax: 1, ay: 3 }, { art: ['....', 'h###', '....'], ax: 0, ay: 1 }, { art: ['.h.', '.#.', '.#.', '.#.'], ax: 1, ay: 0 }], map: { '#': PAL.cream2, h: PAL.warm2 } }, note: { map: { n: '#cfe0f3', k: '#3f66a8' } } },
  /* rolled maps, seen end on */
  spine(x, y, s, r) { const col = r === 2 ? '#e9dfc4' : ['#cfc5a6', '#b9ad8c', '#d8ceb4'][s % 3]; R(x, y - 5, 3, 5, PAL.k0); disc(x + 1, y - 2, 1, col); P(x + 1, y - 2, r === 2 ? '#3f66a8' : '#8d8468'); if (hash(s) > 0.5) { disc(x + 1, y - 6, 1, '#b9ad8c'); P(x + 1, y - 6, '#8d8468') } },
  pieces(_env, x, y, _i, state) { const m = state === 'new' ? frame0('piece') : state === 'old' ? frame0('old') : { art: ['.ww', '.w.', '.#.', '###'], map: { '#': PAL.metal, w: PAL.warm } }; rows(x, y, m.art, m.map ?? ITEMS.old.map ?? {}) },
  bench(_env, sh) {
    const y = 50 + sh, w = this.wood
    R(87, y, 30, 1, w[1]); R(87, y + 1, 30, 1, w[0]); R(89, y + 2, 2, 2 - sh, w[3]); R(113, y + 2, 2, 2 - sh, w[3])
    /* a map on the table, a route across it */
    R(89, y, 26, 1, '#e9dfc4'); R(89, y, 2, 1, '#b9ad8c'); for (let x = 101; x < 113; x += 3) P(x, y, '#3f66a8'); R(105, y - 1, 2, 1, '#9cc3f3')
    R(92, 25, 20, 13, w[0]); R(93, 26, 18, 11, '#2c4a7c'); for (let i = 0; i < 4; i++) R(93, 28 + i * 3, 18, 1, '#3a5c94'); for (let i = 0; i < 5; i++) R(96 + i * 4, 26, 1, 11, '#3a5c94'); line(95, 34, 100, 30, '#e9dfc4'); line(100, 30, 107, 33, '#e9dfc4'); P(107, 33, PAL.red)
  },
  /* a chart on the wall: a token runs the route */
  machine(env, sx, fly, run) {
    const w = this.wood
    R(162 + sx, 49, 27, 5, w[0]); R(162 + sx, 49, 27, 1, w[1]); R(163, 30, 25, 18, w[0]); R(164, 31, 23, 16, '#2c4a7c'); for (let i = 0; i < 5; i++) R(164, 33 + i * 3, 23, 1, '#3a5c94'); for (let i = 0; i < 5; i++) R(167 + i * 4, 31, 1, 16, '#3a5c94')
    const pts = [[166, 44], [170, 39], [175, 41], [180, 35], [185, 37]]
    for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) { const k = j / 4; if (j % 2 === 0) P(Math.round(pts[i][0] + (pts[i + 1][0] - pts[i][0]) * k), Math.round(pts[i][1] + (pts[i + 1][1] - pts[i][1]) * k), '#9cc3f3') }
    for (const [x, y] of pts) P(x, y, '#e9dfc4')
    const u = Math.max(0, Math.min(3.999, env.n('prog') * 0.8)), i = Math.floor(u), k = u - i, tx = Math.round(pts[i][0] + (pts[i + 1][0] - pts[i][0]) * k) + sx, ty = Math.round(pts[i][1] + (pts[i + 1][1] - pts[i][1]) * k)
    R(tx - 1, ty - 2, 3, 3, run === 2 ? PAL.red : PAL.warm); P(tx, ty - 1, PAL.cream)
    const an = fly * Math.PI * 2; disc(170 + sx, 51, 2, PAL.metal3); P(170 + sx + Math.round(Math.cos(an) * 2), 51 + Math.round(Math.sin(an) * 2), PAL.cream); P(187 + sx, 51, run === 2 ? PAL.red : run ? PAL.amber : PAL.green)
  },
  board() { const w = this.wood; R(201, 49, 1, 5, w[3]); R(216, 49, 1, 5, w[3]); R(199, 35, 20, 15, w[1]); R(200, 36, 18, 13, '#22304c') },
  noteCol: (i) => ['#cfe0f3', PAL.warm, '#cfe0f3', '#cfe0f3', PAL.warm, '#cfe0f3'][i], string: '#9cc3f3',
}

/* ---------- the person's own place ----------
   Not a room of the ship. A real session happens out in the real world: a
   room in daylight (or by lamplight, late), with a window, a bookcase, a low
   table, their computer on its desk, and the person themselves, drawn solid
   as the people outside are and twice the character's height. The stations
   are where they always are, so every verb plays here unchanged, on real
   things: a file off the bottom shelf, a page on the table and a pencil, the
   mouse hanging off the desk by its lead, sticky notes on a board, a flap in
   the door. */
const D = {
  wall: '#b7c9b3', wall2: '#a9bca6', rail: '#98ad96', white: '#fbf6e9', white2: '#d9cfb8', oak: '#b98a5e', oak2: '#8f6447', oak3: '#6f4c36', oakL: '#cfa276',
  floor: '#c79d70', floor2: '#b28859', sky: '#bfe3ff', sky2: '#dff1ff', dusk: '#27304d', dusk2: '#33406a', leaf: '#58a36c', leaf2: '#3d8454', roof: '#c8785a', roof2: '#a85f45',
  grey: '#55514b', grey2: '#3a3733', case: '#dcd6c9', case2: '#b3ad9f', screen: '#1d2233', rug: '#c8785a', rug2: '#e0b24a',
  hair: '#4a3327', skin: '#e3ad86', top: '#4d7ea8', top2: '#3f6a90', legs: '#3d4257', lamp: '#ffd98f',
}
const flatGlow = (cx: number, cy: number, r: number, col: string) => { for (let i = r; i > 0; i -= 3) disc(cx, cy, i, col) }
const desk: Skin = {
  name: 'their own place', real: true, dim: 0.42, back: D.white, knob: D.oakL,
  wall: [D.wall, D.wall2, D.white, D.white2],
  page: D.white, page2: D.white2, cover: '#e3c27a', inkd: PAL.ink, faint: '#e4dcc8',
  wood: [D.oak2, D.oakL, '#4a3528', D.oak],
  items: {
    file: { map: { '#': '#e3c27a', c: D.white } },
    piece: { art: ['nnn', 'ngn', 'nnn', 'ngn'], ax: 1, ay: 3, map: { n: D.white, g: PAL.green2 } },
    old: { frames: [{ art: ['nnn', 'nrn', 'nnn', 'nrn'], ax: 1, ay: 3 }, { art: ['nnnn', 'nrnr', 'nnnn'], ax: 1, ay: 2 }], map: { n: D.white2, r: PAL.red } },
    /* a pencil */
    tool: { frames: [{ art: ['.p.', '.y.', '.y.', '.k.'], ax: 1, ay: 3 }, { art: ['....', 'kyyp', '....'], ax: 0, ay: 1 }, { art: ['.k.', '.y.', '.y.', '.p.'], ax: 1, ay: 0 }], map: { y: '#e0b24a', k: PAL.ink, p: '#e8a0a0' } },
    note: { map: { n: '#f5d76a', k: '#c9a227' } },
    torch: { map: { '#': D.grey, w: D.white } },
    /* what kelve sends is the same slip, with a shadow under it so it shows on a light wall */
    slip: { frames: [{ art: ['ppppp', 'pkkkp', 'ppppp', 'pprpp', 'sssss'], ax: 0, ay: 3 }, { art: ['.ppp.', 'ppkpp', '.prp.', '.sss.'], ax: 0, ay: 2 }], map: { p: '#fffdf6', k: D.white2, r: PAL.kelve, s: 'rgba(60,50,40,0.3)' } },
    slipo: { art: ['ppppppp', 'pkkkkkp', 'ppppppp', 'pkkkppp', 'ppprppp', 'sssssss'], ax: 0, ay: 4, map: { p: '#fffdf6', k: PAL.ink, r: PAL.kelve, s: 'rgba(60,50,40,0.3)' } },
  },
  shell(env, a, w) {
    const late = env.late
    R(a, 0, w, FLOOR, D.wall); R(a, 0, w, 6, D.wall2); R(a, 6, w, 1, D.rail)
    R(a, FLOOR - 3, w, 3, D.white); R(a, FLOOR - 3, w, 1, D.white2)
    R(a, FLOOR, w, 1, D.oak2); R(a, FLOOR + 1, w, H - FLOOR - 1, D.floor)
    for (let y = FLOOR + 6; y < H; y += 6) R(a, y, w, 1, D.floor2)
    for (let x = -30; x < RW + 60; x += 26) { R(x, FLOOR + 1, 1, 5, D.floor2); R(x + 13, FLOOR + 7, 1, 5, D.floor2); R(x + 5, FLOOR + 13, 1, 5, D.floor2) }
    /* a picture, by the door */
    R(26, 20, 9, 10, D.oak2); R(27, 21, 7, 8, D.sky2); R(27, 26, 7, 3, D.leaf); P(32, 23, '#f3c56b'); P(29, 25, D.leaf2); P(30, 24, D.leaf2); P(30, 25, D.leaf2)
    /* the window: the day outside, a tree, a roof across the way */
    R(84, 13, 38, 30, D.white); R(84, 13, 38, 1, '#ffffff'); R(121, 13, 1, 30, D.white2)
    R(86, 15, 34, 26, late ? D.dusk : D.sky); R(86, 30, 34, 11, late ? D.dusk2 : D.sky2)
    if (late) { disc(112, 21, 2, '#f1e6ca'); P(113, 20, D.dusk); P(92, 18, D.white); P(99, 24, '#8a84b4'); P(106, 17, '#8a84b4') }
    else { R(107, 19, 8, 2, '#ffffff'); R(109, 18, 4, 1, '#ffffff'); R(90, 23, 6, 1, '#ffffff'); R(91, 22, 3, 1, '#ffffff') }
    R(104, 35, 16, 6, late ? '#4a3a44' : D.roof); R(106, 33, 14, 2, late ? '#3d3040' : D.roof2); R(108, 31, 12, 2, late ? '#3d3040' : D.roof2); R(113, 28, 3, 3, late ? '#4a3a44' : '#d9c7a6'); if (late) P(109, 37, D.lamp)
    disc(93, 35, 5, late ? '#27402f' : D.leaf); disc(96, 32, 3, late ? '#27402f' : D.leaf); disc(90, 33, 2, late ? '#1f3326' : D.leaf2); P(94, 36, late ? '#1f3326' : D.leaf2); P(97, 34, late ? '#1f3326' : D.leaf2); R(93, 39, 2, 2, late ? '#3a2a22' : D.oak3)
    R(102, 15, 2, 26, D.white); R(86, 27, 34, 1, D.white)
    R(82, 43, 42, 1, '#ffffff'); R(83, 44, 40, 1, D.white2)
    /* a standing lamp, lit when it is late */
    R(194, 27, 1, 26, D.grey); R(192, 53, 5, 1, D.grey); R(192, 22, 5, 5, late ? D.lamp : D.white); R(193, 21, 3, 1, late ? D.lamp : D.white); R(192, 26, 5, 1, late ? '#e9b44c' : D.white2)
  },
  /* a door, with a flap in it at the foot */
  hatch(env) {
    const { F } = env
    R(4, 20, 20, 34, D.white2); R(5, 21, 18, 33, D.white); R(22, 21, 1, 33, D.white2)
    R(7, 24, 14, 13, '#f2ebd9'); R(7, 24, 14, 1, D.white2); R(7, 24, 1, 13, D.white2)
    P(20, 39, '#d9a441'); P(20, 40, '#a87a2a')
    R(7, 42, 13, 12, D.white2); R(8, 43, 11, 11, '#2b2824'); R(8, 51, 11, 3, '#3d3832')
    R(11, 38, 5, 3, '#a87a2a'); R(12, 39, 3, 1, env.n('busy') ? (F % 16 < 10 ? PAL.amber : PAL.warm3) : '#e9b44c')
  },
  door(_env, hh) { R(8, 43, 11, hh, '#ede5d0'); R(8, 43, 11, 1, '#ffffff'); if (hh > 3) R(12, 43 + hh - 3, 3, 1, D.white2); R(8, 43 + hh - 1, 11, 1, '#c4b89c') },
  /* books above; on the bottom shelf, the files */
  spine(x, y, s, r) {
    if (r === 2) { R(x, y - 6, 3, 7, '#e3c27a'); R(x, y - 6, 1, 7, '#f0d79c'); P(x + 1, y - 4, D.white); P(x + 1, y - 2, [PAL.red, '#4d7ea8', D.leaf, '#8d6bb0', '#d98a4a'][s % 5]); P(x + 2, y - 7, '#e3c27a'); return }
    const cols = ['#c8564b', '#4d7ea8', '#e0b24a', '#5a8f6a', '#efe6d2', '#8d6bb0', '#d98a4a', '#3f7a7a'], h = 5 + Math.floor(hash(s * 3 + 1) * 4), col = cols[Math.floor(hash(s * 7) * cols.length)]
    R(x, y - h + 1, 3, h, col); R(x, y - h + 1, 1, h, 'rgba(255,255,255,0.25)'); R(x, y - h + 3, 3, 1, 'rgba(255,250,240,0.6)')
  },
  pieces(_env, x, y, _i, state) { const m = state === 'new' ? frame0('piece') : state === 'old' ? frame0('old') : { art: ['nnn', 'nkn', 'nnn', 'nkn'], map: { n: D.white, k: '#b9ad8c' } }; rows(x, y, m.art, m.map ?? ITEMS.old.map ?? {}) },
  /* a low table on a rug, in front of the window: pages in a rack, a mug, a plant */
  bench(env, sh) {
    const y = 50 + sh, F = env.F
    R(83, FLOOR, 44, 1, D.rug); for (let x = 85; x < 126; x += 4) P(x, FLOOR, D.rug2)
    R(87, y, 30, 1, D.oakL); R(87, y + 1, 30, 1, D.oak2); R(89, y + 2, 1, 2 - sh, D.oak3); R(114, y + 2, 1, 2 - sh, D.oak3)
    R(90, y - 5, 11, 5, D.oak2); R(90, y - 5, 11, 1, D.oak)
    R(104, y - 3, 3, 3, D.white); P(107, y - 2, D.white); R(104, y - 3, 3, 1, '#7a553c'); P(105 + (Math.floor(F / 20) % 2), y - 5 - (Math.floor(F / 20) % 2), 'rgba(255,255,255,0.75)')
    R(110, y - 2, 4, 2, D.roof); R(110, y - 2, 4, 1, '#d98a6a'); P(111, y - 3, D.leaf); P(112, y - 4, D.leaf); P(110, y - 4, D.leaf2); P(113, y - 3, D.leaf2); P(112, y - 6, D.leaf); P(111, y - 5, D.leaf2)
  },
  bin(env) { R(117, 49, 6, 5, '#c9bfa6'); R(117, 49, 6, 1, D.white); for (let x = 118; x < 123; x += 2) R(x, 50, 1, 4, '#a39a82'); if (env.n('bin') > 0.5) { P(119, 48, D.white); P(120, 48, PAL.red); P(121, 48, D.white2) } },
  /* the person. They are looking out of the window with a mug until they are spoken to, or speak. */
  person(env, h) {
    const { F } = env, x = 128, y = FLOOR - 22, br = Math.floor((F + 11) / 41) % 2, nod = env.n('nod') > 0.5 ? 1 : 0, hy = y - br + nod
    const g = h < 0.3 ? -1 : h > 0.7 ? 1 : 0, shut = (F + 31) % 94 < 3, talk = env.n('talk') > 0.5, sip = h < 0.05 && F % 230 < 30, ink = PAL.ink
    /* a shadow on the floor, which a hologram would not have */
    R(x - 1, FLOOR, 10, 1, 'rgba(60,40,20,0.22)')
    R(x + 1, y + 15, 2, 6, D.legs); R(x + 5, y + 15, 2, 6, D.legs); R(x + 1, y + 21, 2, 1, ink); R(x + 5, y + 21, 2, 1, ink)
    R(x + 1, y + 7, 6, 7, D.top); R(x + 1, y + 13, 6, 1, D.top2); R(x + 1, y + 14, 6, 1, D.legs)
    R(x + 3, hy + 6, 2, 1 + br - nod + 1, D.skin)
    R(x + 2, hy, 4, 1, D.hair); R(x + 1, hy + 1, 6, 1, D.hair); R(x + 1, hy + 2, 6, 4, D.skin); P(x + 1, hy + 2, D.hair); P(x + 6, hy + 2, D.hair)
    if (g < 0) R(x + 6, hy + 3, 1, 2, D.hair)
    if (g > 0) R(x + 1, hy + 3, 1, 2, D.hair)
    R(x + 2, hy + 5, 4, 1, D.skin); P(x + 1, hy + 5, D.wall); P(x + 6, hy + 5, D.wall)
    if (!shut) { P(x + 2 + g, hy + 3, ink); P(x + 5 + g, hy + 3, ink) }
    if (talk && F % 6 < 3) P(x + 3 + (g > 0 ? 1 : 0), hy + 5, '#8a4a3a')
    /* the arm away from the window; it comes up when they talk */
    if (talk && F % 26 < 14) { R(x + 7, y + 8, 2, 1, D.top); P(x + 9, y + 7, D.skin) } else { R(x + 7, y + 8, 1, 4, D.top); P(x + 7, y + 12, D.skin) }
    /* and the one with the mug */
    if (sip) { P(x, y + 8, D.top); P(x - 1, y + 7, D.top); P(x - 1, y + 6, D.skin); R(x - 1, hy + 4, 2, 2, D.white); P(x - 2, hy + 4, D.white) }
    else { R(x, y + 8, 1, 2, D.top); P(x - 1, y + 10, D.top); P(x - 2, y + 10, D.skin); R(x - 4, y + 8, 2, 3, D.white); P(x - 5, y + 9, D.white); R(x - 4, y + 8, 2, 1, '#7a553c') }
    if (talk) { const ph = Math.floor(F / 3) % 4, c = '#6f7f6c'; if (ph > 0) P(138, 37, c); if (ph > 1) { P(140, 36, c); P(140, 38, c) } if (ph > 2) { P(142, 35, c); P(142, 37, c); P(142, 39, c) } }
  },
  rail() {},
  /* their computer: a desk, the box under it with its fan, a wide screen over it. What a run finds shows on the screen. */
  machine(env, sx, fly, run) {
    const F = env.F
    R(161, 12, 29, 22, D.grey2); R(162, 13, 27, 20, D.screen); R(174, 34, 3, 5, D.grey); R(171, 39, 9, 1, D.grey)
    for (let j = 0; j < 4; j++) { const n = run ? hash(Math.floor(F / 3) * 5 + j * 7) : hash(j * 5 + 2); R(164, 23 + j * 2, 4 + Math.floor(n * 17), 1, run === 2 && j === 3 ? PAL.red : j % 2 ? '#56608f' : '#7c86b8') }
    if (!run && F % 24 < 12) R(164, 31, 2, 1, D.white)
    R(159, 40, 32, 1, D.oakL); R(159, 41, 32, 1, D.oak2); R(160, 42, 1, 12, D.oak3); R(189, 42, 1, 12, D.oak3)
    R(163, 39, 7, 1, D.grey2); R(183, 37, 3, 3, D.white); R(183, 37, 3, 1, D.roof)
    R(164 + sx, 43, 13, 11, D.case); R(164 + sx, 43, 13, 1, '#f1ece0'); R(176 + sx, 43, 1, 11, D.case2); R(164 + sx, 53, 13, 1, D.case2)
    const cx = 170 + sx, cy = 48, an = fly * Math.PI * 2, ph = Math.floor(fly * 8) % 2
    disc(cx, cy, 3, D.grey2); if (ph) { line(cx - 2, cy - 2, cx + 2, cy + 2, D.grey); line(cx - 2, cy + 2, cx + 2, cy - 2, D.grey) } else { R(cx - 3, cy, 7, 1, D.grey); R(cx, cy - 3, 1, 7, D.grey) }
    P(cx, cy, D.case); P(cx + Math.round(Math.cos(an) * 2), cy + Math.round(Math.sin(an) * 2), D.white)
    P(175 + sx, 45, run === 2 ? PAL.red : run ? PAL.amber : PAL.green)
    R(180, 43, 8, 11, D.oak); R(180, 43, 8, 1, D.oakL); R(180, 48, 8, 1, D.oak2); P(184, 45, D.white); P(184, 50, D.white)
  },
  lamp(env, _i, x, s, fl) {
    const F = env.F, col = s === 'g' || (s === 'f' && fl) ? PAL.green : s === 'r' ? (F % 18 < 12 ? PAL.red : PAL.red2) : s === 'F' && fl ? PAL.red : s === 'f' || s === 'F' ? '#7c86b8' : '#333a5c'
    R(x, 16, 3, 3, col); if (s === 'g') P(x, 16, '#b9f0cf'); if (s === 'r') P(x, 16, '#ffb3a8')
  },
  /* the mouse, hanging off the desk by its lead: it is hauled on, and springs back */
  lever(_env, kx, ky) { line(161, 41, kx, ky - 1, D.grey2); R(kx - 1, ky, 2, 2, D.white); P(kx - 1, ky, '#ffffff'); P(kx, ky + 1, D.white2) },
  /* a whiteboard on an easel */
  board() { R(201, 49, 1, 5, D.oak2); R(216, 49, 1, 5, D.oak2); R(199, 35, 20, 15, D.oak); R(200, 36, 18, 13, D.white); R(200, 48, 18, 1, D.white2) },
  noteCol: (i) => ['#f5d76a', '#f3aac6', '#f5d76a', '#9cc3f3', '#bfe6a8', '#f5d76a'][i],
  /* late: the room by lamplight */
  front(env, a, w) { if (!env.late) return; wash(a, 0, w, H, 'rgba(38,24,58,0.34)'); flatGlow(194, 30, 26, 'rgba(255,217,143,0.05)') },
}

/** The skins: the sandbox's three areas, and the person's own place. */
export const SKINS = { workshop, research, planning, desk }
export type SkinId = keyof typeof SKINS

/* the person, as a hologram: 11 by 14, drawn in lines of light */
const PERSON = ['...hhhhh...', '..hhhhhhh..', '..hfffffh..', '..hfffffh..', '..hfffffh..', '...fffff...', '....fff....', '..sssssss..', '.sssssssss.', 'sssssssssss', 'sssssssssss', 'sssssssssss', '.sssssssss.', '..s.s.s.s..']

const frame0 = (id: string): { art: readonly string[]; map?: Record<string, string> } => {
  const it = ITEMS[id]
  return it.frames ? { art: it.frames[0].art, map: it.frames[0].map } : { art: it.art ?? [], map: it.map }
}

/* ---------- the parts of the room a skin may redraw. These are the ship's. ---------- */
type DefParts = Required<Pick<Skin, 'shell' | 'hatch' | 'door' | 'bin' | 'person' | 'rail' | 'lamp' | 'lever'>>
const DEF: DefParts = {
  shell(env, a, w) {
    const wl = env.skin.wall
    R(a, 0, w, FLOOR, wl[0]); R(a, 0, w, 5, wl[1])
    for (let x = -28; x < RW + 56; x += 28) R(x + 21, 5, 1, FLOOR - 5, wl[1])
    R(a, FLOOR - 3, w, 3, wl[2]); R(a, FLOOR - 3, w, 1, wl[3])
    R(a, FLOOR, w, 1, PAL.k5); R(a, FLOOR + 1, w, H - FLOOR - 1, PAL.f2)
    /* the floor of a simulation keeps a grid of light */
    for (let x = -25; x < RW + 40; x += 14) { R(x, FLOOR + 5, 7, 1, PAL.teal3); R(x + 7, FLOOR + 11, 7, 1, PAL.teal3) }
    /* a run of pipe under the ceiling, and where it drops to the machine; an emitter at each bracket */
    R(a, 8, w, 1, wl[2]); R(a, 9, w, 1, wl[1]); for (let x = -18; x < RW + 40; x += 36) { R(x, 7, 2, 3, wl[3]); P(x, 10, env.F % 96 < 90 ? PAL.teal2 : PAL.teal) }
  },
  /* the hatch: dark inside, a lamp over it that is lit while the helper is away */
  hatch(env) { const { F } = env; R(7, 42, 13, 12, PAL.k4); R(8, 43, 11, 11, PAL.k0); R(8, 51, 11, 3, '#2a2233'); R(11, 38, 5, 3, PAL.k4); R(12, 39, 3, 1, env.n('busy') ? (F % 16 < 10 ? PAL.amber : PAL.warm3) : PAL.k1) },
  door(_env, hh) { R(8, 43, 11, hh, PAL.k3); R(8, 43, 11, 1, PAL.k4); for (let y = 45; y < 43 + hh - 2; y += 2) R(10, y, 7, 1, PAL.k2); if (hh > 3) R(12, 43 + hh - 3, 3, 1, PAL.metal3); R(8, 43 + hh - 1, 11, 1, PAL.k1) },
  bin(env) { const wd = env.skin.wood; R(117, 50, 6, 4, wd[3]); R(117, 49, 6, 1, wd[0]); if (env.n('bin') > 0.5) { P(119, 48, PAL.metal3); P(120, 48, PAL.red2) } },
  /* the plate, and the person standing in its light */
  person(env, h) {
    const { F } = env
    R(125, 52, 15, 2, PAL.metal3); R(126, 51, 13, 1, PAL.metal2); [127, 132, 137].forEach((x, i) => P(x, 52, h > 0.1 ? (i === 1 ? PAL.cream : PAL.teal) : PAL.teal3))
    if (h <= 0.02) return
    const nr = Math.round(PERSON.length * Math.min(1, h)), nod = env.n('nod') > 0.5 ? 1 : 0, talk = env.n('talk') > 0.5, top = 31
    for (let y = 47; y < 51; y++) for (let x = 128 + (51 - y); x < 137 - (51 - y) + 1; x++) if ((x + y + (F >> 1)) % 3 === 0) P(x, y, PAL.teal3)
    for (let j = PERSON.length - nr; j < PERSON.length; j++) {
      const row = PERSON[j], head = j < 7, y = top + j + (head ? nod : 0), glitch = h < 0.98 ? (hash(F * 31 + j) < 0.3 ? 1 : 0) : hash(F * 17 + j * 5) < 0.012 ? 1 : 0
      for (let i = 0; i < 11; i++) { const ch = row[i]; if (ch === '.') continue; P(127 + i + glitch, y, ch === 'h' ? PAL.teal2 : (y + (F >> 2)) % 2 ? PAL.teal : '#4fbfb0') }
    }
    if (nr > 10) { P(132, top + 3 + nod, PAL.k0); P(135, top + 3 + nod, PAL.k0); if (talk && F % 6 < 3) R(133, top + 5 + nod, 2, 1, PAL.k0) }
    if (talk) { const ph = Math.floor(F / 3) % 4; if (ph > 0) P(139, 35, PAL.teal); if (ph > 1) { P(141, 34, PAL.teal); P(141, 36, PAL.teal) } if (ph > 2) { P(143, 33, PAL.teal2); P(143, 35, PAL.teal2); P(143, 37, PAL.teal2) } }
  },
  rail(env) { R(162, 15, 27, 1, PAL.k4); R(188, 16, 1, env.skin === planning ? 14 : 25, env.skin.wall[2]) },
  lamp(env, _i, x, s, fl) {
    const F = env.F, col = s === 'g' || (s === 'f' && fl) ? PAL.green : s === 'r' ? (F % 18 < 12 ? PAL.red : PAL.red2) : s === 'F' && fl ? PAL.red : s === 'f' || s === 'F' ? PAL.k5 : PAL.k1
    R(x, 16, 3, 1, PAL.metal3); R(x, 17, 3, 3, col); if (s !== '-' && s !== 'x') P(x, 17, s === 'g' ? '#b9f0cf' : s === 'r' ? '#ffb3a8' : PAL.k5)
    if (s === 'g' || (s === 'r' && F % 18 < 12)) { const g = s === 'g' ? PAL.green2 : PAL.red2; P(x - 1, 18, g); P(x + 3, 18, g); P(x + 1, 20, g) }
    if (s === 'x') { R(x - 1, 17, 5, 2, PAL.tape); P(x, 18, PAL.tape2); P(x + 2, 18, PAL.tape2); P(x + 3, 19, PAL.tape) }
  },
  /* the lever stands in front of whoever pulls it */
  lever(_env, kx, ky) { R(158, 52, 5, 2, PAL.metal3); R(159, 51, 3, 1, PAL.metal2); line(GEO.lever[0], GEO.lever[1], kx, ky, PAL.metal2); R(kx - 1, ky - 1, 2, 2, PAL.red); P(kx - 1, ky - 1, '#ffb3a8') },
}

/* ---------- a simulation puts itself together ----------
   `env.build` goes from 0 to 1. The walls come first, out of a bare grid;
   then each station is made from the floor up, one after the next, with a
   line of light along the edge where it is being made. */
const BOX = [[6, 37, 15, 17], [36, 10, 41, 44], [86, 25, 38, 29], [124, 30, 21, 24], [157, 13, 33, 41], [198, 34, 22, 20]]
const made = (env: Env, i: number) => (env.build >= 1 ? 1 : Math.max(0, Math.min(1, (env.build - 0.2 - i * 0.11) / 0.25)))
const part = (env: Env, i: number, fn: () => void) => {
  const p = made(env, i), [x, y, w, h] = BOX[i]
  if (p >= 1) return fn()
  /* where it will stand, marked on the floor */
  for (let xx = x; xx < x + w; xx += 2) P(xx, FLOOR - 1, PAL.teal2)
  if (p <= 0) return
  const c = ctx(), top = Math.round(y + h * (1 - p))
  c.save(); c.beginPath(); c.rect(x - 2, top, w + 4, y + h - top); c.clip(); fn(); c.restore()
  for (let xx = x; xx < x + w; xx++) {
    if (hash(xx * 7 + env.F * 3 + i) < 0.75) P(xx, top, PAL.teal)
    if (hash(xx * 13 + env.F * 5 + i) < 0.12) P(xx, top - 1 - Math.floor(hash(xx + env.F) * 3), PAL.teal2)
  }
}

/** The room, a layer at a time: what is behind everyone, the hatch's door, what is in front, and what is over it all. */
export function drawRoom(env: Env, layer: 'back' | 'items' | 'mid' | 'front' | 'over'): void {
  const { F } = env, k = env.skin, a = env.left - 2, w = env.vw + 4
  const dress = <N extends keyof DefParts>(n: N): DefParts[N] => (k[n] as DefParts[N] | undefined) ?? DEF[n]
  if (layer === 'back' || layer === 'items') {
    for (const id in BASE) ITEMS[id] = { ...BASE[id], ...(k.items[id] as Item | undefined) }
    const rp = env.n('rp')
    ITEMS.open = { draw: (x, y, act, flip) => drawOpen(x, y, act, flip, k, rp) }
  }
  if (layer === 'back') {
    dress('shell')(env, a, w)
    if (env.build < 0.42) {
      /* not made yet: a bare room, ruled in light */
      const c = ctx(), al = 1 - env.build / 0.42
      c.globalAlpha = al; R(a, 0, w, FLOOR, '#0d1622'); R(a, FLOOR + 1, w, H - FLOOR - 1, '#0b121c')
      c.globalAlpha = al * 0.8; for (let x = -24; x < RW + 40; x += 8) R(x, 0, 1, FLOOR, PAL.teal3); for (let y = 6; y < FLOOR; y += 8) R(a, y, w, 1, PAL.teal3); R(a, FLOOR, w, 1, PAL.teal2)
      c.globalAlpha = 1
    }

    part(env, 0, () => dress('hatch')(env))

    /* the shelves: three rows over a cupboard */
    const wd = k.wood
    part(env, 1, () => {
      R(38, 12, 37, 34, wd[2]); R(37, 11, 39, 1, wd[1]); R(37, 12, 1, 42, wd[0]); R(75, 12, 1, 42, wd[0])
      for (let r = 0; r < 3; r++) {
        const by = GEO.rowY[r]
        R(38, by + 1, 37, 1, wd[0])
        for (let i = 0; i < 9; i++) {
          /* a task says which places on the lowest shelf hold a file (`shelf`, a mask); the rest stand empty */
          const mask = env.v('shelf'), named = r === 2 && typeof mask === 'number'
          if (named && !((mask >> i) & 1)) continue
          const s = r * 9 + i
          if (i === 8 && !named) { if (hash(s) > 0.4) continue }
          let y = by
          if (r === 2 && i === Math.round(env.n('fi'))) { const f = env.n('file'); if (f >= 0.99) continue; y += Math.round(f * 2) + (env.n('skew') ? 1 : 0) }
          k.spine(GEO.spine(i), y, s, r)
          /* one that has been read keeps a pale edge along its top */
          if (named && (env.n('seen') >> i) & 1 && y === by) R(GEO.spine(i), y - 6, 3, 1, PAL.cream)
        }
      }
      R(38, 46, 37, 8, wd[3]); R(38, 46, 37, 1, wd[0]); R(56, 47, 1, 7, wd[2]); P(54, 50, k.knob ?? PAL.metal2); P(58, 50, k.knob ?? PAL.metal2)
    })

    /* the bench, its three pieces, a tool lying on it, and a bin for what comes out */
    part(env, 2, () => {
      const sh = Math.round(env.n('bsh'))
      k.bench(env, sh)
      const pj = Math.round(env.n('pj'))
      GEO.piece.forEach((x, i) => { const state = String(env.v('p' + i)); if (state === 'gone') return; k.pieces(env, x, GEO.pieceY + sh - (i === pj ? Math.round(env.n('py')) : 0), i, state) })
      dress('bin')(env)
    })

    /* the person: on the plate, in the ship; themselves, out of it */
    part(env, 3, () => dress('person')(env, env.n('holo')))

    /* the machine, and its five lamps on a rail */
    part(env, 4, () => {
      const shk = env.n('shake'), sx = shk > 0.2 ? (F % 2 ? Math.round(shk) : 0) : 0, run = Math.round(env.n('run'))
      dress('rail')(env)
      k.machine(env, sx, env.n('fly'), run)
      for (let i = 0; i < 5; i++) dress('lamp')(env, i, GEO.lamp(i), String(env.v('lamp' + i)), hash(F * 13 + i * 7) < 0.5)
    })

    /* the board, and what has been pinned to it */
    part(env, 5, () => {
      k.board(env)
      const nn = Math.round(env.n('notes')), sk = Math.round(env.n('nskew')), fl = env.n('flut'), bk = k.back ?? PAL.k1
      if (k.string) for (let i = 1; i < nn; i++) { const p = GEO.slot(i - 1), q = GEO.slot(i); line(p[0] + 1, p[1], q[0] + 1, q[1], k.string) }
      for (let i = 0; i < nn; i++) {
        const [x, y] = GEO.slot(i), col = k.noteCol(i), crook = (sk >> i) & 1, lift = fl > 0.5 && (i === nn - 1 || (F + i * 5) % 4 < 2)
        R(x, y, 4, 4, col)
        if (crook) { P(x, y + 3, bk); P(x + 4, y + 3, col); P(x + 4, y + 2, col); P(x, y, bk) }
        R(x + 1, y + 2, 2, 1, 'rgba(34,31,28,0.35)'); P(x + 1, y, PAL.red)
        if (lift) { P(x + 3, y + 3, bk); P(x + 3, y + 2, PAL.cream2) }
      }
    })
  }
  if (layer === 'mid') {
    /* the hatch's door, in front of whoever is inside */
    const hh = Math.round(11 * (1 - env.n('hatch')))
    if (hh > 0 && made(env, 0) >= 1) dress('door')(env, hh)
  }
  if (layer === 'front') {
    const [kx, ky] = knob(env.n('lever'))
    if (made(env, 4) >= 1) dress('lever')(env, kx, ky)
    const gl = Math.round(env.n('glint'))
    if (gl >= 0) {
      const x = GEO.spine(gl % 9), y = GEO.rowY[Math.floor(gl / 9)], t = F % 12
      R(x - 1, y - 8, 5, 1, PAL.warm); R(x - 1, y + 1, 5, 1, PAL.warm); R(x - 1, y - 8, 1, 10, PAL.warm); R(x + 3, y - 8, 1, 10, PAL.warm)
      if (t < 6) { P(x + 4, y - 9, PAL.cream); P(x + 5, y - 9, PAL.warm); P(x + 4, y - 10, PAL.warm) }
    }
    if (k.front) k.front(env, a, w)
  }
  if (layer === 'over') {
    const c = ctx(), d = env.n('dark')
    if (d > 0.01) {
      const bx = Math.round(env.n('bx')), by = Math.round(env.n('by')), br = env.n('br')
      c.fillStyle = `rgba(8,8,22,${(d * (k.dim ?? 0.6)).toFixed(3)})`
      for (let y = 0; y < H; y++) {
        const dy = y - by, hw = br > 0.5 && Math.abs(dy) <= br ? Math.round(Math.sqrt(br * br - dy * dy + br * 0.8)) : -1
        if (hw < 0) c.fillRect(a, y, w, 1)
        else { c.fillRect(a, y, bx - hw - a, 1); c.fillRect(bx + hw + 1, y, a + w - bx - hw - 1, 1) }
      }
    }
    const s = env.n('sim')
    if (s > 0.01) {
      c.fillStyle = `rgba(102,214,196,${(s * 0.55).toFixed(3)})`
      for (let y = F % 2; y < H; y += 2) c.fillRect(a, y, w, 1)
      if (s > 0.7) { c.fillStyle = `rgba(23,64,76,${((s - 0.7) * 3).toFixed(3)})`; c.fillRect(a, 0, w, H) }
    }
    /* a simulation, quietly: every seven seconds or so, a line of it shimmers */
    if (!k.real && env.build >= 1 && F % 172 < 3) { c.fillStyle = 'rgba(102,214,196,0.13)'; c.fillRect(a, 4 + Math.floor(hash(Math.floor(F / 172)) * (FLOOR - 6)), w, 2 - (F % 172 === 2 ? 1 : 0)) }
  }
}
