// The workshop's film. A frame is a pure function of time: a clip is a set
// of channels (where a hand is, how far a lever has moved, which lamp is
// lit), each a list of keyed moves with an ease, and drawing reads every
// channel at the frame's time. Nothing slides between frames, so a frame
// can be stepped, held, or jumped to.
//
// c.a(pose, ms, ease) moves the figure and moves on; c.also does the same
// without moving on; c.tw(key, value, ms, ease, offset) moves anything in
// the room; c.w waits; c.fx adds something that flies or sparks.
//
// The prototype's ws.js (its second half), typed.

import { FR, FX, type FxEvent, type FxKind } from './rig'

/** What a channel holds: a number, a word (a lamp's state, what is held), an arm's angle and length, or nothing. */
export type Val = number | string | readonly number[] | null | undefined

/** The room and everyone in it, by channel: `you.x`, `lever`, `lamp2`, ... */
export type WsState = Record<string, Val>

export const EASE = {
  lin: (t: number) => t,
  in: (t: number) => t * t,
  out: (t: number) => 1 - (1 - t) * (1 - t),
  out3: (t: number) => 1 - Math.pow(1 - t, 3),
  io: (t: number) => (t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2),
  back: (t: number) => 1 + 2.70158 * Math.pow(t - 1, 3) + 1.70158 * Math.pow(t - 1, 2),
  backIn: (t: number) => 2.70158 * t * t * t - 1.70158 * t * t,
  spring: (t: number) => 1 - Math.cos(t * Math.PI * 3.5) * Math.exp(-t * 5),
  walk: (t: number) => {
    const a = 0.14, v = 1 / (1 - a)
    return t < a ? (v * t * t) / (2 * a) : t > 1 - a ? 1 - (v * (1 - t) * (1 - t)) / (2 * a) : v * (t - a / 2)
  },
  snap: () => 1,
}
export type EaseName = keyof typeof EASE
/** An ease, or none given (0 or nothing): eased in and out. */
type EaseArg = EaseName | 0 | null | undefined

/** How each of the four moves. The standard one is given no eases at all. */
export interface Manner {
  id: 'own' | 'careful' | 'quick' | 'std'
  /** How long a beat is, against yours untrained. */
  k: number
  /** Walking speed, pixels a second. */
  walk: number
  /** A step, in milliseconds. */
  step: number
  careful?: number
  quick?: number
  std?: number
}
export const MANNER: Record<Manner['id'], Manner> = {
  own: { id: 'own', k: 1, walk: 84, step: 125 },
  careful: { id: 'careful', k: 1.04, walk: 70, step: 146, careful: 1 },
  quick: { id: 'quick', k: 0.6, walk: 132, step: 83, quick: 1 },
  std: { id: 'std', k: 1, walk: 60, step: 250, std: 1 },
}

interface Seg {
  t0: number
  t1: number
  v: Val
  e: EaseName
}
type Fx = Omit<FxEvent, 't' | 'kind'>

export class Clip {
  /** Who it is for: yours or the standard one. */
  readonly who: string
  readonly m: Manner
  /** The room as it stood when the clip was made. */
  readonly st: WsState
  t = 0
  ch: Record<string, Seg[]> = {}
  fx: FxEvent[] = []
  marks: Record<string, number> = {}
  dur = 0
  /** Where the figure is, as the clip is built. */
  x = 0
  /** Which notes have gone up crooked, as the clip is built. */
  skew = 0

  constructor(who: string, m: Manner, st: WsState) {
    this.who = who
    this.m = m
    this.st = st
  }

  private seg(key: string, v: Val, dur: number, e: EaseArg, t0: number): void {
    ;(this.ch[key] = this.ch[key] ?? []).push({ t0, t1: t0 + dur, v, e: this.m.std && e !== 'snap' ? 'lin' : e || 'io' })
    this.dur = Math.max(this.dur, t0 + dur)
  }
  /** Moves anything in the room. */
  tw(key: string, v: Val, dur = 0, e?: EaseArg, offs = 0): this {
    this.seg(key, v, dur, e, this.t + offs)
    return this
  }
  /** Moves the figure (or `w`), without moving on. */
  also(pose: Record<string, Val>, dur = 0, e?: EaseArg, offs = 0, w = this.who): this {
    for (const k in pose) this.seg(w + '.' + k, pose[k], dur, e, this.t + offs)
    return this
  }
  /** Moves the figure, and moves on. */
  a(pose: Record<string, Val>, dur = 0, e?: EaseArg): this {
    this.also(pose, dur, e)
    return this.w(dur)
  }
  /** Waits. */
  w(ms: number): this {
    this.t += ms
    this.dur = Math.max(this.dur, this.t)
    return this
  }
  /** Something that flies, puffs or sparks, from now (or `offs` from now). */
  fx_(kind: FxKind, o: Fx, offs = 0): this {
    this.fx.push({ kind, t: this.t + offs, ...o })
    this.dur = Math.max(this.dur, this.t + offs + (o.n ?? FX[kind].life) * FR)
    return this
  }
  /** Names this moment: `key` is the frame that stands for the whole clip, `tail` when what it did shows. */
  mark(name: string): this {
    this.marks[name] = this.t
    return this
  }
  /** How long a beat is for this one: quick ones hurry, careful ones don't. */
  d = (ms: number): number => Math.max(FR, ms * this.m.k)
  /** Done: its channels in order. */
  end(): this {
    for (const k in this.ch) this.ch[k].sort((x, y) => x.t0 - y.t0)
    return this
  }
}

const lerp = (a: Val, b: Val, k: number): Val =>
  Array.isArray(a) ? (a as readonly number[]).map((v, i) => v + ((b as readonly number[])[i] - v) * k) : (a as number) + ((b as number) - (a as number)) * k

/** A channel's value at a time in a clip, from what it was before the clip. */
export function chan(clip: Clip | null, key: string, t: number, base: Val): Val {
  const segs = clip?.ch[key]
  if (!segs) return base
  let v = base
  for (const s of segs) {
    if (t < s.t0) break
    if (t >= s.t1 || typeof s.v === 'string' || typeof v === 'string' || s.v == null || v == null) {
      v = s.v
      continue
    }
    return lerp(v, s.v, EASE[s.e]((t - s.t0) / (s.t1 - s.t0)))
  }
  return v
}

/** Where everyone rests before anything has happened. */
export const REST: WsState = { x: 0, y: 0, sqA: 0, sqB: 0, lean: 0, turn: 0, gx: 0, gy: 0, eyes: 'open', aL: [90, 1], aR: [90, 1], wk: 0, fL: 0, fR: 0, hold: 'none', hh: 'R', hf: 0, em: 'none', emk: 0, emn: 0, emt: 0, emc: 0, emd: -1, on: 0, in: 0, life: 1, dot: 0, grip: 0, grey: 0 }

/** The room before anything has happened, with whatever `o` says. */
export function initState(o: WsState = {}): WsState {
  const s: WsState = { cam: 112, prog: 0, lever: 0, fly: 0, shake: 0, run: 0, dark: 0, bx: 0, by: 0, br: 0, glint: -1, file: 0, fi: 5, skew: 0, rp: 0, p0: 'plain', p1: 'plain', p2: 'plain', pj: 1, py: 0, bsh: 0, bin: 0, notes: 0, nskew: 0, flut: 0, holo: 0, talk: 0, nod: 0, hatch: 0, busy: 0, sim: 0, tape: 0, back: 0 }
  for (let i = 0; i < 5; i++) s['lamp' + i] = '-'
  for (const id of ['you', 'std', 'help']) for (const k in REST) { const r = REST[k]; s[id + '.' + k] = Array.isArray(r) ? r.slice() : r }
  s['you.on'] = 1
  s['you.x'] = 24
  s['std.x'] = 24
  s['help.x'] = 10
  return Object.assign(s, o)
}
