// The card. A graphics card seen from the side with its front cut away,
// standing by itself on the page: no sky behind it, so it has to look right
// on kelve's light page and its dark one. The fan end still has its cover,
// the bracket end has the way out (and, when the person is signed in, a
// lead plugged into it), the gold contacts hang underneath. Along the top
// is a rack of pods; under it are two decks of three rooms. Three rooms are
// the app: the quarters, the sandbox and the log. The two in the middle
// have no job: they hold the lift, and the standard ones. The port, by the
// bracket, is the way out.
//
// It is handed a small state (`CardState`) and draws what it says. What
// never moves (`drawStill`) is drawn onto a canvas that is kept; what does
// (`drawLive`, `drawFront`) is drawn every frame over it.
//
// The prototype's ship.js, typed.

import { drawAgent, drawBubble, FLOOR, GREY_LOOK, ITEMS, type Actor, type Pop } from './agent'
import type { Happening } from './day'
import { K, PAL, type Colours } from './palette'
import { A, ctx, disk, glow, P, R, rng, rows, text } from './pixels'

/** A room of the card: three are the app, the port is the way out, and two have no job. */
export type RoomId = 'quarters' | 'gym' | 'log' | 'sim' | 'cafe' | 'port'
/** The three rooms that are the app: the quarters, the sandbox and the log. */
export type AppRoom = 'quarters' | 'sim' | 'log'
export const APP_ROOMS: readonly AppRoom[] = ['quarters', 'sim', 'log']

export const SHIP = {
  w: 304,
  cx: 152,
  cy: 61,
  /** Each deck's floor. */
  deck: { 1: 65, 2: 109 } as Record<number, number>,
  /** Where the lift runs. */
  lift: 176,
  rooms: {
    quarters: { x: 59, y: 25, w: 68, deck: 1, job: true }, gym: { x: 130, y: 25, w: 92, deck: 1, job: false }, log: { x: 225, y: 25, w: 68, deck: 1, job: true },
    sim: { x: 59, y: 69, w: 68, deck: 2, job: true }, cafe: { x: 130, y: 69, w: 92, deck: 2, job: false }, port: { x: 225, y: 69, w: 68, deck: 2, job: true },
  } as Record<RoomId, { x: number; y: number; w: number; deck: number; job: boolean }>,
  /** A lamp by the door of each room that is the app. */
  lamp: { quarters: [122, 27], sim: [122, 71], log: [227, 27] } as Record<AppRoom, [number, number]>,
}
/** How much of the card's own space its canvas shows. */
export const VIEW = { x: -6, y: -5, w: 316, h: 134 }

/** Where a room's left wall is on the card. */
export const ox = (room: RoomId): number => SHIP.rooms[room].x
/** The floor a room stands on. */
export const floorOf = (room: RoomId): number => SHIP.deck[SHIP.rooms[room].deck]
/** The room at a place on a deck. */
export const roomAt = (x: number, fy: number): RoomId | undefined =>
  (Object.keys(SHIP.rooms) as RoomId[]).find((id) => {
    const r = SHIP.rooms[id]
    return SHIP.deck[r.deck] === fy && x >= r.x - 2 && x < r.x + r.w + 2
  })
/** A lamp does not simply come on: it catches, twice, and then it holds. */
export const flick = (e: number): boolean => e > 260 || e < 50 || (e >= 120 && e < 160)

/** What the card is told to show. */
export interface CardState {
  /** Dot's colours: the blanket, the rug and the fan's hub are in them. */
  col: Colours
  /** Dot is off: its lamp goes out and it sleeps. */
  off: boolean
  offAt: number | null
  /** What it has brought home. */
  shelf: { wrench?: boolean; menu?: boolean }
  /** How far the hatch is open, 0 to 1: ajar once it has been out. */
  hatch: number
  open: number | null
  hatchAt: number | null
  /** Wet footprints across the cafeteria. */
  foot: boolean
  /** The lamps by the doors of the rooms that are the app: lit when something new is waiting there. */
  lights: Partial<Record<AppRoom, boolean>>
  lightAt: Partial<Record<AppRoom, number | null>>
  /** What the standard ones are doing. */
  hap: Happening | null
  night: boolean
  /** The gym's clock: hours and minutes. */
  clock: [number, number]
  /** The room lit by its outline: pointed at, or the tour's. */
  hover: RoomId | null
  liftY: number
  /** They all start at once, until this time. */
  jolt: number
  /** Where yours is, while it walks. */
  hero: { x: number; fy: number } | null
  stir: boolean
  inAt: Partial<Record<RoomId, number>>
  /** Signed in: a lead in the bracket, and its lamp. */
  signed: boolean
  signedAt: number | null
}

/** A card with nothing new, at ten in the morning, signed out. */
export function freshCard(col: Colours): CardState {
  return { col, off: false, offAt: null, shelf: {}, hatch: 0, open: null, hatchAt: null, foot: false, lights: {}, lightAt: {}, hap: null, night: false, clock: [10, 0], hover: null, liftY: SHIP.deck[1], jolt: 0, hero: null, stir: false, inAt: {}, signed: false, signedAt: null }
}

/* ---------- the rooms ---------- */
type RoomFn = (x: number, y: number, s: CardState & { open: number }, t: number) => void
const roomQuarters: RoomFn = (x, y, s, t) => {
  const col = s.col, e = t - (s.offAt == null ? -1e9 : s.offAt), lit = s.off ? e < 140 && e > 70 : flick(e)
  R(x, y, 68, 40, K.plum1); R(x, y + 27, 68, 13, K.plum0); R(x, y + 26, 68, 1, K.plum2)
  disk(x + 13, y + 12, 6, K.plum2); disk(x + 13, y + 12, 5, K.night0); P(x + 11, y + 10, K.hull3); P(x + 15, y + 13, K.gold); P(x + 12, y + 15, K.hull2)
  R(x + 26, y + 7, 11, 9, K.gold); R(x + 27, y + 8, 9, 7, K.sky); R(x + 27, y + 12, 9, 3, K.green); R(x + 30, y + 11, 3, 1, K.green); R(x + 33, y + 9, 2, 2, K.lamp)
  /* the shelf: a plant, and whatever it has brought home */
  R(x + 44, y + 15, 21, 1, K.wood2); R(x + 46, y + 12, 3, 3, K.coralD); R(x + 46, y + 9, 1, 3, K.green); R(x + 48, y + 10, 1, 2, K.green); R(x + 47, y + 8, 1, 2, K.greenL)
  if (s.shelf.wrench) rows(x + 52, y + 10, ITEMS.wrench.art, ITEMS.wrench.map)
  if (s.shelf.menu) rows(x + 58, y + 12, ITEMS.menu.art, ITEMS.menu.map)
  /* the bed, with a blanket in its own colour */
  R(x + 65, y + 22, 2, 18, K.wood1); R(x + 42, y + 34, 24, 3, K.wood0); R(x + 42, y + 37, 2, 3, K.wood0); R(x + 63, y + 37, 2, 3, K.wood0)
  R(x + 43, y + 31, 22, 3, K.cream); R(x + 43, y + 30, 14, 4, col[0]); R(x + 43, y + 30, 14, 1, col[2]); R(x + 43, y + 33, 14, 1, col[1]); R(x + 59, y + 28, 6, 3, K.paper)
  /* a lamp, and its light */
  if (lit) glow(x + 8, y + 26, 11, K.lamp, 0.045)
  R(x + 4, y + 33, 9, 1, K.wood2); R(x + 8, y + 34, 1, 6, K.wood1); R(x + 8, y + 30, 1, 3, K.goldD); R(x + 5, y + 27, 7, 3, lit ? K.lamp : K.plum2); R(x + 6, y + 26, 5, 1, lit ? K.lamp : K.plum2); R(x + 5, y + 29, 7, 1, lit ? K.gold : K.plum0)
  for (let i = 0; i < 22; i += 2) R(x + 16 + i, y + 39, 2, 1, i % 4 ? col[2] : col[0])
}
/* the sandbox, small: the workshop's stations, in the workshop's colours */
const roomSim: RoomFn = (x, y, _s, t) => {
  R(x, y, 68, 40, PAL.k2); R(x, y, 68, 3, PAL.k1); for (let i = 10; i < 68; i += 14) R(x + i, y + 3, 1, 33, PAL.k1); R(x, y + 36, 68, 4, PAL.k3); R(x, y + 36, 68, 1, PAL.k4)
  /* shelves */
  R(x + 5, y + 9, 15, 27, PAL.k1)
  ;[15, 22, 29].forEach((sy, r) => { R(x + 5, y + sy, 15, 1, PAL.k4); for (let i = 0; i < 6; i++) R(x + 6 + i * 2 + (i > 3 ? 1 : 0), y + sy - 4 + (i % 2), 1, 4 - (i % 2), r === 2 ? '#c9a15a' : i % 3 ? PAL.k4 : PAL.metal3) })
  /* the bench, and three pieces on it */
  R(x + 24, y + 33, 14, 1, PAL.metal); R(x + 25, y + 34, 1, 2, PAL.metal3); R(x + 36, y + 34, 1, 2, PAL.metal3)
  ;[27, 30, 33].forEach((px, i) => R(x + px, y + 31, 2, 2, i === 1 ? PAL.teal : PAL.metal2)); R(x + 30, y + 22, 3, 2, PAL.warm)
  /* the machine, its lever and its lamps */
  R(x + 44, y + 28, 12, 8, PAL.metal3); R(x + 44, y + 28, 12, 1, PAL.metal2); R(x + 46, y + 30, 4, 4, PAL.k1); P(x + 47 + (Math.floor(t / 400) % 2), y + 31, PAL.cream); R(x + 52, y + 24, 2, 4, PAL.metal3); R(x + 42, y + 30, 1, 6, PAL.metal2); P(x + 42, y + 29, PAL.red)
  for (let i = 0; i < 5; i++) P(x + 45 + i * 2, y + 12, PAL.k4)
  /* the board */
  R(x + 59, y + 22, 7, 9, PAL.k4); R(x + 60, y + 23, 5, 7, PAL.k1); P(x + 61, y + 24, PAL.cream); P(x + 63, y + 26, PAL.cream2)
}
/** Standard's mark in pixels: a grey disc with an equals sign through it. */
const STANDARD_DISC = ['..###..', '.#####.', '##...##', '#######', '##...##', '.#####.', '..###..']
const roomGym: RoomFn = (x, y, s) => {
  R(x, y, 92, 40, '#2a2e52'); R(x, y + 9, 92, 2, K.orange); R(x, y + 12, 92, 1, K.goldD); R(x, y + 30, 92, 10, '#232645'); R(x, y + 38, 92, 2, '#a45a36')
  /* a clock that keeps the time on the person's computer */
  disk(x + 12, y + 21, 5, K.hull0); disk(x + 12, y + 21, 4, K.cream)
  const hand = (a: number, len: number, col: string) => { for (let k = 1; k <= len; k++) P(x + 12 + Math.round(Math.sin(a) * k), y + 21 - Math.round(Math.cos(a) * k), col) }
  hand((s.clock[1] / 60) * Math.PI * 2, 3, K.steelD); hand((((s.clock[0] % 12) + s.clock[1] / 60) / 12) * Math.PI * 2, 2, K.ink); P(x + 12, y + 21, K.ink)
  /* weights, and a cooler */
  R(x + 62, y + 18, 20, 1, K.hull3)
  ;[64, 70, 76].forEach((wx) => { R(x + wx, y + 19, 1, 2, K.hull3); R(x + wx - 1, y + 21, 1, 3, K.hull0); P(x + wx, y + 22, K.steelD); R(x + wx + 1, y + 21, 1, 3, K.hull0) })
  R(x + 85, y + 29, 5, 11, K.cream); R(x + 85, y + 32, 5, 1, K.steelD); R(x + 86, y + 23, 3, 6, K.sky); R(x + 86, y + 23, 3, 1, K.skyL)
  /* a shelf of Standard's mugs, the same mug each, with its disc */
  for (let i = 0; i < 4; i++) { R(x + 21 + i * 4, y + 19, 3, 3, K.cloneL); P(x + 22 + i * 4, y + 20, K.cloneD) }
  R(x + 19, y + 22, 17, 1, K.hull2)
}
/** Standard's banner, its disc and its name, hung across the gym in front of the lift's rails. */
function standardBanner(): void {
  const { x, y } = SHIP.rooms.gym
  R(x + 23, y + 3, 47, 11, K.cloneL); R(x + 23, y + 14, 47, 1, K.cloneD)
  rows(x + 26, y + 5, STANDARD_DISC, { '#': K.cloneD }); text('STANDARD', x + 36, y + 6, K.cloneD)
}
const roomCafe: RoomFn = (x, y, s) => {
  R(x, y, 92, 40, '#25423f'); R(x, y + 28, 92, 12, '#1e3735'); R(x, y + 27, 92, 1, K.pcb)
  for (let i = 0; i < 92; i += 2) { R(x + i, y + 38 + ((i / 2) % 2), 2, 1, '#3d6660'); R(x + i, y + 39 - ((i / 2) % 2), 2, 1, '#162c2a') }
  R(x + 1, y + 2, 37, 9, K.hull0); text('CAFETERIA', x + 2, y + 4, K.gold)
  R(x, y + 26, 16, 12, K.cream); R(x, y + 25, 17, 1, K.paper); R(x, y + 30, 16, 1, K.steelD)
  R(x + 3, y + 13, 10, 12, K.steel); R(x + 3, y + 13, 10, 1, K.steelL); R(x + 5, y + 15, 6, 3, K.hull0); R(x + 7, y + 20, 2, 3, K.steelD); P(x + 6, y + 16, K.green)
  R(x + 72, y, 1, 7, K.hull0); R(x + 69, y + 7, 7, 3, K.gold); R(x + 70, y + 6, 5, 1, K.gold); R(x + 71, y + 10, 3, 1, K.lamp)
  if (!s.night) for (let j = 0; j < 17; j++) A(x + 71 - ((j / 2) | 0), y + 11 + j, 3 + 2 * ((j / 2) | 0), 1, K.lamp, 0.05)
  /* after the drip: wet footprints, in from the simulator */
  if (s.foot) for (let i = 0; i < 6; i++) P(x + 2 + i * 5, y + 38 + (i % 2), i < 4 ? PAL.water2 : '#3d6f9c')
}
const roomLog: RoomFn = (x, y) => {
  R(x, y, 68, 40, '#3a2f40'); R(x, y + 30, 68, 10, '#312838')
  const r = rng(3), cols = ['#a5523f', K.goldD, '#2e7c85', K.hull2, K.cream, '#8a4f6c', K.pcb]
  ;[9, 18, 27].forEach((sy) => {
    R(x + 3, y + sy, 38, 1, K.wood1)
    let bx = x + 4
    while (bx < x + 39) {
      const h = 4 + ((r() * 3) | 0), w = r() < 0.3 ? 3 : 2
      if (r() < 0.14) { bx += 3; continue }
      R(bx, y + sy - h, w, h, cols[(r() * cols.length) | 0]); if (w === 3) P(bx + 1, y + sy - h + 1, K.paper)
      bx += w + (r() < 0.2 ? 1 : 0)
    }
  })
  R(x + 43, y + 5, 1, 35, K.wood2); R(x + 47, y + 5, 1, 35, K.wood2); for (let j = 9; j < 40; j += 5) R(x + 44, y + j, 3, 1, K.wood2)
  glow(x + 61, y + 24, 9, K.lamp, 0.05)
  R(x + 50, y + 31, 17, 2, K.wood1); R(x + 51, y + 33, 2, 7, K.wood0); R(x + 64, y + 33, 2, 7, K.wood0)
  R(x + 52, y + 29, 9, 2, K.paper); R(x + 56, y + 28, 1, 3, K.cloneD); R(x + 53, y + 29, 2, 1, K.cloneD); R(x + 58, y + 29, 2, 1, K.cloneD)
  R(x + 64, y + 22, 1, 9, K.hull3); R(x + 61, y + 21, 4, 1, K.hull3); R(x + 59, y + 22, 4, 2, K.gold); R(x + 60, y + 24, 2, 1, K.lamp)
}
const roomPort: RoomFn = (x, y, s, t) => {
  const open = s.open, e = t - (s.hatchAt == null ? -1e9 : s.hatchAt)
  R(x, y, 68, 40, '#2a3856'); R(x, y + 30, 68, 10, '#232f4a'); for (let i = 16; i < 60; i += 17) R(x + i, y, 1, 30, '#243150')
  /* daylight, as far in as the hatch lets it */
  if (open > 0) {
    for (let j = Math.round(30 * (1 - open)); j < 30; j++) { A(x + 62 - j, y + 9 + j, 6 + j, 1, K.sky, 0.13); A(x + 64 - (j >> 1), y + 9 + j, 4 + (j >> 1), 1, K.sky, 0.12) }
    A(x + 68 - Math.round(40 * open), y + 38, Math.round(40 * open), 2, K.sky, 0.4)
  }
  for (let j = 6; j < 38; j += 2) R(x + 64, y + j, 2, 2, (j / 2) % 2 ? K.gold : K.ink)
  /* its lamp: red while it is shut; it catches before it holds green */
  R(x + 58, y + 2, 5, 4, K.hull0); R(x + 59, y + 3, 3, 2, open >= 0.9 ? (flick(e) ? K.green : '#2c5a3c') : open > 0 ? K.gold : Math.floor(t / 700) % 2 ? K.red : '#7c3a34')
  R(x + 5, y + 5, 24, 11, K.hull0); R(x + 5, y + 5, 24, 1, K.hull2)
  for (let j = 0; j < 4; j++) for (let i = 0; i < 5; i++) if ((i * 7 + j * 3 + ((t / 1600) | 0) * (j + 1)) % 5 > 1) R(x + 7 + i * 4, y + 7 + j * 2, 3, 1, j === 0 ? K.gold : K.goldD)
  R(x + 6, y + 34, 16, 2, K.wood2); R(x + 7, y + 36, 1, 4, K.wood0); R(x + 20, y + 36, 1, 4, K.wood0)
  R(x + 25, y + 33, 8, 7, K.coralD); R(x + 25, y + 33, 8, 1, K.coral); R(x + 27, y + 31, 4, 2, K.hull0); R(x + 28, y + 32, 2, 1, '#2a3856'); R(x + 28, y + 36, 2, 1, K.gold)
}
const drawRoom: Record<RoomId, RoomFn> = { quarters: roomQuarters, sim: roomSim, gym: roomGym, cafe: roomCafe, log: roomLog, port: roomPort }
const board = (() => {
  const r = rng(5), b: Array<[number, number]> = []
  for (let i = 0; i < 26; i++) b.push([44 + ((r() * 246) | 0), 1 + ((r() * 5) | 0)])
  return b
})()

/* ---------- the standard ones ----------
   Whatever they are doing, they are all doing it, on one clock. `re` is how
   they take it when yours comes through the room. */
interface Re {
  on: boolean
  kind: string
  hx: number
  t0: number
}
function standard(x: number, f: number, does: string, t: number, re: Re, s: CardState, pops: Pop[]): void {
  const c = ctx(), beat = (ms: number) => Math.floor(t / ms) % 2, kind = re.on ? re.kind : null, held = kind === 'watch' || kind === 'wave' || kind === 'still'
  if (does === 'queue' && !held) x -= beat(1400)
  const a: Actor = { look: GREY_LOOK, clone: true, x, blink: t % 4200 < 140 ? t + 1 : 0 }
  let pre: (() => void) | null = null, post: (() => void) | null = null, emote: Pop['emote'] | null = null
  const table = () => { R(x + 10, FLOOR - 7, 5, 1, K.wood2); R(x + 12, FLOOR - 6, 1, 6, K.wood0) }
  if (does === 'lift') {
    const up = kind === 'wave' ? 0 : held ? 1 : beat(560)
    a.arm = up ? 'up2' : null
    post = () => { const by = up ? (a._top ?? 0) - 1 : kind === 'wave' ? FLOOR - 2 : (a._top ?? 0) + 6; R(x - 1, by, 13, 1, K.steel); R(x - 2, by - 1, 2, 3, K.hull0); R(x + 10, by - 1, 2, 3, K.hull0) }
  } else if (does === 'jog') {
    a.yoff = 2; a.walking = !held
    pre = () => { R(x - 2, FLOOR - 2, 15, 2, K.hull0); const st = held ? 0 : Math.floor(t / 110) % 4; for (let k = 0; k < 4; k++) P(x - 2 + ((k * 4 + 15 - st) % 15), FLOOR - 2, K.hull2); R(x + 12, FLOOR - 13, 1, 11, K.hull3); R(x + 10, FLOOR - 15, 4, 3, K.hull0); P(x + 11, FLOOR - 14, K.green) }
  } else if (does === 'jump') {
    const up = held ? 0 : beat(380)
    a.arm = up ? 'up2' : null; a.yoff = up ? 3 : 0
  } else if (does === 'stare') { a.gaze = -1; a.gazeY = -1 }
  else if (does === 'line') a.gaze = 1
  else if (does === 'eat') {
    const bite = held ? 0 : beat(620)
    a.yoff = 2; a.arm = bite ? 'upR' : null; a.hold = bite ? 'cube' : null
    pre = () => R(x + 3, FLOOR - 2, 5, 2, K.wood0)
    post = () => { table(); if (!bite) R(x + 11, FLOOR - 9, 2, 2, K.cloneL) }
  } else if (does === 'queue') { a.arm = 'outL'; a.hold = 'tray'; a.gaze = -1 }
  else if (does === 'toast') { a.arm = 'upR'; a.hold = 'cup'; if (t % 2400 < 360) a.hop = t - (t % 2400) + 360 }
  else if (does === 'party') {
    a.yoff = 2; a.gaze = 1; a.gazeY = 1
    pre = () => R(x + 3, FLOOR - 2, 5, 2, K.wood0)
    post = () => { table(); R(x + 11, FLOOR - 9, 2, 2, K.cloneL); P(x + 11, FLOOR - 10, K.paper); P(x + 11, FLOOR - 11, beat(200) ? K.gold : K.lamp); const m = a._mid ?? 0, tp = a._top ?? 0; P(m, tp - 3, K.gold); R(m - 1, tp - 2, 3, 1, K.rose); R(m - 2, tp - 1, 5, 1, K.rose) }
  } else if (does === 'read') { a.gaze = -1; a.gazeY = -1; if (t % 5200 < 1300) emote = '…' }
  else if (does === 'sleepq') {
    a.eyes = 'shut'
    post = () => { if (beat(800)) rows((a._mid ?? 0) + 3, (a._top ?? 0) - 5, ['###', '.#.', '###'], { '#': K.cloneL }); else rows((a._mid ?? 0) + 4, (a._top ?? 0) - 3, ['##', '##'], { '#': K.cloneD }) }
  }
  if (kind === 'watch' || kind === 'wave') { a.gaze = Math.sign(re.hx - (x + 5)); a.gazeY = 0 }
  if (kind === 'wave') { a.arm = 'upL'; a.hold = null }
  if (kind === 'dots') emote = '…'
  if (kind === 'hop' && t - re.t0 < 360) a.hop = re.t0 + 360
  if (kind === 'hop' && t - re.t0 < 900) emote = '!'
  if (s.jolt > t) { a.hop = s.jolt; emote = '!'; a.eyes = null }
  c.save(); c.translate(0, f - FLOOR); if (pre) pre(); drawAgent(a, t); if (post) post(); c.restore()
  if (emote) pops.push({ emote, emoteUntil: t + 1, clone: true, _mid: a._mid ?? 0, _top: a._top ?? 0, f })
}
function crowd(id: RoomId, n: number, does: string, t: number, s: CardState, pops: Pop[]): void {
  const r = SHIP.rooms[id], f = SHIP.deck[r.deck], h = s.hero, on = !!h && h.fy === f && h.x >= r.x - 4 && h.x <= r.x + r.w + 4
  if (on && !s.inAt[id]) s.inAt[id] = t
  if (!on) s.inAt[id] = 0
  const re: Re = { on, kind: s.hap?.pass ?? 'none', hx: h ? h.x : 0, t0: s.inAt[id] ?? 0 }
  const x0 = r.x + (id === 'cafe' ? 20 : 4), x1 = r.x + r.w - 16, pitch = n > 1 ? Math.min(15, (x1 - x0) / (n - 1)) : 0, start = (x0 + x1) / 2 - (pitch * (n - 1)) / 2
  for (let i = 0; i < n; i++) standard(does === 'queue' || does === 'sleepq' ? r.x + 18 + i * 12 : Math.round(start + i * pitch), f, does, t, re, s, pops)
}

/* ---------- the whole of it ---------- */
/** kelve, lower case always, in pixels: seven rows, an x-height of five. */
const KELVE = [
  '#.........#............',
  '#.........#............',
  '#..#..##..#..#...#..##.',
  '#.#..#..#.#..#...#.#..#',
  '##...####.#...#.#..####',
  '#.#..#....#...#.#..#...',
  '#..#..###..#...#....###',
]

/** What never moves: drawn onto a canvas that is kept, and again only when something about it changes. */
export function drawStill(t: number, s: CardState): void {
  const top = 7, bot = 113
  /* the covered end, with its fan */
  R(2, top, 56, bot - top, K.hull1); R(0, top + 4, 2, bot - top - 8, K.hull1); R(1, top + 2, 1, bot - top - 4, K.hull1)
  R(2, top, 56, 1, K.hull2); R(2, bot - 2, 56, 2, K.hull0); R(0, top + 4, 1, bot - top - 8, K.hull2)
  for (let i = 0; i < 3; i++) R(6 + i * 4, bot - 8, 2, 4, K.hull0)
  disk(29, 58, 25, K.hull0); disk(29, 58, 24, K.hull2); disk(29, 58, 22, K.night0)
  rows(18, 94, KELVE, { '#': K.hull2 })
  for (const [x, y] of [[4, 11], [53, 11], [4, bot - 6], [53, bot - 6]]) P(x, y, K.hull3)
  disk(10, 19, 4, K.hull3); disk(10, 19, 3, K.night0)
  /* the cut: the plates between everything */
  R(56, top, 238, 4, K.sect); R(56, top, 238, 1, K.hull3)
  R(56, 23, 238, 2, K.sect); R(56, 23, 238, 1, K.hull3)
  R(56, 65, 238, 4, K.sect); R(56, 65, 238, 1, K.hull3)
  R(56, 109, 238, 4, K.sect); R(56, 109, 238, 1, K.hull3); R(56, 112, 238, 1, K.hull0)
  /* the rack: a pod each */
  R(59, 11, 235, 12, K.hull0)
  for (let i = 0; i < 18; i++) { const px = 59 + i * 13; R(px + 12, 11, 1, 12, K.hull1); R(px, 22, 12, 1, K.hull1) }
  const rs = { ...s, open: s.open == null ? s.hatch : s.open }
  for (const id of Object.keys(SHIP.rooms) as RoomId[]) { const r = SHIP.rooms[id]; drawRoom[id](r.x, r.y, rs, t) }
  R(56, top, 3, bot - top - 1, K.sect); R(56, top, 1, bot - top - 1, K.hull3)
  for (const x of [127, 222]) { R(x, 25, 3, 84, K.sect); R(x, 25, 1, 84, K.hull3) }
  for (const x of [127, 222]) for (const f of [65, 109]) { R(x, f - 17, 3, 17, K.hull0); R(x, f - 18, 3, 1, K.gold) }
  R(168, 65, 16, 4, K.hull0); for (const x of [168, 183]) { R(x, 25, 1, 40, K.hull2); R(x, 69, 1, 40, K.hull2); R(x, 65, 1, 4, K.hull2) }
  standardBanner()
  /* fins along the top, and where the power comes in */
  for (let x = 62; x < 290; x += 3) { R(x, 2, 2, 5, K.hull2); R(x, 1, 2, 1, K.hull3) }
  R(236, -3, 18, 10, K.hull0); R(237, -2, 16, 1, K.hull2); for (let i = 0; i < 4; i++) R(239 + i * 4, 0, 2, 3, K.gold)
  /* the board edge underneath, and its gold fingers */
  R(40, 113, 256, 5, K.pcb); R(40, 113, 256, 1, K.pcbL); R(40, 117, 256, 1, K.pcbD)
  for (const [x, w] of board) R(x, 115, w, 1, K.pcbD)
  for (let x = 84; x < 208; x += 3) if (x < 108 || x > 114) { R(x, 118, 2, 5, K.gold); R(x, 122, 2, 1, K.goldD) }
  /* the bracket, with an edge that shows on a light page, and the way out: a shutter, down, ajar, or up */
  R(294, 1, 7, 122, K.steel); R(294, 1, 7, 1, K.steelL); R(300, 1, 1, 122, K.steelD); R(294, 1, 1, 122, K.steelL); R(294, 122, 7, 1, K.steelD); R(296, 4, 2, 2, K.steelD); R(296, 117, 2, 2, K.steelD)
  for (let j = 32; j < 58; j += 4) R(296, j, 3, 2, K.steelD)
  /* a socket in the bracket, for the lead that is there when the person is signed in to kelve */
  R(295, 63, 5, 8, K.steelD); R(296, 64, 3, 6, K.hull0); R(296, 60, 3, 2, K.hull0)
  const open = rs.open, shut = Math.round(28 * (1 - open))
  R(294, 78, 7, 28, K.skyL); R(294, 77, 7, 1, K.steelD); R(294, 106, 7, 1, K.steelD)
  if (shut > 0) { R(294, 78, 7, shut, K.steelD); for (let j = 1; j < shut - 1; j += 3) R(295, 78 + j, 5, 1, K.hull2); R(294, 78 + shut - 1, 7, 1, K.gold) }
}

/** What does move: the fan, the pods, the lead, the doorways, the lamps, the standard ones and the lift. */
export function drawLive(t: number, s: CardState, pops: Pop[]): void {
  const c = ctx(), hap = s.hap
  const a0 = t / 520
  for (let b = 0; b < 7; b++) for (let r = 5; r <= 21; r++) { const a = a0 + b * ((Math.PI * 2) / 7) + r * 0.035; R(29 + Math.cos(a) * r, 58 + Math.sin(a) * r, 2, 2, r > 19 ? K.hull3 : K.hull2) }
  disk(29, 58, 4, K.hull1); disk(29, 58, 2, K.hull0); P(29, 58, s.col[0])
  const band = [K.coral, K.gold, K.green, K.teal2, K.blue, K.rose]
  for (let i = 0; i < 46; i++) P(6 + i, 90, band[((i / 8 + t / 1400) | 0) % 6])
  /* someone at the window */
  R(8, 18, 5, 4, K.clone); R(8, 18, 5, 1, K.cloneD)
  if (!s.night && ((t / 200) | 0) % 21) { P(9, 19, K.ink); P(11, 19, K.ink) } else if (s.night) { P(9, 20, K.cloneD); P(11, 20, K.cloneD) }
  /* at night, a standard one in every pod */
  const asleep = !!hap?.pods, stir = asleep && s.stir && hap?.pass === 'stir', dream = asleep && s.stir && hap?.pass === 'dots'
  for (let i = 0; i < 18; i++) {
    const px = 59 + i * 13
    P(px + 5, 11, asleep ? K.teal2 : K.hull2)
    if (!asleep) continue
    c.save(); c.translate(0, 22 - FLOOR); drawAgent({ look: GREY_LOOK, clone: true, x: px, eyes: stir || s.jolt > t ? null : 'shut', gazeY: 1, hop: s.jolt > t ? s.jolt : 0 }, t); c.restore()
    if (!stir && i % 3 === 1) { if (Math.floor(t / 800) % 2) rows(px + 6, -5, ['###', '.#.', '###'], { '#': K.hull3 }); else rows(px + 5, -3, ['##', '##'], { '#': K.hull3 }) }
    if (dream) pops.push({ emote: '…', emoteUntil: t + 1, clone: true, _mid: px + 5, _top: 16, f: FLOOR })
  }
  /* signed in to kelve: a lead comes in from outside and seats in the bracket, and the lamp over it catches and holds */
  if (s.signed) {
    const e = t - (s.signedAt == null ? -1e9 : s.signedAt), o = e < 280 ? Math.round(Math.pow(1 - e / 280, 2) * 9) : 0, lit = e > 280 && flick(e - 280), x = 299 + o
    R(x, 64, 3, 6, K.steelL); R(x + 2, 63, 4, 8, K.hull1); R(x + 2, 63, 4, 1, K.hull2); R(x + 5, 64, 1, 6, K.hull0)
    R(x + 6, 66, 2, 2, K.gold); for (let y = 67; y < 130; y++) P(x + 8 + (y > 118 ? -1 : 0) + (y > 124 ? -1 : 0), y, y % 5 === 0 ? K.goldD : K.gold)
    R(296, 60, 3, 2, lit ? K.green : K.hull0); if (lit) { P(296, 60, K.greenL); glow(297, 61, 6, K.greenL, 0.05 + 0.03 * Math.sin(t / 500)) }
  }
  /* doorways: the lintel brightens as it goes through */
  const hero = s.hero
  if (hero) for (const x of [127, 222]) for (const f of [65, 109]) if (hero.fy === f && Math.abs(hero.x - (x + 1)) < 7) { R(x, f - 18, 3, 1, K.lamp); A(x - 1, f - 17, 5, 2, K.lamp, 0.35) }
  /* a lamp by the door of each room that is the app: lit when something new is waiting there */
  for (const id of APP_ROOMS) {
    const [x, y] = SHIP.lamp[id], at = s.lightAt[id], e = t - (at == null ? -1e9 : at), on = !!s.lights[id] && flick(e), pulse = 0.5 + 0.5 * Math.sin(t / 420)
    R(x, y, 3, 1, K.hull0); R(x, y + 1, 3, 2, on ? (pulse > 0.5 ? K.lamp : K.gold) : K.hull2)
    if (on) glow(x + 1, y + 2, 7, K.lamp, 0.035 + 0.035 * pulse)
  }
  /* the standard ones, about their identical business */
  if (hap?.gym) crowd('gym', hap.gym[0], hap.gym[1], t, s, pops)
  if (hap?.cafe) crowd('cafe', hap.cafe[0], hap.cafe[1], t, s, pops)
  /* the lift */
  const ly = Math.round(s.liftY)
  R(169, ly, 14, 2, K.gold); R(169, ly + 1, 14, 1, K.goldD); for (let i = 0; i < 14; i += 4) R(169 + i, ly, 2, 1, K.ink)
}

/** What is in front of everyone: lights out, what the standard ones mean, and a room lit by its outline. */
export function drawFront(t: number, s: CardState, pops: Pop[]): void {
  const c = ctx(), q = SHIP.rooms.quarters
  /* lights out: in its quarters when it is off, in the rooms with no job at night */
  const e = t - (s.offAt == null ? -1e9 : s.offAt)
  if (s.off && !(e < 140 && e > 70)) A(q.x, q.y, q.w, 40, '#0c0c1e', 0.5)
  if (s.night) for (const id of ['gym', 'cafe'] as const) { const r = SHIP.rooms[id]; A(r.x, r.y, r.w, 40, '#0b0b1d', 0.55) }
  for (const b of pops) { c.save(); c.translate(0, b.f - FLOOR); drawBubble(b, t, FLOOR - 39); c.restore() }
  if (s.hover && SHIP.rooms[s.hover]) {
    const r = SHIP.rooms[s.hover]
    c.globalAlpha = 0.9; R(r.x, r.y, r.w, 1, K.lamp); R(r.x, r.y + 39, r.w, 1, K.lamp); R(r.x, r.y, 1, 40, K.lamp); R(r.x + r.w - 1, r.y, 1, 40, K.lamp); c.globalAlpha = 1
  }
}
