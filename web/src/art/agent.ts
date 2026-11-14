// Dot and the standard agents, and the people out in the real world: how a
// look is drawn, and how each of them moves.
//
// Motion is the point of this file. Yours is alive: it breathes, blinks,
// shifts its weight, and everything it does has a wind-up, the action and a
// settle (it crouches before it walks, leans into it, and rocks to a stop;
// an arm goes up by way of two frames and reaches a pixel too far before it
// holds). The standard ones have none of that: two frames, no easing, all
// of them on one clock, exactly in step. That difference is how you can
// tell which one is yours before you see its colour.
//
// The prototype's chars.js, typed: every pose and expression it has.

import { COLOURS, GREY, PAL, type Colours } from './palette'
import { P, R, rows } from './pixels'

/** Every room is 72 rows tall with its floor on row 54, so a pixel is one size in every room. */
export const H = 72
export const FLOOR = 54

/** A look: an 11 by 11 grid (# body, d dark, l light), three colours and where its eyes sit. */
export interface Look {
  rows: readonly string[]
  ey: number
  ex: readonly [number, number]
  col: Colours
  /** How its eyes are drawn: 0 tall, 1 low, 2 wide. */
  eyes: number
  left: number
  right: number
  bottom: number
  top: number
}

/** What a look is chosen by: its shape, its colour and its eyes. */
export interface LookKey {
  s: number
  c: number
  e: number
}

/** A grid and where its eyes sit: the shape a person's agent hands back when it is asked to draw one. */
export interface Shape {
  r: readonly string[]
  ey: number
  ex?: readonly [number, number]
}

/* The first eight grids are p3-character's; then a crab, a frog and a rabbit. */
export const SHAPES: readonly Shape[] = [
  { r: ['...........', '...#####...', '..#l#####..', '.#l#######.', '.#########.', '.#########.', '.#########.', '.#########.', '..ddddddd..', '..dd...dd..', '...........'], ey: 4 },
  { r: ['...#####...', '..#l#####..', '.#l#######.', '.#########.', '.#########.', '.#########.', '.#########.', '.#########.', '.#########.', '.dd.ddd.dd.', '.d...d...d.'], ey: 4 },
  { r: ['.#.......#.', '.##.....##.', '.#########.', '.#l#######.', '.#########.', '.#########.', '.#########.', '.#########.', '..ddddddd..', '..dd...dd..', '...........'], ey: 4 },
  { r: ['.....#.....', '.....d.....', '.#########.', '.#l#######.', '.#########.', '.#########.', '.#########.', '.ddddddddd.', '...d...d...', '..dd...dd..', '...........'], ey: 4 },
  { r: ['...#####...', '.#########.', '###l#######', '###########', 'ddddddddddd', '..lllllll..', '..lllllll..', '..lllllll..', '..lllllll..', '..ddddddd..', '...........'], ey: 6, ex: [4, 6] },
  { r: ['..ll...ll..', '...ll.ll...', '....lll....', '..#######..', '.#l#######.', '.#########.', '.#########.', '.#########.', '..ddddddd..', '..dd...dd..', '...........'], ey: 5 },
  { r: ['.....#.....', '....###....', '...#l###...', '..#l#####..', '.#########.', '.#########.', '.#########.', '.#########.', '.#########.', '..ddddddd..', '...........'], ey: 5 },
  { r: ['.##.....##.', '.###...###.', '..#######..', '.#l#######.', '.#########.', '.#########.', '.#########.', '.#########.', '..ddddddd..', '..dd...dd..', '...........'], ey: 4 },
  { r: ['#.#.....#.#', '###.....###', '.#.......#.', '.#########.', '.#l#######.', '.#########.', '.#########.', '.#########.', '..ddddddd..', '.d.d...d.d.', '...........'], ey: 4 },
  { r: ['...........', '.l##...l##.', '.###...###.', '.#########.', '.#########.', '.#########.', '.#########.', '.#########.', '..ddddddd..', '.dd.....dd.', '...........'], ey: 2, ex: [2, 8] },
  { r: ['..#.....#..', '..#.....#..', '..#l...#l..', '..#######..', '.#l#######.', '.#########.', '.#########.', '.#########.', '..ddddddd..', '..dd...dd..', '...........'], ey: 5 },
]

/** A look from a grid, its colours and its eyes. */
export function makeLook(r: readonly string[], ey: number, ex: readonly [number, number] | undefined, col: Colours, eyes = 0): Look {
  let left = 10, right = 0, bottom = 0, top = 10
  r.forEach((row, y) =>
    [...row].forEach((ch, x) => {
      if (ch === '.') return
      bottom = Math.max(bottom, y)
      top = Math.min(top, y)
      if (y >= ey && y <= ey + 2) {
        left = Math.min(left, x)
        right = Math.max(right, x)
      }
    }),
  )
  return { rows: r, ey, ex: ex ?? [3, 7], col, eyes, left, right, bottom, top }
}

/** The look a key names. */
export function look(k: LookKey): Look {
  const sh = SHAPES[k.s % SHAPES.length]
  return makeLook(sh.r, sh.ey, sh.ex, COLOURS[k.c % COLOURS.length], k.e)
}

/** A look kelve's model drew (core's `Look`): its grid, its three colours and where its eyes sit. */
export function drawnLook(d: { rows: readonly string[]; colours: readonly string[]; eyeRow: number; eyeColumns: readonly number[] }): Look {
  return makeLook(d.rows, d.eyeRow, [d.eyeColumns[0] ?? 3, d.eyeColumns[1] ?? 7], [d.colours[0], d.colours[1], d.colours[2]], 0)
}

/** A look, from its key or as it is. */
export function lookFrom(k: LookKey | Look): Look {
  return 'rows' in k ? k : look(k)
}

/** Dot as it is when kelve first draws it. */
export const DOT: LookKey = { s: 3, c: 0, e: 0 }

/** The standard ones: one grid, one grey, for all of them. */
export const GREY_LOOK: Look = makeLook(SHAPES[0].r, 4, undefined, GREY, 1)

/** A person, out in the real world: twice the height of an agent. */
export interface Person {
  skin: string
  hair: string
  top: string
  legs: string
  /** A lanyard. */
  lan?: string
  /** Long hair. */
  long?: number
}

/** What a hand can hold, on the card and in the sets. */
export const ITEMS: Record<string, { art: readonly string[]; map: Record<string, string>; dx: number; dy: number }> = {
  wrench: { art: ['#.#', '###', '.#.', '.#.', '.#.'], map: { '#': PAL.metal }, dx: -1, dy: -5 },
  banana: { art: ['...d', '#..#', '###.'], map: { '#': '#f5d142', d: '#c9a227' }, dx: -1, dy: -3 },
  /* the menu it brings home from the café */
  menu: { art: ['###', '#d#', '#d#'], map: { '#': '#f1e6ca', d: '#b98530' }, dx: -1, dy: -3 },
  key: { art: ['##.', '###', '##.'], map: { '#': PAL.warm2 }, dx: 0, dy: -2 },
  tray: { art: ['###'], map: { '#': '#dfe2ee' }, dx: -2, dy: 0 },
  cup: { art: ['##', '##'], map: { '#': '#f1e6ca' }, dx: 0, dy: -2 },
  cube: { art: ['##', '##'], map: { '#': '#d6d9e2' }, dx: 0, dy: -2 },
}

const GLYPH: Record<string, readonly string[]> = {
  '?': ['.###.', '...#.', '..#..', '.....', '..#..'], '!': ['..#..', '..#..', '..#..', '.....', '..#..'],
  '…': ['.....', '.....', '#.#.#', '.....', '.....'], '✓': ['.....', '....#', '#..#.', '.##..', '.....'],
  '♥': ['.#.#.', '#####', '#####', '.###.', '..#..'], '♪': ['..##.', '..#.#', '..#..', '.##..', '.##..'],
}

/** What someone can mean, over their head: z is asleep. */
export type Emote = '?' | '!' | '…' | '✓' | '♥' | '♪' | 'z'

/** An arm: which side and how far up, or both. */
export type Arm = 'upL' | 'upR' | 'outL' | 'outR' | 'halfL' | 'halfR' | 'up2' | 'out2'

/** Someone in a picture: Dot, a standard one, or a person. What the stage and the drawing keep about them. */
export interface Actor {
  id?: string
  look: Look
  x: number
  /** Where it is walking to. */
  tx?: number
  /** Drawn in front of those with less. */
  z?: number
  seed?: number
  dir?: number
  /** A standard one: no easing, no wind-up, all on one clock. */
  clone?: boolean
  /** A person, out in the real world. */
  h?: Person
  hidden?: boolean
  arm?: Arm | null
  armWas?: Arm | null
  armAt?: number | null
  /** Working at something, an arm up: a standard one ticks, yours draws back and drives it home. */
  work?: boolean
  workAt?: number
  hold?: string | null
  eyes?: 'shut' | 'glad' | 'open' | null
  blink?: number
  gaze?: number
  gazeY?: number
  gazeHold?: number | null
  yoff?: number
  tyoff?: number
  jump?: { t0: number; ms: number; h: number; from: number; to: number } | null
  /** A standard one's hop, or a person's: up until this time. */
  hop?: number
  /** Being drawn in, a row at a time, from this time. */
  build?: number | null
  move?: { name: MoveName; t0: number } | null
  walking?: boolean
  tWalk0?: number
  tStop?: number
  v?: number
  speed?: number | null
  emote?: Emote | null
  emoteAt?: number | null
  emoteUntil?: number
  /** A person's arms. */
  pose?: string | null
  poseAt?: number | null
  /** Carried along by someone else. */
  carry?: { by: string; dx: number } | null
  /* on the card */
  room?: string
  ox?: number
  fy?: number
  path?: PathStep[] | null
  pathDone?: (() => void) | null
  pathNear?: (() => void) | null
  inRoom?: string | undefined
  waveUntil?: number
  nextBlink?: number
  nextLook?: number
  nextIdle?: number
  /* worked out as it's drawn */
  _strike?: boolean
  _top?: number
  _mid?: number
}

/** A step of a walk across the card: to a place on this deck, or by the lift to another. */
export type PathStep = { x: number; fy?: undefined; t0?: undefined; from?: undefined } | { fy: number; x?: undefined; t0?: number; from?: number }

/* ---------- how yours moves ----------
   A pose is how tall it stands (sq: -1 a pixel taller, 1 a pixel squashed,
   2 two and wider), which way its head leans, how far off the floor it is,
   and which foot is up. A move is a short run of poses, by the clock. */
interface Pose {
  sq: number
  lean: number
  y: number
  foot: number
  arm?: Arm
  eyes?: 'shut'
}
const arc = (k: number, h: number) => Math.round(4 * h * k * (1 - k))
/* the prototype's own hash for the shifting of weight: kept, so it shifts on the same beats */
const hash = (n: number) => {
  let h = (n | 0) * 2654435761
  h ^= h >>> 15
  return (h >>> 0) / 4294967296
}
const MOVES = {
  /* crouch, leave the floor stretched, land flat, and come back up */
  hop: (e: number): Partial<Pose> | null => (e < 90 ? { sq: 1 } : e < 370 ? { y: arc((e - 90) / 280, 6), sq: e < 250 ? -1 : 0 } : e < 440 ? { sq: 2 } : e < 530 ? { sq: 1 } : e < 610 ? { sq: -1 } : null),
  /* a small one, when it hears you */
  perk: (e: number): Partial<Pose> | null => (e < 70 ? { sq: 1 } : e < 250 ? { y: arc((e - 70) / 180, 3), sq: -1 } : e < 320 ? { sq: 1 } : null),
  /* "!": it starts, up on its toes, then settles */
  start: (e: number): Partial<Pose> | null => (e < 60 ? { sq: 1 } : e < 200 ? { y: arc((e - 60) / 140, 2), sq: -1 } : e < 280 ? { sq: 1 } : e < 620 ? { sq: -1 } : null),
  /* "?": its head goes over to one side, and comes back */
  tilt: (e: number): Partial<Pose> | null => (e < 80 ? { sq: 1 } : e < 900 ? { lean: 1, sq: e < 180 ? -1 : 0 } : e < 980 ? { lean: -1 } : null),
  /* "…": it rocks, thinking */
  rock: (e: number): Partial<Pose> | null => (e < 1500 ? { lean: [0, 1, 0, -1][Math.floor(e / 280) % 4] } : null),
  /* a tick: it nods, twice */
  nod: (e: number): Partial<Pose> | null => (e < 520 ? { sq: [1, 0, 1, 0][Math.floor(e / 130)] } : null),
  /* coming down from a height, or off the lift */
  land: (e: number): Partial<Pose> | null => (e < 70 ? { sq: 2 } : e < 150 ? { sq: 1 } : e < 240 ? { sq: -1 } : null),
  /* nothing to do: it stretches */
  stretch: (e: number): Partial<Pose> | null => (e < 120 ? { sq: 1 } : e < 900 ? { sq: -1, arm: 'up2', eyes: 'shut' } : e < 1000 ? { sq: 1 } : null),
}
/** A small move of yours: hop, perk, start, tilt, rock, nod, land or stretch. */
export type MoveName = keyof typeof MOVES
export const MOVE_NAMES = Object.keys(MOVES) as MoveName[]

/** Starts one of yours (the standard ones and people have none). */
export function startMove(a: Actor, name: MoveName, now: number): void {
  if (!a.clone && !a.h) a.move = { name, t0: now }
}

/** Which small move goes with which thing meant. */
export const MEANS: Partial<Record<Emote, MoveName>> = { '!': 'start', '?': 'tilt', '…': 'rock', '✓': 'nod', '♥': 'hop' }

function pose(a: Actor, now: number): Pose {
  const p: Pose = { sq: 0, lean: 0, y: 0, foot: 0 }
  if (a.clone) {
    if (a.walking) {
      const f = Math.floor(now / 110) % 2
      p.foot = f ? 1 : 3
      p.y = f
    }
    if ((a.hop ?? 0) > now) p.y = Math.floor(((a.hop ?? 0) - now) / 90) % 2 ? 2 : 0
    return p
  }
  a._strike = false
  if (a.move) {
    const m = MOVES[a.move.name](now - a.move.t0)
    if (m) Object.assign(p, m)
    else a.move = null
  }
  if (a.jump) {
    const k = Math.min(1, (now - a.jump.t0) / a.jump.ms)
    p.y += arc(k, a.jump.h)
    p.sq = k < 0.15 ? 1 : k < 0.7 ? -1 : 0
  }
  const dir = a.dir ?? 1
  if (a.walking) {
    const e = now - (a.tWalk0 ?? 0)
    if (e < 90) {
      /* the wind-up: down and back */
      p.sq = 1
      p.lean = -dir
    } else {
      const f = Math.floor((e - 90) / 92) % 4
      p.foot = f
      p.y += f % 2
      p.lean = dir
      p.sq = e < 180 ? -1 : 0
    }
  } else if (a.tStop && now - a.tStop < 260) {
    /* and the settle: it rocks on, and back */
    const e = now - a.tStop
    if (e < 90) {
      p.sq = 1
      p.lean = dir
    } else if (e < 170) p.sq = -1
  } else if (a.work && a.arm && !a.move) {
    const ph = (now - (a.workAt ?? 0)) % 620
    p.sq = ph < 170 ? 1 : ph < 260 ? -1 : 0
    a._strike = ph >= 170 && ph < 290
  } else if (!a.move && !a.jump) {
    /* at rest it breathes, and now and then shifts its weight */
    const seed = a.seed ?? 0, slow = a.eyes === 'shut', per = slow ? 4600 : 3100, b = (now + seed) % per
    if (b < per * 0.42) p.sq = -1
    const w = Math.floor((now + seed * 3) / 5300), r = hash(w + seed)
    if (!slow && !a.arm && r < 0.42) {
      const o = (now + seed * 3) % 5300
      if (o > 1500 && o < 2700) p.lean = r < 0.21 ? -1 : 1
    }
  }
  return p
}

/* an arm goes up, or comes down, by way of the frames between */
const RANK: Record<string, number> = { half: 1, out: 2, up: 3 }
const KIND = [null, 'half', 'out', 'up'] as const
const parse = (s: string | null | undefined): Array<[string, string]> =>
  !s ? [] : s === 'up2' ? [['L', 'up'], ['R', 'up']] : s === 'out2' ? [['L', 'out'], ['R', 'out']] : [[s.slice(-1), s.slice(0, -1)]]
const rank = (list: Array<[string, string]>, s: string) => {
  const m = list.find((x) => x[0] === s)
  return m ? RANK[m[1]] : 0
}
function armsOf(a: Actor, now: number, p: Pose): Array<[string, string, number]> {
  const to = parse(p.arm ?? a.arm), from = parse(a.armWas), e = p.arm || a.clone ? 1e9 : now - (a.armAt == null ? -1e9 : a.armAt), out: Array<[string, string, number]> = []
  for (const s of ['L', 'R']) {
    const r1 = rank(to, s), r0 = e > 1e8 ? r1 : rank(from, s), n = Math.abs(r1 - r0), r = r0 + Math.sign(r1 - r0) * Math.min(n, Math.floor(e / 55))
    let kind: string | null = KIND[r], reach = r === 3 && n && e >= n * 55 && e < n * 55 + 90 ? 1 : 0
    if (a.work && r === 3 && r1 === 3) {
      if (a.clone) reach = Math.floor(now / 170) % 2 ? -1 : 0 /* tick, tock */
      else {
        /* draw back, and drive it home */
        const ph = (now - (a.workAt ?? 0)) % 620
        if (ph < 170) kind = 'out'
        else if (ph < 260) reach = 1
      }
    }
    if (kind) out.push([s, kind, reach])
  }
  return out
}

/** Draws an agent, Dot or a standard one, standing on the floor (row 54), at the time `now`. */
export function drawAgent(a: Actor, now: number): void {
  const L = a.look, col = L.col, ex = L.ex, ey = L.ey, p = pose(a, now)
  /* which rows of the grid are drawn: one more when it stands tall, one or two fewer when it squashes */
  const idx = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
  if (p.sq < 0) idx.splice(ey + 2, 0, ey + 1)
  if (p.sq >= 1 && ey + 2 < L.bottom) idx.splice(ey + 2, 1)
  if (p.sq >= 2 && ey + 3 < L.bottom) idx.splice(ey + 2, 1)
  const pb = idx.lastIndexOf(L.bottom), x0 = Math.round(a.x), yb = FLOOR - 1 - Math.round((a.yoff ?? 0) + p.y)
  const built = a.build ? Math.floor((now - a.build) / 55) : 99
  const px = (x: number, j: number, colr: string) => {
    if (pb - j <= built) P(x0 + x + (j <= ey + 1 ? p.lean : 0), yb - (pb - j), colr)
  }
  for (let j = 0; j <= pb; j++) {
    const src = idx[j], row = L.rows[src]
    for (let x = 0; x < 11; x++) {
      const ch = row[x]
      if (ch === '.') continue
      if (src === L.bottom && (p.foot === 1 ? x < 5 : p.foot === 3 ? x > 5 : false)) continue
      px(x, j, ch === '#' ? col[0] : ch === 'd' ? col[1] : col[2])
    }
  }
  if (p.sq >= 2)
    for (let j = pb - 3; j < pb; j++) {
      px(L.left - 1, j, col[0])
      px(L.right + 1, j, col[0])
    }
  const cj = idx.indexOf(ey + 2)
  if (cj > 0 && !a.clone) for (const x of [ex[0] - 1, ex[1] + 1]) if (L.rows[ey + 2][x] === '#') px(x, cj, col[2])
  /* eyes: open (and where they look), shut, or glad */
  const close = ex[1] - ex[0] < 4, kind = close ? 0 : L.eyes % 3, state = (a.blink ?? 0) > now ? 'shut' : p.eyes || a.eyes || 'open'
  let pts: Array<[number, number]>
  if (state === 'shut') pts = close ? [[ex[0], ey + 1], [ex[1], ey + 1]] : [[ex[0] - 1, ey + 1], [ex[0], ey + 1], [ex[1], ey + 1], [ex[1] + 1, ey + 1]]
  else if (state === 'glad')
    pts = close
      ? [[ex[0] - 1, ey + 1], [ex[0], ey], [ex[1], ey], [ex[1] + 1, ey + 1]]
      : [[ex[0] - 1, ey + 1], [ex[0], ey], [ex[0] + 1, ey + 1], [ex[1] - 1, ey + 1], [ex[1], ey], [ex[1] + 1, ey + 1]]
  else {
    const g = a.gaze ?? 0, gy = a.gazeY ?? 0
    const sets: Array<Array<[number, number]>> = [
      [[ex[0], ey], [ex[0], ey + 1], [ex[1], ey], [ex[1], ey + 1]],
      [[ex[0], ey + 1], [ex[1], ey + 1]],
      [[ex[0] - 1, ey + 1], [ex[0], ey + 1], [ex[1], ey + 1], [ex[1] + 1, ey + 1]],
    ]
    pts = sets[kind].map(([x, y]) => [x + g, y + gy])
  }
  for (const [x, y] of pts) px(x, y, PAL.ink)
  /* arms, and what is in the hand */
  const aj = ey + 2
  let hand: [number, number] | null = null
  for (const [s, kind, reach] of armsOf(a, now, p)) {
    const d = s === 'L' ? -1 : 1, sx = s === 'L' ? L.left - 1 : L.right + 1
    if (kind === 'up') {
      px(sx, aj, col[0])
      px(sx + d, aj - 1, col[0])
      px(sx + d, aj - 2, col[0])
      if (reach > 0) px(sx + d, aj - 3, col[0])
      px(sx + d, aj - 3 - reach, col[2])
      hand = [sx + d, aj - 3 - reach]
    } else if (kind === 'out') {
      px(sx, aj, col[0])
      px(sx + d, aj, col[0])
      px(sx + d * 2, aj, col[2])
      hand = [sx + d * 2, aj]
    } else {
      px(sx, aj, col[0])
      px(sx + d, aj + 1, col[2])
      hand = [sx + d, aj + 1]
    }
  }
  if (a.hold && ITEMS[a.hold]) {
    const it = ITEMS[a.hold], h: [number, number] = hand ?? [L.right + 1, aj + 1]
    rows(x0 + h[0] + it.dx, yb - (pb - h[1]) + it.dy + (hand ? 0 : 2), it.art, it.map)
  }
  a._top = yb - pb + L.top
  a._mid = x0 + 5 + p.lean
}

/** Draws a person, out in the real world. They breathe and blink too, each in their own time. */
export function drawPerson(a: Actor, now: number): void {
  const S = a.h
  if (!S) return
  const x = Math.round(a.x), f = a.walking ? Math.floor(now / 150) % 2 : 0, y = FLOOR - 22 - (a.walking && f ? 1 : 0)
  const g = a.gaze ?? 0, br = a.walking ? 0 : Math.floor((now + x * 53) / 1700) % 2, hy = y - br, shut = (now + x * 97) % 3900 < 130
  R(x + 2, hy, 4, 1, S.hair)
  R(x + 1, hy + 1, 6, 1, S.hair)
  R(x + 1, hy + 2, 6, 4, S.skin)
  P(x + 1, hy + 2, S.hair)
  P(x + 6, hy + 2, S.hair)
  R(x + 2, hy + 5, 4, 1, S.skin)
  R(x + 3, hy + 6, 2, 1 + br, S.skin)
  if (S.long) {
    R(x, hy + 1, 1, 7, S.hair)
    R(x + 7, hy + 1, 1, 7, S.hair)
  }
  if (!shut) {
    P(x + 2 + g, hy + 3, PAL.ink)
    P(x + 5 + g, hy + 3, PAL.ink)
  }
  R(x + 1, y + 7, 6, 7, S.top)
  if (S.lan) {
    P(x + 3, y + 8, S.lan)
    P(x + 4, y + 9, S.lan)
    P(x + 4, y + 10, PAL.cream)
  }
  R(x + 1, y + 14, 6, 1, S.legs)
  const tapF = a.pose === 'tap' ? Math.floor(now / 260) % 2 : 0
  R(x + 1, y + 15, 2, 6 - (f === 1 ? 1 : 0), S.legs)
  R(x + 5, y + 15, 2, 6 - (a.walking && f === 0 ? 1 : 0), S.legs)
  R(x + 1, y + 21 - (f === 1 ? 1 : 0), 2, 1, PAL.ink)
  R(x + 5, y + 21 - (a.walking && f === 0 ? 1 : 0) - tapF, 2 + tapF, 1, PAL.ink)
  /* arms: a new pose is reached by way of a frame between */
  const e = now - (a.poseAt == null ? -1e9 : a.poseAt), p = e < 90 && a.pose !== 'tap' ? 'mid' : a.pose
  const down = (sx: number) => {
    R(sx, y + 8, 1, 4, S.top)
    P(sx, y + 12, S.skin)
  }
  const out = (sx: number, s: number) => {
    R(Math.min(sx, sx + s * 2), y + 8, 3, 1, S.top)
    P(sx + s * 3, y + 8, S.skin)
  }
  const up = (sx: number) => {
    R(sx, y + 4, 1, 5, S.top)
    P(sx, y + 3, S.skin)
  }
  const mid = (sx: number, s: number) => {
    R(sx, y + 8, 1, 2, S.top)
    P(sx + s, y + 10, S.top)
    P(sx + s * 2, y + 11, S.skin)
  }
  if (p === 'mid') {
    mid(x, -1)
    mid(x + 7, 1)
  } else if (p === 'up') {
    up(x)
    up(x + 7)
  } else if (p === 'pointR') {
    down(x)
    out(x + 7, 1)
  } else if (p === 'pointL') {
    out(x, -1)
    down(x + 7)
  } else if (p === 'watch') {
    down(x)
    R(x + 7, y + 8, 1, 2, S.top)
    R(x + 5, y + 10, 3, 1, S.top)
    P(x + 4, y + 10, S.skin)
  } else {
    down(x)
    down(x + 7)
  }
  if (a.hold && ITEMS[a.hold]) {
    const it = ITEMS[a.hold]
    rows(x + (p === 'pointL' ? -5 : 10), y + (p && p.startsWith('point') ? 6 : 11), it.art, it.map)
  }
  a._top = hy
  a._mid = x + 4
}

/** A bubble someone else's drawing adds: one of the standard ones', worked out where it stands. */
export interface Pop {
  emote: Emote
  emoteUntil: number
  clone: true
  _mid: number
  _top: number
  /** The floor it stands on, on the card. */
  f: number
}

/**
 * What someone means, over their head. Yours pops: a dot, a small one, the
 * whole thing a pixel too high, then it settles. A standard one's is simply
 * there, and then simply not.
 */
export function drawBubble(a: Pick<Actor, 'emote' | 'emoteAt' | 'emoteUntil' | 'hidden' | 'clone' | 'h' | '_mid' | '_top'>, now: number, minY?: number): void {
  if (!a.emote || (a.emoteUntil ?? 0) < now || a.hidden) return
  const mid = a._mid ?? 0, top = a._top ?? 0
  const x = mid - 4, y = Math.max(minY ?? 1, top - 11)
  if (a.emote === 'z') {
    /* asleep: small z's drift up and away */
    for (let i = 0; i < 2; i++) {
      const t = ((now + i * 1300) % 2600) / 2600, zx = mid + 4 + Math.round(t * 5), zy = top - 2 - Math.round(t * 9), col = t > 0.75 ? PAL.k4 : PAL.cream2
      if (t < 0.4) rows(zx, zy, ['##', '##'], { '#': col })
      else rows(zx, zy - 1, ['###', '.#.', '###'], { '#': col })
    }
    return
  }
  const g = GLYPH[a.emote]
  if (!g) return
  const plain = a.clone || a.h
  const e = plain ? 1e9 : now - (a.emoteAt == null ? -1e9 : a.emoteAt), left = plain ? 1e9 : (a.emoteUntil ?? 0) - now
  if (e < 60 || left < 50) {
    R(mid - 1, top - 4, 2, 2, PAL.cream)
    return
  }
  if (e < 120 || left < 110) {
    R(mid - 2, top - 8, 5, 5, PAL.cream)
    P(mid - 1, top - 3, PAL.cream)
    return
  }
  const o = e < 200 ? -1 : 0
  R(x + 1, y + o, 7, 9, PAL.cream)
  R(x, y + 1 + o, 9, 7, PAL.cream)
  P(x + 3, y + 9 + o, PAL.cream)
  P(x + 4, y + 9 + o, PAL.cream)
  P(x + 3, y + 10 + o, PAL.cream)
  rows(x + 2, y + 2 + o, g, { '#': a.emote === '✓' ? '#2f7d55' : a.emote === '♥' ? PAL.red : a.emote === '!' ? '#c8452c' : PAL.ink })
}
