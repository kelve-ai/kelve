// The workshop's verbs. One clip for each word a flow or a session uses
// (read, search, edit, run, think, ask, plan, hand, say, and the person
// speaking), built for whoever is doing it and how they have been shaped:
//
//   std      the standard one. No eases, no wind-up, no settle. Every move
//            takes a quarter of a second, in a straight line; its arms turn,
//            then telescope. It never looks at what it is doing.
//   own      yours, untrained: eased, a wind-up before and a settle after.
//   careful  yours, trained to be careful: slower, and with beats the others
//            don't have (it looks twice, reads before it touches).
//   quick    yours, trained to be quick: hurried, a hop instead of a reach,
//            things left a little crooked.
//
// Each verb is a wind-up, the action, and a settle, and the room answers
// it. A clip never draws: it only says where things are at what time.
//
// The prototype's verbs.js and the clips workshop.js adds, typed.

import { FLOOR } from '../agent'
import { PAL } from '../palette'
import { Clip, MANNER, type EaseName, type Manner, type Val, type WsState } from './clip'
import { FR } from './rig'
import { GEO } from './room'

/** How yours has been shaped, or the standard one. */
export type Way = 'own' | 'careful' | 'quick'

/** A step of a script: a verb, and what it needs. */
export interface Step {
  do: VerbName
  /** The standard one does it, not yours. */
  who?: 'std' | 'you'
  way?: Way
  /** A file on the shelf, by its place on the lowest row. */
  i?: number
  /** How many: files read, lines said, notes put up. */
  n?: number
  /** Which piece on the bench. */
  slot?: number
  /** `lamp`: the standard one's way with a red lamp, tape over it. */
  on?: 'lamp'
  lamp?: number
  /** A run's lamps, one a test: g green, r red. */
  lamps?: string
  quiet?: boolean
  long?: boolean
  to?: number | string
  cam?: number
  ms?: number
  at?: string
  silent?: boolean
  /** Channels set once the step is done. */
  sets?: WsState
  /** What kelve gave changes the next step of this kind (the player fills this in). */
  then?: { next: VerbName; way?: Way }
  told?: number
  /** The moment again, with the other one in it. */
  swap?: 'you' | 'std'
  from?: string
  mark?: string
  [k: string]: unknown
}

const DOWN = [90, 1] as const, S = 250
type Arm = readonly number[]
/* the arm that puts a hand on a point, from a shoulder */
const aim = (x0: number, tx: number, ty: number, up = 0, side = 1): Arm => {
  const sx = x0 + (side ? 10 : 0), dx = side ? tx - sx : sx - tx, dy = ty - (50 - up)
  return [(Math.atan2(dy, dx) * 180) / Math.PI, Math.hypot(dx, dy)]
}
/* the standard one's arm: it turns, then it telescopes */
const tele = (c: Clip, key: string, to: Arm) => c.a({ [key]: [to[0], 2] }, S).a({ [key]: to }, S)
const untele = (c: Clip, key: string, from: Arm) => c.a({ [key]: [from[0], 2] }, S).a({ [key]: DOWN }, S)
const nod = (c: Clip, n = 1) => {
  for (let i = 0; i < n; i++) c.a({ sqA: -1 }, c.d(80), 'out').a({ sqA: 0 }, c.d(110), 'back')
  return c
}
const hop = (c: Clip, h = 2) => c.a({ y: h, sqB: 1 }, c.d(90), 'out').a({ y: 0, sqB: 0, sqA: -1 }, c.d(80), 'in').a({ sqA: 0 }, c.d(110), 'back')
const pop = (c: Clip, em: string, extra?: Record<string, Val>) => c.also({ em, emk: 0, ...extra }).also({ emk: 1 }, 110, 'back', 1)
const unpop = (c: Clip) => c.also({ emk: 0 }, 80, 'in').also({ em: 'none', emn: 0, emt: 0, emc: 0 }, 0, 'snap', 84)
const no = (c: Clip) => c.a({ lean: -1 }, 70, 'out').a({ lean: 1 }, 90).a({ lean: -1 }, 90).a({ lean: 0 }, 80, 'back')
const num = (v: Val) => (typeof v === 'number' ? v : 0)

/** Walking somewhere: the eyes go first, then the body; it leans into it and settles at the end. */
export function go(c: Clip, x: number, cam?: number): Clip {
  const m = c.m, dist = Math.abs(x - c.x), dir = Math.sign(x - c.x)
  if (cam != null) c.tw('cam', cam, Math.max(380, (dist / m.walk) * 1000), 'io')
  if (dist < 1) return c
  const dur = (dist / m.walk) * 1000, steps = Math.max(1, Math.round(dur / m.step))
  c.x = x
  if (m.std) return c.a({ x, wk: steps }, steps * m.step, 'lin').a({ wk: 0 })
  c.a({ turn: dir * 2, gx: 0, gy: 0, lean: 0 }).w(FR * 2)
  if (m.quick) c.a({ lean: -dir, sqA: -1 }, 70, 'out').also(dir > 0 ? { aL: [15, 3] } : { aR: [15, 3] }, 80)
  c.also({ lean: dir * (m.quick ? 2 : 1), sqA: 0 }, 90, 'out')
  c.a({ x, wk: steps }, dur, 'walk').a({ wk: 0 })
  if (m.quick) {
    c.fx_('dust', { x: x + (dir > 0 ? 9 : 1), y: FLOOR - 1, dir })
    c.a({ lean: -dir, sqA: -1, aL: DOWN, aR: DOWN }, 70, 'out').a({ lean: 0, sqA: 0 }, 110, 'back')
  } else c.a({ lean: 0 }, m.careful ? 120 : 90, 'out')
  return c
}

type Verb = (c: Clip, step: Step) => Clip | void

/* ---------- think: it stops, and dots gather over its head ---------- */
const think: Verb = (c) => {
  const m = c.m, d = c.d
  c.tw('cam', c.x + 6, 340, 'io')
  if (m.std) {
    /* a loading spinner, twice round */
    c.a({ em: 'dots', emk: 1, emn: 0 })
    for (let r = 0; r < 2; r++) { for (let i = 1; i <= 3; i++) c.a({ emn: i }).w(S); c.a({ emn: 0 }).w(S) }
    return c.a({ em: 'none', emk: 0 }).mark('key').w(S)
  }
  c.a({ turn: 0, gx: -1, gy: -1 }).w(d(90))
  c.a({ lean: -1 }, d(140), 'out')
  pop(c, 'dots', { emn: 0, emc: 0 }); c.w(d(180))
  const pass = (n: number) => {
    for (let i = 1; i <= n; i++) {
      c.also({ emn: i }, 90, 'lin')
      if (!m.quick && i === 2) c.also({ fR: 1 }, 0, 0, 60).also({ fR: 0 }, 0, 0, 150).also({ fR: 1 }, 0, 0, 240).also({ fR: 0 }, 0, 0, 330)
      c.w(d(i < 3 ? 320 : 400))
    }
  }
  pass(3)
  if (m.careful) {
    /* and again, from the other side */
    c.a({ emn: 0, gx: 1, lean: 1, aR: [-70, 3] }, d(140)); c.a({ aR: [-55, 3] }, d(120)).a({ aR: [-70, 3] }, d(120))
    pass(3); c.a({ aR: DOWN }, d(120))
  }
  c.mark('key')
  c.a({ emc: 1, eyes: 'wide', gx: 0, gy: 0, lean: 0 })
  if (m.careful) nod(c); else hop(c, 2)
  c.a({ eyes: 'open' }).w(d(120)); unpop(c); return c.w(100)
}

/* ---------- the person speaks: the plate lights, and it goes to listen ---------- */
const lightUp = (c: Clip) => c.tw('holo', 1, 300, 'lin').fx_('ring', { x: GEO.holo, y: 51 })
const lightOut = (c: Clip) => c.tw('talk', 0).tw('holo', 0, 160, 'in').w(160)
const you: Verb = (c, step) => {
  const m = c.m
  lightUp(c); go(c, GEO.stand.talk, GEO.cam.talk)
  c.a({ turn: -2, gy: -1, gx: 0 })
  if (!m.std) c.a({ sqB: 1 }, c.d(120), 'back')
  c.w(Math.max(0, 340 - c.t))
  c.tw('talk', 1).mark('key'); c.w(520)
  if (!m.std) nod(c)
  c.w(step.long ? 900 : 420); c.tw('talk', 0)
  if (!m.std) { c.a({ sqB: 0 }, 100); nod(c, m.careful ? 2 : 1) } else c.w(S)
  return lightOut(c).a({ gy: 0 })
}

/* ---------- ask: a hand up, a question, and it waits to be answered ---------- */
const ask: Verb = (c) => {
  const m = c.m, d = c.d
  go(c, GEO.stand.talk, GEO.cam.talk); c.a({ turn: -2, gy: -1, gx: 0 }); lightUp(c)
  if (m.std) {
    tele(c, 'aL', [-90, 5]); c.a({ em: '?', emk: 1 }).mark('key').w(S * 3)
    c.tw('talk', 1).w(S * 3).tw('talk', 0); c.a({ em: 'none', emk: 0 }); untele(c, 'aL', [-90, 5])
    return lightOut(c)
  }
  c.a({ sqA: -1 }, d(70), 'out')
  c.a({ aL: [-78, 5], sqA: 0, sqB: 1 }, d(140), 'back'); pop(c, '?')
  c.a({ aL: [-58, 5] }, d(110)).a({ aL: [-96, 5] }, d(110)).mark('key').a({ aL: [-64, 5] }, d(110)).a({ aL: [-84, 5] }, d(110))
  c.w(d(m.careful ? 320 : 160))
  unpop(c); c.a({ aL: [-70, 3], sqB: 0 }, d(120))
  c.tw('nod', 1).w(130).tw('nod', 0).w(90); c.tw('talk', 1)
  if (m.quick) { c.w(300); nod(c); c.a({ aL: DOWN, turn: 2, lean: 1 }, 90); c.w(160); c.a({ lean: 0 }, 80); return lightOut(c) }
  c.w(360); if (m.careful) nod(c); c.w(360); c.tw('talk', 0)
  nod(c, m.careful ? 2 : 1); c.a({ aL: DOWN }, d(130))
  return lightOut(c).a({ gy: 0 })
}

/* ---------- say: it turns to the person, reports, and points at the work ---------- */
const say: Verb = (c, step) => {
  const m = c.m, d = c.d, n = step.n || (m.quick ? 1 : m.careful ? 3 : 2)
  go(c, GEO.stand.talk, GEO.cam.talk); c.a({ turn: -2, gy: -1, gx: 0 }); lightUp(c)
  if (m.std) { c.w(S * 2).a({ em: '✓', emk: 1 }).mark('key').w(S * 4).tw('nod', 1).w(S).tw('nod', 0).a({ em: 'none', emk: 0 }).w(S); return lightOut(c) }
  c.w(d(160)); c.a({ sqB: 1 }, d(110), 'back')
  pop(c, 'lines', { emn: 0, emt: 0, emd: -1 }); c.w(140)
  for (let i = 0; i < n; i++) {
    c.a({ emn: i + 1, lean: -1 }, d(90), 'out').a({ lean: 0 }, d(90))
    if (i === n - 1) c.a({ aR: [-12, 5] }, d(130), 'back').mark('key'); else c.w(d(130))
    if (m.careful) c.a({ emt: i + 1 })
    c.w(d(m.careful ? 200 : 170))
  }
  c.tw('nod', 1).w(130).tw('nod', 0).w(110).tw('nod', 1).w(130).tw('nod', 0)
  if (m.quick) c.a({ aL: [-60, 4], aR: DOWN }, 80, 'back').w(160).a({ aL: DOWN }, 80)
  c.a({ aR: DOWN, sqB: 0 }, d(140)); unpop(c); c.w(90)
  return lightOut(c).a({ gy: 0 })
}

/* ---------- read: a file comes off the shelf, is read, and goes back ---------- */
const read: Verb = (c, step) => {
  const m = c.m, d = c.d, i = step.i != null ? step.i : Math.round(num(c.st.fi)), fx = GEO.spine(i), x0 = fx - 11, n = Math.min(3, step.n || 1)
  go(c, x0, fx - 2)
  c.tw('fi', i).tw('glint', -1).tw('skew', 0)
  const up = aim(x0, fx + 1, 44, 1), hold = [-25, 3]
  const lines = (from: number, to: number, ms: number) => { for (let l = from; l < to; l++) { c.tw('rp', l + 1, ms, 'lin'); c.a({ gx: 1 }, ms, 'lin').a({ gx: 0 }) } }
  if (m.std) {
    /* the arm turns, extends, withdraws; four lines at four to the second; it never looks down */
    tele(c, 'aR', aim(x0, fx + 1, 44))
    c.tw('file', 1, S, 'lin').w(S); c.a({ hold: 'file', aR: [-70, 2] }, S).a({ aR: hold }, S).a({ hold: 'open' }).tw('rp', 0)
    for (let l = 0; l < 4; l++) { c.w(S); c.tw('rp', l + 1); if (l === 1) c.mark('key') }
    c.w(S); c.a({ hold: 'file' }).a({ aR: [-70, 2] }, S).a({ aR: aim(x0, fx + 1, 44) }, S)
    c.a({ hold: 'none' }).tw('file', 0, S, 'lin').w(S); return untele(c, 'aR', aim(x0, fx + 1, 44))
  }
  c.a({ turn: 2, gx: 0, gy: -1 }).w(d(100))
  if (m.careful) {
    /* a finger along the spines, to be sure it is the one */
    c.a({ aR: aim(x0, fx - 3, 44, 1), sqB: 1 }, d(170), 'out').w(d(140)).a({ aR: up }, d(110)).w(d(140)).a({ aR: aim(x0, fx + 5, 44, 1) }, d(110)).w(d(140)).a({ aR: up }, d(110)).w(d(120))
  } else if (m.quick) {
    /* a hop, and it is off the shelf */
    c.a({ sqA: -1 }, 60, 'out').a({ y: 4, sqA: 0, sqB: 1, aR: aim(x0, fx + 1, 44, 5) }, 90, 'out')
  } else c.a({ aR: up, sqB: 1 }, d(170), 'out').w(d(70))
  const idx = [i, i + 1, i - 1].slice(0, n)
  let last = up
  for (let k = 0; k < n; k++) {
    const fk = idx[k], upk = (last = aim(x0, GEO.spine(fk) + 1, 44, 1))
    if (k) { c.tw('fi', fk); c.a({ aR: upk, sqB: 1, gy: -1 }, d(120), 'out').w(d(50)) }
    /* it tips out, and the weight arrives */
    c.tw('file', 1, d(110), 'in'); c.a({ aR: [upk[0] + 14, 4] }, d(110), 'in')
    c.a({ hold: 'file', y: 0, sqB: 0, sqA: -1, aR: [-8, 3], gy: 0 }, d(100), 'out').a({ sqA: 0, aR: hold }, d(130), 'back')
    c.a({ hold: 'open', hf: 0 }).tw('rp', 0); c.w(d(90))
    if (m.quick) {
      /* riffled, not read */
      c.tw('rp', 4, 230, 'lin'); c.a({ gx: 1 }, 110, 'lin').a({ hf: 1 }).w(42).a({ hf: 2 }).w(42).a({ hf: 0, gx: 0 }).mark('key').w(60)
    } else if (k) {
      lines(0, 4, d(150))
    } else {
      lines(0, 2, d(230)); c.mark('key')
      c.a({ hf: 1 }).w(60).a({ hf: 2 }).w(60).a({ hf: 0 })
      lines(2, 4, d(230))
      if (m.careful) { c.w(d(120)); c.tw('rp', 2).a({ hf: 2 }).w(60).a({ hf: 0 }); lines(2, 4, d(260)) }
      c.a({ eyes: 'wide' }).w(d(130)).a({ eyes: 'open' }); nod(c)
    }
    c.a({ hold: 'file' }).w(d(60))
    if (m.quick && k === n - 1) {
      /* thrown back; it lands a little out of true */
      c.a({ aR: [-70, 4], lean: -1 }, 80, 'out'); c.a({ hold: 'none', turn: -2, lean: 0 }).fx_('toss', { item: 'file', x: x0 + 12, y: 45, x1: GEO.spine(fk), y1: 44, h: 3, n: 4 })
      c.tw('file', 0, 0, 'snap', 4 * FR).tw('skew', 1, 0, 'snap', 4 * FR); c.a({ aR: DOWN }, 110); c.w(120)
      return c.a({ turn: 0 })
    }
    c.a({ aR: upk, sqB: 1, gy: -1 }, d(150), 'out'); c.a({ hold: 'none' }).tw('file', 0, d(100), 'out').w(d(110))
  }
  if (m.careful) c.a({ aR: [last[0], last[1] + 1] }, 70).a({ aR: last }, 90).w(d(160))
  return c.a({ aR: DOWN, sqB: 0, gy: 0 }, d(150)).a({ turn: 0 }).w(60)
}

/* ---------- search: the lights go down, and a torch goes along the shelves ---------- */
const search: Verb = (c, step) => {
  const m = c.m, d = c.d, i = step.i != null ? step.i : 5, tx = GEO.spine(i) + 1, x1 = tx - 16, x0 = 27, by = 39
  go(c, x0, 58)
  c.tw('glint', -1).tw('fi', i)
  const beam = (x: number, ms: number, e?: 'lin' | 'io' | 'out', y = by) => c.tw('bx', x + 16, ms, e).tw('by', y, ms, e)
  if (m.std) {
    /* spine by spine, eight to the second */
    tele(c, 'aR', [-40, 4]); c.a({ hold: 'torch' }).tw('dark', 1, S, 'lin').w(S); c.tw('bx', GEO.spine(0) + 1).tw('by', by).tw('br', 6)
    for (let s = 0; s <= i; s++) { c.tw('bx', GEO.spine(s) + 1); c.a({ x: GEO.spine(s) + 1 - 16, wk: s + 1 }, 125, 'lin') }
    c.a({ wk: 0 }).tw('glint', 18 + i).mark('key').w(S * 2)
    c.tw('br', 0).tw('dark', 0, S, 'lin').a({ hold: 'none' }).w(S); c.x = tx - 16; return untele(c, 'aR', [-40, 4])
  }
  c.a({ turn: 2, gx: 0, gy: -1 }); c.a({ aR: [140, 2] }, d(70), 'in').a({ hold: 'torch', aR: [-40, 4] }, d(130), 'back')
  c.tw('dark', 1, 220, 'out').w(150); beam(x0, 0); c.tw('br', 7, 90, 'back').w(120)
  const over = x1 + (m.quick ? 9 : 5)
  const walk = (to: number, ms: number, e: 'lin' | 'io' | 'out' = 'lin', y = by) => { const st = Math.max(1, Math.round(Math.abs(to - c.x) / 5)); beam(to, ms, e, y); c.a({ x: to, wk: st }, ms, e).a({ wk: 0 }); c.x = to }
  if (m.careful) {
    /* the row above first, then this one; it stops at one that is nearly it */
    c.tw('by', 30, d(150)).w(d(150)); walk(x1 + 6, d(1100), 'lin', 30); c.w(d(120)); c.a({ turn: -2 }); c.tw('by', by, d(150)).w(d(150))
    walk(x1 - 8, d(520)); c.a({ lean: -1 }, d(90)).w(d(220)).a({ gx: -1 }).w(90).a({ gx: 1 }).w(90).a({ gx: 0, lean: 0 }).w(d(90)); c.a({ turn: 2 })
    walk(x1, d(340), 'out')
  } else {
    c.a({ lean: 1 }, 80); walk(over, d(m.quick ? 520 : 900), m.quick ? 'io' : 'lin')
    /* past it; a double take; back */
    c.a({ eyes: 'wide', lean: -1 }).w(d(170)); c.a({ turn: -2 }); walk(x1, d(200), 'out'); c.a({ turn: 2, lean: 0, eyes: 'open' })
  }
  c.tw('glint', 18 + i).fx_('star', { x: tx, y: 34 }).mark('key'); c.tw('br', 8, 60).tw('br', 7, 120, 'out', 60)
  if (m.careful) nod(c); else hop(c, 2)
  c.w(d(260))
  c.tw('br', 0, 60, 'in').tw('dark', 0, 220, 'in', 40); c.a({ aR: [140, 2] }, d(110), 'in').a({ hold: 'none', aR: DOWN, gy: 0 }, d(90))
  return c.w(180).a({ turn: 0 })
}

/* ---------- edit: the tool comes out, the old piece is knocked loose, a new one goes in ---------- */
const edit: Verb = (c, step) => {
  const m = c.m, d = c.d
  if (step.on === 'lamp') return tape(c, step)
  const j = step.slot != null ? step.slot : 1, px = GEO.piece[j], x0 = px - 14, P = 'p' + j
  go(c, x0, GEO.cam.edit)
  c.tw('pj', j).tw('py', 0)
  const hit = aim(x0, px - 1, 45), s = (big?: number) => { c.fx_('spark', { x: px + 1, y: 45, s: big ? 2 : m.careful ? 0 : 1 }); c.tw('bsh', 1).tw('bsh', 0, 0, 'snap', 2 * FR) }
  const fly = (h: number, n: number) => { c.tw(P, 'gone').fx_('toss', { item: 'old', spin: 1, x: px + 1, y: 44, x1: GEO.bin + 1, y1: 49, h, n }); c.tw('bin', 1, 0, 'snap', n * FR) }
  if (m.std) {
    /* four blows, four to the second; out, across, down; in */
    c.a({ aR: [140, 2] }, S).a({ hold: 'tool', hf: 0, aR: [-90, 5] }, S)
    for (let k = 0; k < 4; k++) { c.a({ aR: hit, hf: 1 }, 125); s(); c.tw('py', Math.min(2, k + 1)); if (k === 1) c.mark('key'); c.a({ aR: [-90, 5], hf: 0 }, 125) }
    c.a({ hold: 'none', aR: [0, 2] }, S); c.tw(P, 'gone').fx_('toss', { item: 'old', x: px + 1, y: 44, x1: px + 1, y1: 38, h: 0, n: 6 }).w(S)
    c.fx_('toss', { item: 'old', x: px + 1, y: 38, x1: GEO.bin + 1, y1: 38, h: 0, n: 6 }).w(S).fx_('toss', { item: 'old', x: GEO.bin + 1, y: 38, x1: GEO.bin + 1, y1: 49, h: 0, n: 6 }).w(S).tw('bin', 1)
    c.a({ aR: [140, 2] }, S).a({ hold: 'piece', aR: aim(x0, px + 1, 41) }, S).a({ aR: aim(x0, px + 1, 45) }, S)
    c.a({ hold: 'none' }).tw(P, 'new').tw('py', 0); return c.a({ aR: [0, 2] }, S).a({ aR: DOWN }, S)
  }
  c.a({ turn: 2, gx: 0, gy: 0 }); c.a({ lean: 1 }, d(100), 'out')
  if (m.careful) {
    /* it reads the part before it touches it: close, then a finger to see how it sits */
    c.a({ lean: 2, eyes: 'half' }, d(120)).w(d(380)); c.a({ aR: aim(x0, px + 1, 45) }, d(150), 'out')
    c.tw('py', 1, 60).tw('py', 0, 60, 'in', 100).tw('py', 1, 60, 'out', 220).tw('py', 0, 60, 'in', 320); c.w(d(380))
    c.a({ eyes: 'open', lean: 1 }); nod(c); c.a({ aR: DOWN }, d(110))
  }
  /* the tool, from behind its back */
  c.a({ aR: [140, 2] }, d(70), 'in')
  if (m.quick) {
    /* one blow does it */
    c.a({ hold: 'tool', hf: 1, aR: [-60, 4] }, 50).a({ hf: 2 }, 42).a({ hf: 0, aR: [-125, 6], lean: -2 }, 90, 'out').w(60)
    c.fx_('swish', { x: px - 5, y: 39, x1: px + 1, y1: 43, bow: 3 }, 14)
    c.a({ aR: hit, hf: 1, lean: 2, sqA: -1 }, 55, 'in'); s(1); c.tw('bsh', 2).tw('bsh', 0, 0, 'snap', 3 * FR); fly(13, 10); c.mark('key')
    c.a({ aR: [-80, 5], hf: 0, lean: 0, sqA: 0 }, 110, 'back')
    c.a({ aR: [140, 2] }, 60, 'in').a({ hold: 'piece', aR: aim(x0, px + 1, 41) }, 80, 'out')
    c.a({ aR: aim(x0, px + 1, 45), lean: 1 }, 55, 'in').a({ hold: 'none' }).tw(P, 'new').tw('py', 0).tw('bsh', 1).tw('bsh', 0, 0, 'snap', 2 * FR).fx_('star', { x: px + 1, y: 44, col: '#b6f0e6' })
    c.a({ aR: DOWN, turn: -2, lean: 0 }, 110); return c.w(240).a({ turn: 0 })
  }
  c.a({ hold: 'tool', hf: 0, aR: [-100, 5], lean: -1 }, d(140), 'out')
  const blows = 3, back = m.careful ? [-82, 5] : [-100, 5]
  for (let k = 0; k < blows; k++) {
    if (!m.careful) c.fx_('swish', { x: px - 3, y: 40, x1: px + 1, y1: 43 }, d(60) - FR)
    c.a({ aR: hit, hf: 1, lean: 1 }, d(60), 'in'); s()
    if (k < blows - 1 || m.careful) { c.tw('py', Math.min(2, k + 1)); if (k === 1) c.mark('key'); c.a({ aR: back, hf: 0, lean: m.careful ? 1 : -1 }, d(k ? 110 : 150), 'out'); c.w(d(k ? 30 : 110)) }
    else { fly(7, 8); c.a({ aR: [-80, 5], hf: 0, lean: 0 }, d(120), 'back'); c.a({ gy: -1 }).w(d(170)).a({ gy: 0 }) }
  }
  c.a({ aR: [140, 2] }, d(80), 'in')
  if (m.careful) {
    /* lifted out, looked at, set aside; not knocked across the room */
    c.a({ hold: 'none', aR: aim(x0, px + 1, 44) }, d(140), 'out'); c.tw(P, 'gone'); c.a({ hold: 'old', aR: [-35, 4] }, d(150), 'out').w(d(240))
    c.a({ aR: [-60, 4] }, d(80)); c.a({ hold: 'none' }).fx_('toss', { item: 'old', x: x0 + 13, y: 45, x1: GEO.bin + 1, y1: 49, h: 4, n: 9 }).tw('bin', 1, 0, 'snap', 9 * FR); c.a({ aR: [140, 2] }, d(140))
  }
  /* the new one: held over the place, then down */
  c.a({ hold: 'piece', aR: aim(x0, px + 1, 41) }, d(140), 'out').w(d(m.careful ? 200 : 60))
  c.a({ aR: aim(x0, px + 1, 45) }, d(m.careful ? 220 : 90), m.careful ? 'io' : 'in')
  c.a({ hold: 'none' }).tw(P, 'new').tw('py', 1).tw('py', 0, 120, 'back').fx_('star', { x: px + 1, y: 44, col: '#b6f0e6' })
  c.a({ aR: aim(x0, px + 1, 44) }, 60).a({ aR: aim(x0, px + 1, 45) }, 60); c.tw('bsh', 1).tw('bsh', 0, 0, 'snap', 2 * FR)
  c.a({ aR: DOWN, lean: -1 }, d(150), 'out')
  if (m.careful) { c.a({ lean: 2, eyes: 'half' }, d(140)).w(d(300)).a({ lean: 0, eyes: 'open' }, d(120)); nod(c) }
  else { c.a({ eyes: 'glad' }).w(d(300)).a({ eyes: 'open', lean: 0 }, d(100)) }
  return c.a({ turn: 0 }).w(60)
}

/* the standard one's way with a red lamp: tape over it */
const tape: Verb = (c, step) => {
  const i = step.lamp != null ? step.lamp : 3, lx = GEO.lamp(i), x0 = lx - 11, to = aim(x0, lx + 1, 19)
  go(c, x0, GEO.cam.run)
  c.a({ aR: [140, 2] }, S).a({ hold: 'tape', aR: [to[0], 2] }, S).a({ aR: to }, S * 2).mark('key')
  c.a({ hold: 'none' }).tw('lamp' + i, 'x').w(S)
  return c.a({ aR: [to[0], 2] }, S * 2).a({ aR: DOWN }, S)
}

/* ---------- run: the lever, the machine turning over, and the lamps ---------- */
const run: Verb = (c, step) => {
  const m = c.m, d = c.d, x0 = GEO.stand.run - (c.m.std ? 6 : 0), lamps = step.lamps || 'ggggg', nl = lamps.length, bad = lamps.indexOf('r'), quiet = !!step.quiet
  go(c, x0, GEO.cam.run)
  for (let i = 0; i < 5; i++) if (c.st['lamp' + i] !== 'x') c.tw('lamp' + i, '-')
  c.tw('prog', 0).tw('run', 0)
  const knob = aim(x0, 161, 44, 1), back = x0 - 4
  if (m.std) {
    tele(c, 'aR', aim(x0, 161, 44)); c.a({ grip: 1 }); c.tw('lever', 1, S, 'lin').w(S).mark('pull'); c.a({ grip: 0, aR: aim(x0, 155, 47) })
    c.a({ aR: [90, 2] }, S).a({ aR: DOWN }, S)
  } else if (m.quick) {
    /* a hop, and it is slapped down on the way back to the floor */
    c.a({ turn: 2, gx: 0, gy: -1 }); c.a({ sqA: -1 }, 55, 'out').a({ y: 4, sqA: 0, sqB: 1, aR: aim(x0, 161, 44, 5) }, 85, 'out'); c.a({ grip: 1 })
    c.tw('lever', 1.1, 70, 'in'); c.a({ y: 0, x: back, sqB: 0, sqA: -1, lean: -1 }, 70, 'in').mark('pull'); c.x = back; c.tw('lever', 1, 200, 'spring')
    c.fx_('dust', { x: back + 1, y: FLOOR - 1, dir: -1 })
    c.a({ grip: 0, aR: DOWN, sqA: 0, lean: 0, turn: -2, gy: 0 }, 110, 'back')
    /* it has already turned away; a foot goes while the machine takes its time */
    c.w(200)
    for (let k = 0; k < 7; k++) { c.a({ fL: 1 }).w(84).a({ fL: 0 }).w(k === 3 ? 330 : 126); if (k === 3) c.also({ turn: 2, gy: -1 }, 0, 0, -300).also({ turn: -2, gy: 0 }, 0, 0, -60) }
  } else {
    c.a({ turn: 2, gx: 0, gy: -1 }).w(d(90))
    if (m.careful) {
      /* it looks twice: the lamps, the bench behind it, the lever; a hand on it; the lamps again */
      c.w(d(240)); c.a({ turn: -2, gy: 0 }).w(d(300)); c.a({ turn: 2 }).w(d(120))
      c.a({ aR: knob, sqB: 1 }, d(190), 'out'); c.a({ grip: 1 }); c.a({ gy: -1 }).w(d(260)).a({ gy: 0 }).w(d(100))
    } else { c.a({ aR: knob, sqB: 1 }, d(150), 'out'); c.a({ grip: 1 }) }
    /* a hair the wrong way, then all its weight, backwards */
    c.tw('lever', -0.16, d(90), 'out'); c.a({ lean: 1 }, d(90), 'out')
    const pd = d(m.careful ? 210 : 120)
    c.tw('lever', 1.08, pd, 'in'); c.a({ x: back, lean: -1, sqB: 0, sqA: -1 }, pd, 'in').mark('pull'); c.x = back
    c.tw('lever', 1, 220, 'spring'); c.w(d(110))
    c.a({ grip: 0, aR: DOWN, lean: 0, sqA: 0, gy: -1 }, d(160), 'back')
    if (m.careful) { c.a({ x: back - 4, wk: 1 }, d(140)).a({ wk: 0 }); c.x = back - 4 }
  }
  /* the machine keeps its own time, whoever pulled the lever */
  const T0 = c.marks.pull, me = c.t, at = (t: number) => { c.t = T0 + t; return c }
  at(0); c.tw('shake', 1).tw('shake', 0, 0, 'snap', 90).tw('run', 1)
  if (quiet) { at(200).tw('lamp2', 'f'); at(420).tw('lamp2', 'g').mark('key').mark('tail'); at(900).tw('lever', 0, 420, 'spring').tw('run', 0).tw('lamp2', '-', 0, 'snap', 500); c.t = Math.max(me, T0 + 1400); return c.a({ gy: 0, turn: 0 }) }
  /* it turns over heavily, rocks back, coughs, and catches */
  at(40).tw('fly', 0.3, 260, 'out').tw('fly', 0.2, 130, 'io', 260).fx_('puff', { x: 186, y: 30 }, 300)
  at(430).tw('fly', 1.5, 420, 'in').tw('shake', 1, 0, 'snap', 200)
  const each = 250, start = 880, endT = start + each * nl + 120, turns = 1.5 + ((endT - 850) / 1000) * 5.2
  at(850).tw('fly', turns, endT - 850, 'lin')
  for (let t = 760; t < endT; t += 340) at(t).fx_('puff', { x: 186, y: 30 })
  for (let i = 0; i < nl; i++) {
    if (c.st['lamp' + i] === 'x') { at(start + i * each).tw('prog', i + 1, each, 'lin'); continue }
    const r = lamps[i] === 'r'
    at(start + i * each).tw('lamp' + i, r ? 'F' : 'f').tw('prog', i + (r ? 0.6 : 1), each, 'lin')
    at(start + i * each + (r ? 420 : 190)).tw('lamp' + i, r ? 'r' : 'g')
    if (r) { at(start + i * each + 60).tw('shake', 2).tw('shake', 1, 0, 'snap', 300).fx_('smoke', { x: 186, y: 30 }, 80).tw('run', 2); at(start + i * each + 420).mark('tail') }
    if (i === 2) c.mark('key')
    if (m.careful && !r) { c.t = start + T0 + i * each + 200; c.also({ sqA: -1 }, 70, 'out').also({ sqA: 0 }, 100, 'back', 80) }
  }
  at(endT)
  if (bad < 0) {
    /* it winds down, and the lever comes back up */
    c.mark('tail'); for (let i = 0; i < nl; i++) if (c.st['lamp' + i] !== 'x') c.tw('lamp' + i, 'f', 0, 'snap', 60).tw('lamp' + i, 'g', 0, 'snap', 190)
    c.tw('fly', turns + 0.9, 620, 'out').tw('shake', 0).tw('run', 0, 0, 'snap', 500).fx_('puff', { x: 186, y: 30 }, 420); c.tw('lever', 0, 460, 'spring', 300)
    if (!m.std) { c.t = Math.max(c.t, me); c.a({ eyes: 'glad', turn: 2, gy: -1 }); hop(c, m.careful ? 1 : 3); c.w(260); c.a({ eyes: 'open', gy: 0 }) }
    c.t = Math.max(c.t, T0 + endT + 800)
  } else {
    /* it shudders to a stop */
    c.tw('shake', 3).tw('shake', 2, 0, 'snap', 130).tw('shake', 1, 0, 'snap', 260).tw('shake', 0, 0, 'snap', 400)
    c.tw('fly', turns + 0.16, 180, 'out').tw('fly', turns + 0.06, 220, 'io', 180).fx_('smoke', { x: 186, y: 30 }, 60).fx_('smoke', { x: 176, y: 36, n: 10 }, 200)
    c.tw('lever', 0, 460, 'spring', 240).tw('prog', bad + 0.6)
    if (!m.std) {
      c.t = Math.max(T0 + start + bad * each + 430, me)
      c.a({ eyes: 'wide', turn: 2, gy: -1, y: 2, sqB: 1 }, 70, 'out').a({ y: 0, sqB: 0, sqA: -1 }, 70, 'in').a({ sqA: 0 }, 120, 'back')
      pop(c, '!'); c.w(520); unpop(c); c.a({ eyes: 'open' })
    }
    c.t = Math.max(c.t, T0 + endT + 760)
  }
  c.marks.key = c.marks.tail + 120
  return c.a({ gy: 0, turn: 0 })
}
/* anything else an agent calls: the lever alone, and one lamp */
const call: Verb = (c, step) => run(c, { ...step, quiet: true })

/* ---------- plan: notes go up on the board ---------- */
const plan: Verb = (c, step) => {
  const m = c.m, d = c.d, n = Math.min(3, step.n || 2), n0 = Math.min(6 - n, Math.round(num(c.st.notes)))
  go(c, GEO.stand.plan + (n0 >> 1) * 5, GEO.cam.plan)
  if (!m.std) c.a({ turn: 2, gx: 0, gy: -1 })
  for (let k = 0; k < n; k++) {
    const i = n0 + k, [sx, sy] = GEO.slot(i), x0 = GEO.stand.plan + (i >> 1) * 5, high = i % 2 === 0
    if (x0 !== c.x) { c.a({ x: x0, wk: 1 }, m.std ? S : d(120), 'lin').a({ wk: 0 }); c.x = x0 }
    const pin = () => { c.a({ hold: 'none' }).tw('notes', i + 1).tw('flut', 1).tw('flut', 0, 0, 'snap', 300); if (k === 0) c.mark('key') }
    if (m.std) { c.a({ aR: [140, 2] }, S).a({ hold: 'note', aR: [aim(x0, sx, sy)[0], 2] }, S).a({ aR: aim(x0, sx, sy) }, S); pin(); c.a({ aR: [aim(x0, sx, sy)[0], 2] }, S).a({ aR: DOWN }, S); continue }
    c.a({ aR: [140, 2] }, d(70), 'in')
    if (m.quick) {
      /* dealt like cards; they land as they land */
      c.a({ hold: 'note', aR: [-10, 4], lean: -1 }, 70, 'out').a({ aR: [-50, 5], lean: 1 }, 50, 'in')
      c.a({ hold: 'none' }).fx_('toss', { item: 'note', spin: 1, x: x0 + 14, y: 45, x1: sx, y1: sy, h: 2, n: 3 })
      c.skew = c.skew | (1 << i)
      c.tw('notes', i + 1, 0, 'snap', 3 * FR).tw('nskew', Math.round(num(c.st.nskew)) | c.skew, 0, 'snap', 3 * FR).tw('flut', 1, 0, 'snap', 3 * FR).tw('flut', 0, 0, 'snap', 400)
      if (k === 0) c.mark('key')
      c.a({ aR: DOWN, lean: 0 }, 80); c.w(40); continue
    }
    c.a({ hold: 'note', aR: [-25, 3] }, d(100), 'out')
    if (high) {
      /* a crouch, a hop, and it is slapped on at the top of the hop */
      c.a({ sqA: -1, aR: [10, 3], lean: -1 }, d(110), 'out')
      c.a({ y: 6, sqA: 0, sqB: 1, lean: 0, aR: aim(x0, sx, sy, 7) }, d(130), 'out')
      if (m.careful) c.w(40)
      pin(); c.fx_('star', { x: sx + 1, y: sy, n: 3 })
      c.a({ y: 0, sqB: 0, aR: [25, 3] }, d(120), 'in').a({ sqA: -1 }, 60, 'out').a({ sqA: 0, aR: DOWN }, d(120), 'back')
    } else {
      if (m.careful) c.a({ sqB: 1, aR: aim(x0, sx + 1, sy - 1, 1) }, d(160), 'out').w(d(200)).a({ aR: aim(x0, sx, sy, 1) }, d(120))
      else c.a({ sqB: 1, aR: aim(x0, sx, sy, 1) }, d(140), 'back')
      pin(); c.a({ aR: aim(x0, sx + 1, sy, 1) }, 60).w(d(60)); c.a({ sqB: 0, aR: DOWN }, d(140))
    }
    c.w(d(m.careful ? 200 : 90))
  }
  if (m.std) return c.w(S)
  if (m.quick) return c.a({ turn: 0, gy: 0 }).w(200)
  c.a({ x: c.x - 3, wk: 1, lean: -1 }, d(130)).a({ wk: 0 }); c.x -= 3; c.w(d(280))
  if (m.careful) c.a({ gx: -1 }).w(d(160)).a({ gx: 0 }).w(d(120))
  nod(c)
  return c.a({ lean: 0, turn: 0, gy: 0 }, d(100))
}

/* ---------- hand: a parcel to the helper, who goes off with it and comes back ---------- */
const hand: Verb = (c) => {
  const m = c.m, d = c.d, x0 = GEO.stand.hand, std = m.std, e = std ? 'lin' : 'out'
  const h = (pose: Record<string, Val>, dur = 0, ease?: EaseName, offs = 0) => c.also(pose, dur, std ? 'lin' : ease, offs, 'help')
  go(c, x0, GEO.cam.hand)
  h({ on: 0, grey: std ? 1 : 0, hold: 'none', aL: DOWN, aR: DOWN, turn: 0, gy: 0 })
  if (!std) c.a({ turn: -2, gx: 0, gy: 1 })
  c.a({ aL: [140, 2] }, std ? S : d(70), 'in').a({ hold: 'parcel', hh: 'L', aL: [35, 4] }, std ? S : d(130), 'back')
  const out = () => { c.tw('hatch', 1, 200, e); h({ on: 1, in: 1, x: 10, turn: 1, gy: -1 }); c.w(200); h({ in: 0 }); h({ x: 16, wk: 2 }, 190, 'lin'); c.w(190); h({ wk: 0 }) }
  const inn = () => { h({ turn: -1, gy: 0 }); c.w(60); h({ x: 10, wk: 2 }, 170, 'lin'); c.w(170); h({ wk: 0, in: 1 }); c.tw('hatch', 0, 150, 'in').w(150); h({ on: 0 }) }
  out()
  if (m.careful) c.a({ gy: 0, aL: [-10, 3] }, d(120)).w(d(260)).a({ gy: 1 })
  /* down to it */
  if (m.quick) {
    c.a({ aL: [-30, 4] }, 60, 'in'); c.a({ hold: 'none' }).fx_('toss', { item: 'parcel', x: x0 - 3, y: 46, x1: 19, y1: 46, h: 3, n: 4 }); c.w(4 * FR)
    h({ hold: 'parcel', hh: 'T', aL: [-90, 2], aR: [-90, 2], sqA: -1, x: 15 }, 0); c.mark('key'); h({ sqA: 0, x: 16 }, 120, 'back', 80); c.a({ aL: DOWN }, 100)
  } else {
    c.a({ aL: aim(x0, 21, 47, 0, 0), lean: std ? 0 : -1, sqA: std ? 0 : -1 }, std ? S : d(150), 'out').mark('key')
    c.a({ hold: 'none' }); h({ hold: 'parcel', hh: 'T', aL: [-90, 2], aR: [-90, 2], sqA: std ? 0 : -1 }); h({ sqA: 0 }, 110, 'back', 60)
    c.a({ aL: DOWN, lean: 0, sqA: 0 }, std ? S : d(150), 'back')
  }
  c.w(std ? S : d(100)); inn(); c.tw('busy', 1)
  /* it waits */
  if (std) c.w(S * 4)
  else if (m.careful) c.a({ gy: 0 }).w(d(900))
  else { c.a({ turn: 0, gy: 0 }); for (let k = 0; k < (m.quick ? 5 : 3); k++) c.a({ fR: 1 }).w(m.quick ? 80 : 130).a({ fR: 0 }).w(m.quick ? 80 : 150); c.a({ gx: -1 }).w(d(200)); c.a({ turn: -2, gx: 0, gy: 1 }) }
  c.tw('busy', 0); h({ hold: 'report', hh: 'T', aL: [-90, 2], aR: [-90, 2] }); out()
  /* and takes what comes back */
  c.a({ aL: aim(x0, 21, 45, 0, 0), lean: std ? 0 : -1, sqA: std ? 0 : -1 }, std ? S : d(150), 'out')
  h({ hold: 'none', aL: DOWN, aR: DOWN }); c.a({ hold: 'report', hh: 'L' })
  c.a({ aL: [-20, 3], lean: 0, sqA: 0, gy: 0 }, std ? S : d(150), 'back')
  if (!std && !m.quick) {
    /* a pat on the head */
    c.also({ aR: DOWN }); c.w(d(120)); h({ eyes: 'shut' }); h({ sqA: -1 }, 80, 'out'); h({ sqA: 0 }, 110, 'back', 90); h({ eyes: 'open' }, 0, undefined, 260); c.w(d(240))
  }
  inn()
  if (m.careful) { c.a({ aL: [-35, 3] }, d(100)).w(d(420)); nod(c) } else c.w(std ? S : d(260))
  return c.a({ aL: [140, 2] }, std ? S : d(110), 'in').a({ hold: 'none', aL: DOWN, hh: 'R', turn: 0 }, std ? S : d(100))
}

/* ---------- what kelve gives it: a slip comes down, it reads it, and carries it into what it does next ---------- */
const kelve: Verb = (c) => {
  const d = c.d, x0 = c.x, t0 = c.t, n = 24, land = t0 + n * FR
  c.tw('cam', c.x + 8, 340, 'io')
  c.fx_('leaf', { item: 'slip', x: x0 + 12, y: 6, y1: 44, n })
  c.w(260); c.a({ turn: 1, gx: 0, gy: -1, eyes: 'wide' }); c.a({ sqB: 1 }, 110, 'back'); c.w(140).a({ eyes: 'open' })
  c.t = land - 130; c.a({ aR: aim(x0, x0 + 12, 45, 1) }, 130, 'out')
  c.a({ hold: 'slip', hf: 0, sqB: 0, sqA: -1, aR: [-30, 4], gy: 0 }, 100, 'out').a({ sqA: 0, aR: [-25, 3], turn: 2 }, 130, 'back')
  c.a({ hold: 'slipo' }).mark('key').w(120)
  for (let l = 0; l < 2; l++) c.a({ gx: 1 }, d(260), 'lin').a({ gx: 0 })
  c.fx_('ring', { x: x0 + 5, y: 48, col: PAL.kelve, col2: PAL.red2 }).mark('got')
  c.a({ eyes: 'wide' }).w(140).a({ eyes: 'open' }); nod(c)
  c.a({ hold: 'slip', hf: 1, aR: [150, 2] }, 150, 'in').a({ hold: 'none', aR: DOWN, dot: 1 })
  return c.a({ turn: 0 }).w(220)
}

/* ---------- nothing: it stands, alive ---------- */
const idle: Verb = (c, step) => c.tw('cam', c.x + 6, 340, 'io').mark('key').w(step.ms || 3000)
const walk: Verb = (c, step) => go(c, Number(step.to), step.cam)

/* ---------- what the ship adds ----------
   beat    the beat before a moment: it turns to what it is about to use, half reaches, and looks out at whoever is watching
   hear    hearing what the person just said
   turned  it reaches for the bench (or wherever), and is turned back
   lost    it goes to the shelf for a file that is not there
   nobody  it asks, and nobody is on the plate to answer
   hang    it starts the machine, which turns and turns and shows nothing, until it stops it itself */
const beat: Verb = (c, step) => {
  const to = String(step.to ?? ''), tx = GEO.stand[to] != null ? GEO.stand[to] : c.x + 20, dir = Math.sign(tx - c.x) || 1, arm = dir > 0 ? 'aR' : 'aL', m = c.m, ms = step.ms || 1600
  c.a({ turn: dir * 2 }).w(90)
  if (m.std) c.a({ [arm]: [0, 2] }, 250).a({ [arm]: [0, 5] }, 250)
  else c.a({ lean: dir, sqA: -1, [arm]: [-25, 4] }, 170, 'out').a({ sqA: 0 }, 110, 'back')
  c.mark('key').w(240)
  /* and it looks out, at whoever is watching */
  c.a({ turn: 0, gx: 0, gy: 1, lean: 0 }, m.std ? 250 : 120)
  for (let i = 0, n = Math.max(1, Math.round(ms / 520)); i < n; i++) { if (m.std) c.w(520); else c.a({ fR: 1 }, 90).a({ fR: 0 }, 90).w(340) }
  c.a({ [arm]: DOWN, gy: 0 }, m.std ? 250 : 150, 'out')
}
const hear: Verb = (c, step) => {
  if (step.silent) return c.mark('key').w(160)
  c.a({ gy: 1, sqA: -1 }, 70, 'out').a({ y: 2, sqA: 1 }, 90, 'out').a({ y: 0, sqA: -1 }, 80, 'in').a({ sqA: 0 }, 110, 'back').mark('key')
  c.a({ sqA: -1 }, 80, 'out').a({ sqA: 0 }, 110, 'back').a({ gy: 0 }).w(140)
}
const turned: Verb = (c, step) => {
  const m = c.m, at = step.at || 'edit'
  go(c, GEO.stand[at], GEO.cam[at]); c.a({ turn: 2, gy: 0 }).w(c.d(100))
  if (m.std) { c.a({ aR: [-20, 2] }, 250).a({ aR: [-20, 5] }, 250); c.a({ em: '!', emk: 1 }).mark('tail').mark('key').w(750); c.a({ em: 'none', emk: 0, aR: [-20, 2] }, 250).a({ aR: DOWN }, 250); return c }
  c.a({ lean: 1, sqA: -1, aR: [-22, 5] }, c.d(170), 'out').a({ sqA: 0 }, 100, 'back')
  c.a({ aR: [-30, 3], lean: -1, y: 1 }, 70, 'out').a({ y: 0 }, 70, 'in'); pop(c, '!'); c.mark('tail').mark('key'); no(c); c.w(380)
  unpop(c); return c.a({ aR: DOWN, turn: 0, lean: 0 }, c.d(140))
}
const lost: Verb = (c) => {
  const m = c.m
  go(c, GEO.stand.read, GEO.cam.read); c.a({ turn: -2, gy: -1 }).w(c.d(140))
  if (m.std) { c.a({ em: '?', emk: 1 }).mark('tail').mark('key').w(750); return c.a({ em: 'none', emk: 0 }) }
  c.a({ aL: [-120, 4] }, c.d(160), 'out'); c.a({ gx: -1 }).w(c.d(220)); c.a({ gx: 1 }).w(c.d(220)); pop(c, '?'); c.mark('tail').mark('key'); c.w(560)
  unpop(c); return c.a({ aL: DOWN, turn: 0, gy: 0, gx: 0 }, c.d(140))
}
const nobody: Verb = (c) => {
  const m = c.m
  go(c, GEO.stand.talk, GEO.cam.talk); c.a({ turn: -2, gy: -1, gx: 0 })
  if (m.std) { c.a({ aL: [-90, 2] }, 250).a({ aL: [-90, 5] }, 250); c.a({ em: '?', emk: 1 }).w(750).mark('tail').mark('key'); c.a({ em: 'none', emk: 0 }); c.a({ aL: [-90, 2] }, 250).a({ aL: DOWN }, 250); return c }
  c.a({ aL: [-78, 5], sqB: 1 }, c.d(140), 'back'); pop(c, '?'); c.a({ aL: [-58, 5] }, c.d(110)).a({ aL: [-96, 5] }, c.d(110)).a({ aL: [-70, 5] }, c.d(110))
  /* the plate stays dark. It waits, and a foot goes */
  c.w(300); for (let k = 0; k < 3; k++) c.a({ fR: 1 }).w(90).a({ fR: 0 }).w(250)
  unpop(c); c.a({ aL: DOWN, sqB: 0 }, c.d(130)); pop(c, 'dots', { emn: 3, emc: 0 }); c.mark('tail').mark('key'); c.w(520); unpop(c)
  return c.a({ gy: 0, turn: 0 }, 100)
}
const hang: Verb = (c) => {
  const m = c.m, x0 = GEO.stand.run - (m.std ? 6 : 0)
  go(c, x0, GEO.cam.run)
  for (let i = 0; i < 5; i++) if (c.st['lamp' + i] !== 'x') c.tw('lamp' + i, '-')
  c.tw('prog', 0).tw('run', 0); c.a({ turn: 2, gx: 0, gy: -1 }).w(c.d(90))
  c.a({ aR: aim(x0, 161, 44, 1), sqB: m.std ? 0 : 1 }, m.std ? 250 : c.d(190), 'out'); c.a({ grip: 1 })
  c.tw('lever', 1.08, 130, 'in'); c.a({ lean: m.std ? 0 : -1, sqB: 0 }, 130, 'in'); c.tw('lever', 1, 220, 'spring')
  c.a({ grip: 0, aR: DOWN, lean: 0 }, 160, 'back')
  /* it turns over, and goes on turning: no lamp comes on */
  c.tw('shake', 1).tw('shake', 0, 0, 'snap', 90).tw('run', 1).tw('fly', 0.3, 260, 'out', 40).tw('fly', 15, 2900, 'lin', 430)
  for (let t = 300; t < 3100; t += 340) c.fx_('puff', { x: 186, y: 30 }, t)
  c.w(820); for (let k = 0; k < 4; k++) c.a({ fL: 1 }).w(90).a({ fL: 0 }).w(k === 1 ? 420 : 260)
  if (!m.std) pop(c, 'dots', { emn: 3, emc: 0 })
  c.w(620)
  if (!m.std) unpop(c)
  /* and it stops the machine itself */
  c.a({ aR: aim(x0, 161, 47, 1) }, m.std ? 250 : 150, 'out'); c.a({ grip: 1 }); c.tw('lever', 0, 300, 'spring').tw('run', 0, 0, 'snap', 220).tw('shake', 2).tw('shake', 0, 0, 'snap', 240).fx_('smoke', { x: 186, y: 30 }, 60)
  c.mark('tail').mark('key'); c.w(320)
  return c.a({ grip: 0, aR: DOWN, gy: 0, turn: 0 }, 160)
}

export const VERBS = { think, you, ask, say, read, search, edit, tape, run, call, plan, hand, kelve, idle, walk, beat, hear, turned, lost, nobody, hang }
export type VerbName = keyof typeof VERBS
/** The verbs a flow is written in, in the order the workshop's stations stand. */
export const FLOW_VERBS: readonly VerbName[] = ['read', 'search', 'edit', 'run', 'think', 'ask', 'plan', 'hand', 'say']

/** A step of a script, as a clip, from how the room stands. */
export function clipFor(state: WsState, step: Step): Clip {
  const who = step.who === 'std' ? 'std' : 'you', m: Manner = MANNER[who === 'std' ? 'std' : step.way || 'own']
  const c = new Clip(who, m, state)
  c.x = num(state[who + '.x'])
  c.also({ life: 0, on: 1 })
  VERBS[step.do](c, step)
  c.also({ life: 1, gx: 0, gy: 0 })
  if (step.sets) for (const k in step.sets) c.tw(k, step.sets[k])
  if (c.marks.key == null) c.marks.key = c.t * 0.5
  if (c.marks.tail == null) c.marks.tail = c.t
  c.w(0)
  return c.end()
}
