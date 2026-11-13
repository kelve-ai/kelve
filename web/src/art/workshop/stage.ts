// The workshop's stage: one canvas, one room, whoever is in it. It plays
// clips at 24 frames a second on the one clock; every workshop on a page
// counts the same frames, so the standard ones keep step from one picture to
// the next. A picture that is off the screen isn't drawn.
//
// The prototype's WS.Stage, typed. Its own clock is gone: frames are counted
// from the page's one clock (`Clock`), so a test can stop and step it, and
// under reduced motion no frame is counted at all (a clip is shown at its
// key frame instead, by the player).

import type { Look } from '../agent'
import { theClock, type Clock } from '../clock'
import { PAL } from '../palette'
import { hash, P, R, use } from '../pixels'
import { chan, initState, REST, type Clip, type Val, type WsState } from './clip'
import { drawRoom, knob, SKINS, type Env, type SkinId } from './room'
import { figBubble, figure, FR, FX, RIGS, RW, rigFor, type ArmPose, type Fig, type Rig } from './rig'

const H = 72

/* One count of frames for every workshop on a clock. */
interface Ticker {
  frame: number
  acc: number
  speed: number
  stages: Set<Workshop>
  off: () => void
}
const tickers = new WeakMap<Clock, Ticker>()
function tickerFor(clock: Clock): Ticker {
  let k = tickers.get(clock)
  if (k) return k
  const t: Ticker = { frame: 0, acc: 0, speed: 1, stages: new Set(), off: () => {} }
  t.off = clock.add((_now, dt) => {
    if (!clock.still) {
      t.acc += dt * t.speed
      let n = 0
      while (t.acc >= FR && n < 4) {
        t.acc -= FR
        t.frame++
        for (const s of t.stages) s.advance()
        n++
      }
      if (t.acc > FR) t.acc = 0
    }
    for (const s of t.stages) if (s.dirty && s.seen && s.on) s.render()
  })
  tickers.set(clock, t)
  k = t
  return k
}

/** Plays every workshop on this clock faster or slower (1 is as written). */
export function workshopSpeed(clock: Clock, speed: number): void {
  tickerFor(clock).speed = speed
}

export interface WorkshopOptions {
  clock?: Clock
  /** How much of the room it shows, in pixels; all of it (224) by default. */
  vw?: number
  skin?: SkinId
  /** The room as it starts. */
  init?: WsState
  /** Hold the camera here, rather than following the clip's. */
  cam?: number
  /** The person's character, drawn as yours. */
  look?: Look
}

export class Workshop {
  readonly canvas: HTMLCanvasElement
  readonly clock: Clock
  vw: number
  skin: SkinId
  state: WsState
  clip: Clip | null = null
  /** How far into the clip, in milliseconds. */
  t = 0
  done: (() => void) | null = null
  held = false
  fixed: number | null
  /** How the top of each figure follows it late. */
  ants: Record<string, { o: number; v: number; x: number; l: number; y: number }> = {}
  seen = true
  dirty = true
  /** Whether it draws at all: a workshop that isn't showing draws nothing. */
  on = true
  /** Drawn with nothing behind: only the figures and what they hold. */
  bare = false
  /** The person's own place by lamplight. */
  late = false
  seed = 0
  you: Rig
  /** Called every frame it plays, before it moves on. */
  onFrame: (() => void) | null = null
  private ctx: CanvasRenderingContext2D
  private ticker: Ticker
  private buildAt: number | null = null
  private buildMs = 900
  private io: IntersectionObserver | null = null

  constructor(canvas: HTMLCanvasElement, o: WorkshopOptions = {}) {
    this.canvas = canvas
    this.clock = o.clock ?? theClock()
    this.vw = o.vw ?? RW
    this.skin = o.skin ?? 'workshop'
    this.state = initState(o.init)
    this.fixed = o.cam ?? null
    this.you = o.look ? rigFor({ r: o.look.rows, ey: o.look.ey, ex: o.look.ex }, o.look.col, o.look.eyes) : RIGS.you
    const g = canvas.getContext('2d')
    if (!g) throw new Error('This browser cannot draw on a canvas.')
    this.ctx = g
    canvas.width = this.vw
    canvas.height = H
    this.ticker = tickerFor(this.clock)
    this.ticker.stages.add(this)
    if (!this.clock.still && 'IntersectionObserver' in window) {
      this.io = new IntersectionObserver((es) => es.forEach((e) => { this.seen = e.isIntersecting }), { rootMargin: '200px' })
      this.io.observe(canvas)
    }
    this.render()
  }

  /** Lets go of the clock. */
  dispose(): void {
    this.ticker.stages.delete(this)
    this.io?.disconnect()
  }

  /** The film's frame, counted on the clock. */
  get frame(): number {
    return this.ticker.frame
  }

  private touch(): void {
    this.dirty = true
    this.clock.kick()
  }

  /** A channel's value now. */
  v = (key: string): Val => chan(this.clip, key, this.t, this.state[key])
  private n = (key: string): number => {
    const x = this.v(key)
    return typeof x === 'number' ? x : 0
  }

  /** Draws yours in the person's character. */
  setLook(look: Look): void {
    this.you = rigFor({ r: look.rows, ey: look.ey, ex: look.ex }, look.col, look.eyes)
    this.touch()
  }

  /** Ends the clip where it is going, keeping where everything got to. */
  commit(): void {
    const cl = this.clip
    if (!cl) return
    for (const k in cl.ch) this.state[k] = chan(cl, k, cl.dur + 1, this.state[k])
    this.clip = null
    this.t = 0
  }
  /** Plays a clip from its start; `done` when it ends. */
  play(clip: Clip, done?: () => void): void {
    this.commit()
    this.held = false
    this.clip = clip
    this.t = 0
    this.done = done ?? null
    this.touch()
  }
  /** Puts the room as `state` says, at once. */
  set(state: WsState): void {
    this.clip = null
    this.done = null
    this.held = false
    this.t = 0
    this.state = state
    this.ants = {}
    this.touch()
  }
  /** Shows `vw` pixels of the room. */
  size(vw: number): void {
    if (vw === this.vw) return
    this.vw = vw
    this.canvas.width = vw
    this.touch()
  }
  /** Changes the area of skill it is dressed for. */
  dress(skin: SkinId): void {
    this.skin = skin
    this.touch()
  }
  /** A simulation puts itself together: from now, over this long. */
  form(ms = 900): void {
    this.buildAt = this.clock.still ? null : this.ticker.frame
    this.buildMs = ms
    this.touch()
  }
  /** Holds one frame of a clip: for stepping to a line, and for reduced motion. */
  pose(clip: Clip, t: number): void {
    this.commit()
    this.clip = clip
    this.t = t
    this.done = null
    this.held = true
    this.touch()
  }

  /** One frame of the film: everything moves on by a 24th of a second. */
  advance(): void {
    if (this.held || !this.on) return
    this.dirty = true
    /* the top of a figure follows it late, and settles */
    for (const id of ['you', 'std', 'help']) {
      if (!this.v(id + '.on')) continue
      const x = this.n(id + '.x'), l = this.n(id + '.lean'), y = this.n(id + '.y')
      const a = this.ants[id] ?? (this.ants[id] = { o: 0, v: 0, x, l, y })
      const target = Math.max(-2, Math.min(2, -(x - a.x) * 0.9 - (l - a.l) * 2.2))
      a.v += (target - a.o) * 0.42 + (y - a.y) * 0.12 * (a.o >= 0 ? 1 : -1)
      a.v *= 0.66
      a.o += a.v
      a.x = x
      a.l = l
      a.y = y
    }
    if (this.onFrame) this.onFrame()
    if (this.clip) {
      this.t += FR
      if (this.t >= this.clip.dur) {
        const d = this.done
        this.commit()
        this.done = null
        if (d) d()
      }
    }
  }

  private actor(id: string, F: number): Fig {
    const v = this.v
    const lookName = id === 'help' && v('help.grey') ? 'helps' : id === 'std' ? 'std' : id === 'help' ? 'help' : 'you'
    const get = (k: string) => v(id + '.' + k)
    const nm = (k: string) => { const x = get(k); return typeof x === 'number' ? x : 0 }
    const arm = (k: string): ArmPose => { const x = get(k); return Array.isArray(x) ? [x[0], x[1]] : (REST[k] as unknown as ArmPose) }
    const hold = get('hold')
    const a: Fig = {
      id, look: lookName === 'you' ? this.you : RIGS[lookName],
      x: nm('x'), y: nm('y'), sqA: nm('sqA'), sqB: nm('sqB'), lean: nm('lean'), turn: nm('turn'), gx: nm('gx'), gy: nm('gy'), eyes: String(get('eyes') ?? 'open'),
      aL: arm('aL'), aR: arm('aR'), wk: nm('wk'), fL: nm('fL'), fR: nm('fR'), hold: hold === 'none' || hold == null ? null : String(hold), hh: String(get('hh') ?? 'R'), hf: nm('hf'),
      em: String(get('em') ?? 'none'), emk: nm('emk'), emn: nm('emn'), emt: nm('emt'), emc: nm('emc'), emd: nm('emd'),
      on: nm('on'), in: nm('in'), life: nm('life'), dot: nm('dot'), grip: nm('grip'), grey: nm('grey'),
      ant: this.ants[id] ? Math.max(-2, Math.min(2, this.ants[id].o)) : 0,
      stiff: id === 'std',
    }
    if (a.grip > 0.5) a.gripAt = knob(this.n('lever'))
    life(a, F, id === 'you', this.seed)
    return a
  }

  /** Draws the frame it is on. */
  render(): void {
    this.dirty = false
    const F = this.ticker.frame, g = this.ctx, still = this.clock.still
    use(g)
    g.setTransform(1, 0, 0, 1, 0, 0)
    if (this.bare) g.clearRect(0, 0, this.vw, H)
    else { g.fillStyle = PAL.k0; g.fillRect(0, 0, this.vw, H) }
    const cam = this.fixed != null ? this.fixed : this.n('cam')
    const left = this.vw >= RW ? Math.round((RW - this.vw) / 2) : Math.round(Math.max(-24, Math.min(RW + 24 - this.vw, cam - this.vw / 2)))
    g.setTransform(1, 0, 0, 1, -left, 0)
    const actors = ['help', 'std', 'you'].filter((id) => this.v(id + '.on')).map((id) => this.actor(id, F))
    const skin = SKINS[this.skin], build = this.buildAt == null || still ? 1 : Math.min(1, ((F - this.buildAt) * FR) / this.buildMs)
    if (build >= 1) this.buildAt = null
    else this.dirty = true
    const env: Env = { v: this.v, n: this.n, F, left, vw: this.vw, skin, you: this.you, actors, build, late: this.late }
    /* bare: only the figures and what they hold, on nothing, for a sheet of them */
    drawRoom(env, this.bare ? 'items' : 'back')
    /* whoever is behind the hatch is seen only through its doorway */
    g.save(); g.beginPath(); g.rect(8, 43, 11, 11); g.clip(); actors.filter((a) => a.in).forEach(figure); g.restore()
    if (!this.bare) drawRoom(env, 'mid')
    actors.filter((a) => !a.in).forEach(figure)
    if (!this.bare) drawRoom(env, 'front')
    /* out in the real world nothing rings with light, and a computer does not smoke */
    const clip = this.clip
    if (clip)
      for (const e of clip.fx) {
        if (skin.real && (e.kind === 'puff' || e.kind === 'smoke' || (e.kind === 'ring' && !e.col))) continue
        const f = Math.floor((this.t - e.t) / FR + 0.001), fx = FX[e.kind]
        if (f >= 0 && f < (e.n ?? fx.life)) fx.draw(e, f)
      }
    /* what kelve gave it, carried over its head until it has been used: the slip, very small */
    for (const a of actors) {
      if (a.dot > 0.5 && (!a.em || a.em === 'none')) {
        const y = (a._top ?? 0) - 4 - (F % 32 < 16 ? 1 : 0), mid = a._mid ?? 0
        if (skin.real) R(mid - 1, y + 2, 3, 1, 'rgba(60,50,40,0.3)')
        R(mid - 1, y, 3, 2, PAL.cream)
        P(mid, y + 1, PAL.kelve)
      }
      figBubble(a)
    }
    if (!this.bare) drawRoom(env, 'over')
    g.setTransform(1, 0, 0, 1, 0, 0)
  }
}

/**
 * Alive when idle. Yours blinks when it likes, glances about and shifts its
 * weight; the standard ones do it by the clock, all of them at once.
 */
function life(a: Fig, F: number, mine: boolean, stSeed: number): void {
  const seed = a.id.charCodeAt(0) * 31 + stSeed
  if (!mine) {
    if (a.eyes === 'open' && F % 96 < 3) a.eyes = 'shut'
    if (a.life && !a.sqA && !a.y && F % 60 < 30 && !a.look.small) a.sqA = 1
    return
  }
  if (a.eyes === 'open') {
    const slot = Math.floor(F / 80), at = Math.floor(hash(slot * 7 + seed) * 56), f = (F % 80) - at
    if ((f >= 0 && f < 3) || (hash(slot + seed + 5) > 0.75 && f >= 6 && f < 8)) a.eyes = f === 2 ? 'half' : 'shut'
  }
  if (!a.life) return
  if (!a.sqA && !a.sqB && !a.y && (F + seed) % 64 < 26) a.sqA = 1
  const g = Math.floor((F + seed * 3) / 52), r = hash(g * 13 + seed)
  if (!a.gx && !a.gy && !a.turn) {
    a.gx = r < 0.22 ? -1 : r > 0.78 ? 1 : 0
    a.gy = r > 0.45 && r < 0.55 ? -1 : 0
  }
  const w = Math.floor((F + seed) / 150), wf = (F + seed) % 150, wr = hash(w * 3 + seed + 1)
  if (!a.lean && wr > 0.45 && wf > 40 && wf < 92) a.lean = wr > 0.72 ? 1 : -1
  /* now and then the top of it twitches, for no reason */
  const tw = (F + seed * 7) % 132
  if (hash(Math.floor((F + seed * 7) / 132) + seed) > 0.35 && tw < 6) a.ant += [1, 2, 1, -1, -1, 0][tw]
}
