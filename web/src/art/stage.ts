// A stage: one canvas, drawn at one canvas pixel to a pixel of the art and
// scaled up by the page, so growing or moving it is the compositor's work
// and never a redraw.
//
// There are two kinds: the card (the whole ship, on the page) and a room (a
// set, large: the quarters, the way out, the log, the street outside). A
// scene is { set, p, actors }. Screens send it small commands: "who verb
// arg" for someone in it, "prop value" for a thing in it, with a number in
// front to wait that many milliseconds first.
//
// The card keeps what never moves on a canvas of its own and only draws
// what does each frame. A stage that isn't showing draws nothing.
//
// The prototype's stage.js, typed, on the one clock. Two things differ, both
// so a picture can be drawn the same every time: what the prototype left to
// Math.random (when Dot blinks, where it looks, when it stretches) comes
// from a seeded run of numbers, and the stage moves on the clock it's given
// rather than on the page's own frames.

import { drawAgent, drawBubble, drawPerson, FLOOR, MEANS, startMove, type Actor, type Arm, type Emote } from './agent'
import { drawFront, drawLive, drawStill, floorOf, freshCard, ox, roomAt, SHIP, VIEW, type CardState, type RoomId } from './card'
import { theClock, type Clock } from './clock'
import { GREY } from './palette'
import { rng, use } from './pixels'
import { SETS, type Props, type SetId } from './sets'

const ease = (k: number) => (k < 0.5 ? 4 * k * k * k : 1 - Math.pow(-2 * k + 2, 3) / 2)

/** What is on a stage: a set (a room's) or none (the card's), its props and who is in it. */
export interface Scene {
  set?: SetId
  /** Everyone stands still and only breathes and blinks, and now and then stretches. */
  calm?: boolean
  p: Props
  /** Where the camera starts, for a set wider than its picture. */
  cam?: number
  actors: Actor[]
}
interface Live extends Scene {
  at: Record<string, number>
  was: Record<string, unknown>
}
interface Queued {
  at: number
  s: string
  sc: Live
}
interface Tween {
  k: string
  from: number
  to: number
  t0: number
  ms: number
}

export interface StageOptions {
  /** The clock it moves on; the page's one clock by default. */
  clock?: Clock
  /** What the card remembers, for a room: whose colours, what is on the shelf, whether it is on. */
  env?: CardState
}

export class Stage {
  readonly kind: 'card' | 'set'
  readonly canvas: HTMLCanvasElement
  readonly clock: Clock
  /** What the card is told to show (the card's own; a room shares the card's). */
  card: CardState
  sc: Live | null = null
  /** Whether it draws: a stage that isn't showing draws nothing, though everyone in it goes on living. */
  on = true
  /** Commands happen at once and walks end where they were going: reduced motion. */
  still: boolean
  /** A flash of light over everything, fading: when a room opens out into the street. */
  flash = 0
  flashCol = '#fff1cf'
  now = 0
  cam = 60
  camT = 60
  vw = 122
  vh = 72
  top = 0
  frames = 0
  private ctx: CanvasRenderingContext2D
  private q: Queued[] = []
  private tweens: Tween[] = []
  private last = 0
  private hatchUp = false
  private cache: HTMLCanvasElement | null = null
  private cg: CanvasRenderingContext2D | null = null
  private cacheAt = -1e9
  private cacheKey = ''
  private rand = rng(7)
  private off: () => void

  constructor(canvas: HTMLCanvasElement, kind: 'card' | 'set', o: StageOptions = {}) {
    this.canvas = canvas
    this.kind = kind
    this.clock = o.clock ?? theClock()
    this.still = this.clock.still
    this.card = o.env ?? freshCard(GREY)
    const g = canvas.getContext('2d')
    if (!g) throw new Error('This browser cannot draw on a canvas.')
    this.ctx = g
    if (kind === 'card') {
      canvas.width = VIEW.w
      canvas.height = VIEW.h
      this.cache = document.createElement('canvas')
      this.cache.width = VIEW.w
      this.cache.height = VIEW.h
      this.cg = this.cache.getContext('2d')
    }
    this.now = this.clock.now
    this.last = this.clock.now
    this.off = this.clock.add((now) => this.frame(now))
  }

  /** Stops drawing and lets go of the clock. */
  dispose(): void {
    this.off()
    this.sc = null
  }

  /** Draws it again at the clock's time, at the next frame, when the clock isn't running. */
  kick(): void {
    this.clock.kick()
  }

  /** How much of a set it shows, in pixels: its width, its height, and how far down the set its top is. */
  size(vw: number, vh: number, top = 0): void {
    this.vw = vw
    this.vh = vh
    this.top = top
    if (this.canvas.width !== vw || this.canvas.height !== vh) {
      this.canvas.width = vw
      this.canvas.height = vh
    }
    this.kick()
  }

  /** Sets what the card shows: whose colours, the happening, the lamps, the room lit by its outline, ... */
  set(s: Partial<CardState>): void {
    Object.assign(this.card, s)
    this.kick()
  }

  /** Puts a scene on the stage, as it is now. */
  scene(s: Scene): void {
    const sc: Live = Object.assign(s, { at: {}, was: {} })
    this.sc = sc
    this.q = []
    this.tweens = []
    if (sc.cam != null) this.cam = this.camT = sc.cam
    sc.actors.forEach((a, i) => {
      if (a.tx == null) a.tx = a.x
      if (a.seed == null) a.seed = 400 + i * 1300
      if (a.dir == null) a.dir = 1
    })
    this.kick()
  }

  /** Someone in the scene. */
  actor(id: string): Actor | undefined {
    return this.sc?.actors.find((a) => a.id === id)
  }

  private setArm(a: Actor, v: Arm | null, instant?: boolean): void {
    if (a.arm === v) return
    a.armWas = a.arm
    a.armAt = instant ? -1e9 : this.now
    a.arm = v
  }

  /* one command: "who verb arg", or "prop value" */
  private apply(s: string, instant: boolean): void {
    const sc = this.sc
    if (!sc) return
    const [who, verb, arg, arg2] = s.split(' '), now = this.now
    if (who === 'cam') {
      this.camT = +verb
      if (instant) this.cam = this.camT
      return
    }
    if (who === 'tw') {
      const cur = sc.p[verb]
      if (instant) sc.p[verb] = +arg
      else this.tweens.push({ k: verb, from: cur == null ? 1 - +arg : Number(cur), to: +arg, t0: now, ms: +arg2 || 600 })
      return
    }
    const a = this.actor(who)
    if (!a) {
      sc.was[who] = sc.p[who]
      sc.at[who] = instant ? -1e9 : now
      sc.p[who] = /^[+-]\d+$/.test(verb) ? Number(sc.p[who] ?? 0) + +verb : /^\d+$/.test(verb) ? +verb : verb
      return
    }
    if (verb === 'walk') {
      a.tx = +arg
      if (instant) a.x = a.tx
    } else if (verb === 'at') a.x = a.tx = +arg
    else if (verb === 'arm') this.setArm(a, arg === 'none' ? null : (arg as Arm), instant)
    else if (verb === 'pose') {
      a.poseAt = instant ? -1e9 : now
      a.pose = arg === 'none' ? null : arg
    } else if (verb === 'hold') a.hold = arg === 'none' ? null : arg
    else if (verb === 'work') {
      a.work = arg === '1'
      a.workAt = now
    } else if (verb === 'eyes') a.eyes = arg === 'open' ? null : (arg as Actor['eyes'])
    else if (verb === 'gaze') a.gazeHold = arg === 'none' ? null : +arg
    else if (verb === 'emote') {
      if (!instant) {
        a.emote = arg as Emote
        a.emoteAt = now
        a.emoteUntil = now + (+arg2 || 1500)
        const m = MEANS[arg as Emote]
        if (m) startMove(a, m, now)
      }
    } else if (verb === 'hop') {
      if (!instant) {
        if (a.clone || a.h) a.hop = now + 360
        else startMove(a, 'hop', now)
      }
    } else if (verb === 'up') {
      if (instant || a.clone || a.carry) a.yoff = a.tyoff = +arg
      else {
        a.jump = { t0: now, ms: 320, h: 4, from: a.yoff ?? 0, to: +arg }
        a.tyoff = +arg
      }
    } else if (verb === 'carry') a.carry = arg === 'none' ? null : { by: arg, dx: +arg2 || 0 }
    else if (verb === 'hide') a.hidden = true
    else if (verb === 'show') a.hidden = false
    else if (verb === 'speed') a.speed = +arg
  }

  /**
   * Commands, each "who verb arg" or "prop value", with a number of
   * milliseconds in front to wait first. `instant` puts everything where it
   * would end; `after` waits that long before all of them.
   */
  run(cmds: readonly string[] | undefined, o: { instant?: boolean; after?: number } = {}): void {
    for (const s of cmds ?? []) {
      const m = /^(\d+) (.+)$/.exec(s), wait = m ? +m[1] : 0, body = m ? m[2] : s
      if (o.instant || this.still) this.apply(body, true)
      else if (!wait && !o.after) this.apply(body, false)
      else if (this.sc) this.q.push({ at: this.now + wait + (o.after ?? 0), s: body, sc: this.sc })
    }
    this.kick()
  }

  /** Everything waiting happens at once, where it would end. */
  flush(): void {
    const q = this.q.filter((e) => e.sc === this.sc).sort((x, y) => x.at - y.at)
    this.q = []
    for (const e of q) this.apply(e.s, true)
    this.kick()
  }

  /* ---------- across the card ----------
     Yours walks from wherever it is to a room, by the lift if the room is on
     the other deck. `near` is called once, as it comes through the room's
     door: that is when the card starts to give way. */
  walk(to: RoomId, x: number, near: (() => void) | null, done: (() => void) | null): void {
    const a = this.actor('you')
    if (!a) return
    const r = SHIP.rooms[to], f = SHIP.deck[r.deck]
    a.x = (a.ox ?? 0) + a.x
    a.ox = 0
    a.tx = a.x
    a.gazeHold = null
    a.move = null
    this.setArm(a, null, true)
    const steps: NonNullable<Actor['path']> = []
    if (f !== a.fy) steps.push({ x: SHIP.lift - 5 }, { fy: f })
    steps.push({ x: ox(to) + x })
    a.path = steps
    a.pathDone = done
    a.pathNear = near
    a.speed = 124
    a.room = to
    if (this.still) this.endWalk()
    this.kick()
  }

  /** Whether yours is walking across the card. */
  walking(): boolean {
    return !!this.actor('you')?.path
  }

  /** Ends a walk where it was going. */
  endWalk(): void {
    const a = this.actor('you')
    if (!a || !a.path) return
    for (const s of a.path) {
      if (s.x != null) a.x = a.tx = s.x
      else {
        a.fy = s.fy
        this.card.liftY = s.fy
      }
    }
    a.path = null
    a.walking = false
    a.tStop = 0
    this.setArm(a, null, true)
    const n = a.pathNear, d = a.pathDone
    a.pathNear = a.pathDone = null
    if (n) n()
    if (d) d()
    this.kick()
  }

  /** Stops a walk where it is, and forgets what it was for. */
  cancelWalk(): void {
    const a = this.actor('you')
    if (a) {
      a.path = null
      a.pathDone = a.pathNear = null
    }
  }

  private stride(a: Actor, to: number, now: number, dt: number, top: number): boolean {
    const d = to - a.x
    if (Math.abs(d) <= 0.4) {
      a.x = to
      if (a.walking) {
        a.walking = false
        a.tStop = now
      }
      return true
    }
    if (!a.walking) {
      a.walking = true
      a.tWalk0 = now
      a.v = 0
    }
    a.dir = Math.sign(d)
    const e = now - (a.tWalk0 ?? 0)
    if (a.clone || a.h) a.v = top /* no wind-up, no easing: they simply go */
    else a.v = e < 90 ? 0 : Math.min(top, (a.v ?? 0) + (top * dt) / 0.16, Math.max(12, Math.abs(d) * 10))
    a.x += a.dir * Math.min(Math.abs(d), a.v * dt)
    return false
  }

  private along(a: Actor, now: number, dt: number): void {
    const path = a.path
    if (!path) return
    const s = path[0]
    if (!s) {
      a.path = null
      const d = a.pathDone
      a.pathDone = null
      if (d) d()
      return
    }
    if (s.x != null) {
      const there = this.stride(a, s.x, now, dt, a.speed ?? 124)
      a.tx = a.x
      a.gaze = a.dir
      a.gazeY = 0
      const next = path[1]
      if (next && next.fy != null) {
        /* the lift comes for it */
        const ld = (a.fy ?? 0) - this.card.liftY
        this.card.liftY += Math.sign(ld) * Math.min(Math.abs(ld), 120 * dt)
      }
      const rm = roomAt(a.x + 5, a.fy ?? 0)
      if (rm !== a.inRoom) {
        a.inRoom = rm
        const h = this.card.hap
        /* a hand up to the standard ones */
        if (rm && !SHIP.rooms[rm].job && h && (rm === 'gym' ? h.gym : rm === 'cafe' ? h.cafe : null)) {
          this.setArm(a, (a.dir ?? 1) > 0 ? 'upL' : 'upR')
          a.waveUntil = now + 560
        }
      }
      if (a.waveUntil && now > a.waveUntil) {
        this.setArm(a, null)
        a.waveUntil = 0
      }
      if (path.length === 1 && a.pathNear && rm === a.room && Math.abs(s.x - a.x) < 26) {
        const n = a.pathNear
        a.pathNear = null
        n()
      }
      if (there && (path.length === 1 || now - (a.tStop ?? 0) > 140)) path.shift()
    } else {
      if (s.t0 == null) {
        s.t0 = now
        s.from = a.fy
        this.setArm(a, null)
      }
      const from = s.from ?? s.fy, k = Math.min(1, (now - s.t0) / 640), e = k < 0.5 ? 2 * k * k : 1 - Math.pow(-2 * k + 2, 2) / 2
      a.fy = from + (s.fy - from) * e + (k < 0.12 ? 1 : 0)
      this.card.liftY = a.fy
      a.gaze = 0
      a.gazeY = s.fy > from ? 1 : -1
      if (k >= 1) {
        a.fy = s.fy
        this.card.liftY = s.fy
        a.gazeY = 0
        startMove(a, 'land', now)
        path.shift()
      }
    }
  }

  private life(a: Actor, now: number, dt: number): void {
    if (a.path) this.along(a, now, dt)
    else this.stride(a, a.tx ?? a.x, now, dt, a.speed || 36)
    if (a.jump) {
      const k = Math.min(1, (now - a.jump.t0) / a.jump.ms)
      a.yoff = a.jump.from + (a.jump.to - a.jump.from) * ease(k)
      if (k >= 1) {
        a.yoff = a.jump.to
        a.jump = null
        startMove(a, 'land', now)
      }
    } else if (a.tyoff != null && a.yoff !== a.tyoff) {
      const e = a.tyoff - (a.yoff ?? 0)
      a.yoff = (a.yoff ?? 0) + Math.sign(e) * Math.min(Math.abs(e), 40 * dt)
    }
    if (a.carry) {
      const by = this.actor(a.carry.by)
      if (by) a.x = a.tx = by.x + a.carry.dx
    }
    if (a.h) return
    if (a.clone) {
      a.blink = now % 4200 < 140 ? now + 1 : 0
      return
    }
    /* yours is alive: it blinks (sometimes twice), looks about, and now and then stretches */
    const r = this.rand
    if (!a.nextBlink || now > a.nextBlink) {
      a.blink = now + 120
      a.nextBlink = now + (r() < 0.18 ? 280 : 2200 + r() * 3800)
    }
    if (a.path) return
    if (a.gazeHold != null) {
      a.gaze = a.gazeHold
      a.gazeY = 0
    } else if (a.walking) {
      a.gaze = a.dir
      a.gazeY = 0
    } else if (!a.nextLook || now > a.nextLook) {
      a.gaze = [-1, 0, 0, 1][Math.floor(r() * 4)]
      a.gazeY = 0
      a.nextLook = now + 1300 + r() * 2600
    }
    if (this.sc?.calm && a.eyes !== 'shut') {
      if (!a.nextIdle) a.nextIdle = now + 7000 + r() * 9000
      if (now > a.nextIdle) {
        a.nextIdle = now + 13000 + r() * 15000
        if (!a.walking && !a.arm && !a.move && !a.hold) startMove(a, 'stretch', now)
      }
    }
  }

  private put(a: Actor, fn: (a: Actor) => void): void {
    const g = this.ctx
    g.save()
    g.translate(Math.round(a.ox ?? 0), Math.round(a.fy == null ? FLOOR : a.fy) - FLOOR)
    fn(a)
    g.restore()
  }

  /** One frame, at the clock's time: everything it moves is moved in the same frame. */
  frame(ts: number): void {
    const now = (this.now = ts), dt = Math.min(0.05, Math.max(0, (ts - this.last) / 1000))
    this.last = ts
    const sc = this.sc
    if (!sc) return
    for (let i = 0; i < this.q.length; i++)
      if (this.q[i].at <= now) {
        const e = this.q.splice(i--, 1)[0]
        if (e.sc === sc) this.apply(e.s, false)
      }
    this.tweens = this.tweens.filter((t) => {
      const k = Math.min(1, (now - t.t0) / t.ms)
      sc.p[t.k] = t.from + (t.to - t.from) * ease(k)
      return k < 1
    })
    for (const a of sc.actors) this.life(a, now, dt)
    if (!this.on) return
    this.frames++
    const g = this.ctx
    const cast = sc.actors.filter((a) => !a.hidden).sort((a, b) => (a.z ?? 0) - (b.z ?? 0))
    if (this.kind === 'card') {
      const S = this.card, you = this.actor('you'), pops: Parameters<typeof drawLive>[2] = []
      S.hero = you && you.path ? { x: (you.ox ?? 0) + you.x + 5, fy: you.fy ?? FLOOR } : null
      S.stir = !!S.hero && S.hero.fy === SHIP.deck[1]
      /* what never moves is kept, and drawn again only when something about it has changed (or four times a second, for its slow lights) */
      const e = now - (S.offAt == null ? -1e9 : S.offAt), key = [S.col[0], !!S.shelf.wrench, !!S.shelf.menu, S.foot, S.night, S.off, S.hatch, S.clock[1], S.hover].join()
      const cg = this.cg, cache = this.cache
      if (cg && cache && (key !== this.cacheKey || now - this.cacheAt > 250 || this.cacheAt > now || e < 400)) {
        this.cacheKey = key
        this.cacheAt = now
        use(cg)
        cg.setTransform(1, 0, 0, 1, 0, 0)
        cg.clearRect(0, 0, VIEW.w, VIEW.h)
        cg.translate(-VIEW.x, -VIEW.y)
        drawStill(now, S)
      }
      use(g)
      g.setTransform(1, 0, 0, 1, 0, 0)
      g.clearRect(0, 0, VIEW.w, VIEW.h)
      if (cache) g.drawImage(cache, 0, 0)
      g.translate(-VIEW.x, -VIEW.y)
      drawLive(now, S, pops)
      for (const a of cast) this.put(a, (x) => drawAgent(x, now))
      drawFront(now, S, pops)
      for (const a of cast) this.put(a, (x) => drawBubble(x, now, FLOOR - 39))
      return
    }
    const set = SETS[sc.set ?? 'quarters'], env = this.card
    /* the hatch, for whichever room has one */
    if (sc.p.hatch != null) {
      if (Number(sc.p.hatch) >= 0.9 && !this.hatchUp) {
        this.hatchUp = true
        sc.p.hatchAt = now
      } else if (Number(sc.p.hatch) < 0.9) this.hatchUp = false
    }
    this.cam += (this.camT - this.cam) * (1 - Math.exp(-dt / 0.3))
    const left = this.vw >= set.w ? Math.round((set.w - this.vw) / 2) : Math.round(Math.max(0, Math.min(set.w - this.vw, this.cam - this.vw / 2)))
    use(g)
    g.setTransform(1, 0, 0, 1, 0, 0)
    g.clearRect(0, 0, this.vw, this.vh)
    g.translate(-left, -this.top)
    set.draw(sc, now, env)
    for (const a of cast) this.put(a, (x) => (x.h ? drawPerson(x, now) : drawAgent(x, now)))
    if (set.front) set.front(sc, now, env)
    for (const a of cast) this.put(a, (x) => drawBubble(x, now, this.top + 1))
    if (this.flash > 0) {
      g.setTransform(1, 0, 0, 1, 0, 0)
      g.globalAlpha = Math.min(1, this.flash)
      g.fillStyle = this.flashCol
      g.fillRect(0, 0, this.vw, this.vh)
      g.globalAlpha = 1
      this.flash -= dt * 2.2
    }
  }
}

/** Dot on the card, in a room: where it stands, on that room's floor. */
export function onCard(room: RoomId, x: number, o: Partial<Actor> & Pick<Actor, 'look'>): Actor {
  return { id: 'you', room, ox: ox(room), fy: floorOf(room), x, z: 3, ...o }
}
