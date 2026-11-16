// The ship on the page: the card, the room that lifts off it, and the four
// rooms named under it. Plain TypeScript over the art (../art), driven by
// the screen (Ship.tsx), which renders the page under or beside it.
//
// Its views: home (the card, the names under it, the page under them);
// arriving (the card, giving way to the lines under it); a room (its
// picture on the side, its page beside it, or a strip on top on a phone or
// in a window under 900 wide); and bare (a page with the window to itself:
// settings, a file in its frame).
//
// Going to a room is n-ship's: Dot walks across the card to the room's door
// (by the lift if it must), the room lifts off the card (move A, art/move.ts)
// and Dot walks in. The moment the walk starts, the names and the page under
// the card go at once, and the room's page fades in as the room settles.
// Leaving is the move backwards. A click or a key ends the walk; another
// ends the move. A room is made ready, unseen, as its name is pointed at, so
// nothing is drawn for the first time while things move.
//
// Everything is measured against the layout the incoming view will have:
// its view is put on the page first, and only then is anything measured
// (art/move.ts says why).

import {
  BIG, clipFor, DOOR, floorOf, GREY_LOOK, mountCard, mountRoom, mountWorkshop, Move, ox, periodOf, pickHappening, RW, rng, ROAM, ROAM_BIG,
  SHIP, SPOT, startMove, theClock, tourRoom, VIEW, type AppRoom, type Clock, type Look, type Places, type RoomId, type Stage, type Workshop,
} from '../art'

export type View = 'home' | 'arrive' | 'room' | 'bare'

/** The elements the ship draws in and moves: made by the screen, kept for as long as it shows. */
export interface ShipEls {
  root: HTMLElement
  box: HTMLElement
  card: HTMLElement
  hot: HTMLElement
  pic: HTMLElement
  room: HTMLElement
  inner: HTMLElement
  cv: HTMLCanvasElement
  rv: HTMLCanvasElement
  wv: HTMLCanvasElement
  nav: HTMLElement
  page: HTMLElement
}

export interface ShipOptions {
  look: Look
  signed: boolean
  clock?: Clock
  /** The time on the person's computer: the standard agents keep a routine by it. */
  now?: () => Date
  /** What a room with no job is, while it's pointed at on the card; null once it isn't. */
  onSee?: (line: string | null) => void
}

/** The three rooms with no job say what they are, only while they're pointed at. */
const SEEN: Record<string, string> = {
  gym: 'The gym. Standard Co.’s agents train here, in step.',
  cafe: 'The cafeteria. Standard Co.’s agents eat here: the same meal, at the same time.',
  pods: 'The pods. Standard Co.’s agents sleep here, and dream alike.',
}

/** How wide a room's page is, beside its picture. */
const PAGE_W = 640
/** How the move goes, in and out. */
const MS = [400, 340] as const
const clamp = (v: number) => Math.max(0, Math.min(1, v))
const small = () => matchMedia('(max-width: 760px)').matches

export class ShipArt {
  readonly card: Stage
  readonly room: Stage
  readonly ws: Workshop
  readonly move: Move
  readonly clock: Clock
  private v: View = 'home'
  /** The room Dot is in. */
  private at: AppRoom = 'quarters'
  /** The room shown, or being gone to. */
  private to: AppRoom = 'quarters'
  private going = false
  /** The names and the page under the card are gone while a move is under way. */
  private hushed = false
  /** The room made ready, unseen. */
  private made: AppRoom | null = null
  /** The card's place, kept while a room shows: it stays where home has it. */
  private cardGeo: { zC: number; homeH: number } | null = null
  /** How tall arriving's lines are: the card gives way to them. */
  private under = 0
  private hap: string | null = null
  private readonly rand = rng(11)
  private readonly offs: Array<() => void> = []
  /** Dot's look, as the person's persona has it. */
  private look: Look

  constructor(
    private readonly els: ShipEls,
    private readonly o: ShipOptions,
  ) {
    this.clock = o.clock ?? theClock()
    this.look = o.look
    const { hour, minute } = this.time()
    this.card = mountCard(els.cv, { look: o.look, at: this.at, hour, minute, signed: o.signed }, this.clock)
    this.hap = this.card.card.hap?.id ?? null
    this.room = mountRoom(els.rv, 'quarters', { env: this.card.card, look: o.look, clock: this.clock })
    this.ws = mountWorkshop(els.wv, { look: o.look, clock: this.clock, init: { 'std.on': 1, 'std.x': 96 } })
    this.room.on = false
    this.ws.on = false
    this.move = new Move({ card: els.card, pic: els.pic, room: els.room, inner: els.inner }, {
      clock: this.clock,
      measure: () => this.measure(),
      ms: MS,
      onK: (k, m) => this.fade(k, m),
    })
    this.setView('home')
    this.move.place(this.measure())
    this.placeHot()
    this.listen()
    this.roam()
  }

  dispose(): void {
    this.offs.forEach((off) => off())
    this.move.dispose()
    this.card.dispose()
    this.room.dispose()
    this.ws.dispose()
  }

  view(): View {
    return this.v
  }

  /**
   * Dot's look, as the persona has it now: on the card, in its room and in
   * the sandbox, its blanket in its colours. A new one, once Dot is drawn,
   * builds where it stands, glad, and hops.
   */
  setLook(look: Look): void {
    const was = this.look
    if (JSON.stringify([was.rows, was.col, was.ex, was.ey]) === JSON.stringify([look.rows, look.col, look.ex, look.ey])) return
    this.look = look
    this.card.card.col = look.col
    this.ws.setLook(look)
    for (const st of [this.card, this.room]) {
      const a = st.actor('you')
      if (!a || a.clone) continue
      a.look = look
      if (!this.clock.still) {
        const from = st.now
        let hopped = false
        a.build = from
        a.eyes = 'glad'
        const off = this.clock.add(() => {
          if (!hopped && st.now >= from + 900) {
            hopped = true
            a.build = null
            startMove(a, 'hop', st.now)
          }
          if (st.now < from + 1800) return
          off()
          a.eyes = null
        })
        this.offs.push(off)
      }
      st.kick()
    }
  }

  /** Walking or moving: a click or a key ends it. */
  busy(): boolean {
    return this.going
  }

  /* ---------- where things go: n-ship's `fit` ---------- */

  private time() {
    const d = (this.o.now ?? (() => new Date()))()
    return { hour: d.getHours(), minute: d.getMinutes() }
  }

  /** The card's size and the height home keeps for it. */
  private homeGeo(): { zC: number; homeH: number } {
    if (this.cardGeo && (this.v === 'room' || this.v === 'bare')) return this.cardGeo
    const sm = small(), boxW = this.els.box.clientWidth, vh = window.innerHeight
    let zC = sm ? 1 : Math.max(1, Math.min(Math.floor(Math.min(boxW, 1100) / 320), Math.floor((vh * 0.56) / VIEW.h)))
    const zR = sm ? 3 : Math.max(3, Math.min(Math.floor(boxW / 226), Math.floor((vh * 0.56) / 72)))
    let homeH = Math.max(VIEW.h * zC, (sm ? 56 : 72) * zR) + 4 * zR
    if (this.v === 'arrive' && this.under) {
      /* arriving's lines and its button are on the screen whatever its height: the card gives way to them */
      const top = this.els.box.getBoundingClientRect().top + window.scrollY
      const room = vh - top - this.under - 14
      zC = Math.max(1, Math.min(zC, Math.floor((room - 8) / VIEW.h)))
      homeH = Math.max(VIEW.h * zC + 8, Math.min(homeH, room))
    }
    this.cardGeo = { zC, homeH }
    return this.cardGeo
  }

  /** Where the room lands: on the side, or a strip on top on a phone or in a narrow window. */
  private picGeo(): { pic: Places['pic']; z: number; vw: number; rows: number; top: number; side: number; boxH: number } {
    const boxW = this.els.box.clientWidth, vh = window.innerHeight, ws = this.to === 'sim'
    if (small() || boxW < 900) {
      const sm = small(), z = 3, rows = sm ? 44 : 46, top = ws ? 11 : 12
      const vw = Math.min(ws ? RW : 122, Math.floor(boxW / z)), pw = vw * z, w = Math.min(PAGE_W, boxW)
      const x = pw < w ? Math.round((boxW - w) / 2) + z : Math.round((boxW - pw) / 2)
      return { pic: { x, y: z, w: pw, h: rows * z }, z, vw, rows, top, side: 0, boxH: rows * z + 2 * z + 6 }
    }
    const z = boxW >= 1180 && vh >= 680 ? 4 : 3, vw = Math.min(122, Math.floor(boxW / z)), pw = vw * z, gap = z === 4 ? 56 : 40
    const x = Math.max(z, Math.round((boxW - (pw + gap + PAGE_W)) / 2))
    return { pic: { x, y: z + 12, w: pw, h: 72 * z }, z, vw, rows: 72, top: 0, side: x + pw + gap, boxH: 0 }
  }

  /** Where everything is, for the page as it's laid out now. */
  private measure(): Places {
    const { zC, homeH } = this.homeGeo()
    const boxW = this.els.box.clientWidth
    const card = { x: Math.round((boxW - VIEW.w * zC) / 2), y: Math.round((homeH - VIEW.h * zC) / 2), z: zC }
    return { card, room: this.to, pic: this.picGeo().pic }
  }

  /** Sizes the room's picture for where it lands, and the page beside it: before anything moves. */
  private size(): void {
    const g = this.picGeo(), { rv, wv, room } = this.els
    room.style.setProperty('--z', String(g.z))
    if (this.to === 'sim') {
      this.ws.size(g.vw)
      wv.style.width = `${g.pic.w}px`
      wv.style.height = `${72 * g.z}px`
      wv.style.top = `${-g.top * g.z}px`
      wv.style.display = 'block'
      rv.style.display = 'none'
    } else {
      this.room.size(g.vw, g.rows, g.top)
      rv.style.width = `${g.pic.w}px`
      rv.style.height = `${g.pic.h}px`
      rv.style.display = 'block'
      wv.style.display = 'none'
    }
    this.els.root.style.setProperty('--side', `${g.side}px`)
    this.els.root.dataset.place = g.side ? 'side' : 'top'
    if (this.v === 'room') this.els.box.style.height = `${g.boxH}px`
  }

  /** Puts a view on the page: its box and the names' place. Nothing is measured until this is done. */
  private setView(v: View): void {
    this.v = v
    this.els.root.dataset.view = v
    if (v === 'home' || v === 'arrive') {
      const { homeH } = this.homeGeo()
      this.els.box.style.height = `${homeH}px`
      this.els.nav.style.top = `${homeH}px`
    } else if (v === 'bare') this.els.box.style.height = '0px'
    else this.size()
  }

  /** The rooms on the card, to be chosen by a click there too. */
  private placeHot(): void {
    const z = this.homeGeo().zC
    for (const b of this.els.hot.querySelectorAll<HTMLElement>('[data-go]')) {
      const r = SHIP.rooms[b.dataset.go as RoomId]
      b.style.cssText = `left:${(r.x - VIEW.x) * z}px;top:${(r.y - VIEW.y) * z}px;width:${r.w * z}px;height:${40 * z}px`
    }
  }

  /** The names and the pages, as the move goes: 0 at home, 1 in the room. */
  private fade(k: number, m: Move): void {
    const { nav, page } = this.els
    nav.style.opacity = String(this.hushed ? 0 : clamp(1 - k * 2.5))
    nav.style.visibility = k >= 1 || this.hushed ? 'hidden' : ''
    if (m.on) page.style.opacity = String(clamp((k - 0.6) / 0.4))
    this.card.on = k < 0.999 && this.v !== 'bare'
    const picOn = k > 0.001 && this.v !== 'bare'
    this.room.on = picOn && this.els.rv.style.display !== 'none'
    this.ws.on = picOn && this.els.wv.style.display !== 'none'
  }

  /** Arriving's lines are this tall now: the card gives way to them. */
  fitUnder(px: number): void {
    if (px === this.under) return
    this.under = px
    if (this.v !== 'arrive') return
    this.cardGeo = null
    this.setView('arrive')
    this.move.place(this.measure())
    this.placeHot()
  }

  /* ---------- who is where ---------- */

  /** The card as home has it: Dot in its room, a standard one in the sandbox. */
  private cardScene(grey = false): void {
    const look = grey ? GREY_LOOK : this.look
    this.card.scene({
      calm: true,
      p: {},
      actors: [
        { id: 'you', look, clone: grey || undefined, room: this.at, ox: ox(this.at), fy: floorOf(this.at), x: SPOT[this.at], z: 3 },
        { id: 'clone', look: GREY_LOOK, clone: true, room: 'sim', ox: ox('sim'), fy: floorOf('sim'), x: 44, z: 1 },
      ],
    })
  }

  /** A room's picture, with Dot in it: at its door, to walk in, or where it stands. */
  private roomScene(r: AppRoom, atDoor: boolean): void {
    if (r === 'sim') {
      this.ws.set({ ...this.ws.state, 'you.x': atDoor ? DOOR.sim : 143, 'you.on': 1, 'std.on': 1, 'std.x': 96, cam: 139 })
      return
    }
    this.room.scene({ set: r, calm: true, p: {}, actors: [{ id: 'you', look: this.look, x: atDoor ? DOOR[r] : BIG[r], dir: DOOR[r] > BIG[r] ? -1 : 1, z: 3 }] })
  }

  /** Dot wanders about its room now and then, at home and in a room's picture. */
  private roam(): void {
    let due = this.clock.now + 2400
    this.offs.push(this.clock.add((now) => {
      if (now < due) return
      due = now + 3800 + this.rand() * 5200
      if (this.going || document.hidden) return
      const r = this.rand()
      if (this.v === 'home') {
        const a = this.card.actor('you')
        if (!a || a.path || a.move || a.arm || a.room !== this.at) return
        const [lo, hi] = ROAM[this.at]
        a.tx = Math.round((a.ox ? 0 : ox(this.at)) + lo + r * (hi - lo))
      } else if (this.v === 'room' && this.at !== 'sim') {
        const a = this.room.actor('you'), [lo, hi] = ROAM_BIG[this.at]
        if (a && !a.move && a.x === a.tx) a.tx = Math.round(lo + r * (hi - lo))
      }
    }))
  }

  /** The time on the card's clock, and the standard agents' doings by it, kept up to date. */
  private keepTime(force = false): void {
    const { hour, minute } = this.time()
    const hap = pickHappening(hour, this.hap, this.rand(), force)
    this.hap = hap.id
    this.card.set({ clock: [hour, minute], night: periodOf(hour) === 'night', hap })
  }

  /* ---------- the person's computer ---------- */

  private listen(): void {
    const { hot, nav, card } = this.els
    const see = (e: MouseEvent) => this.o.onSee?.(this.v === 'home' ? (SEEN[this.roomUnder(e)] ?? null) : null)
    const unsee = () => this.o.onSee?.(null)
    const point = (e: Event) => {
      const b = (e.target as HTMLElement).closest<HTMLElement>('[data-go]')
      const r = (b?.dataset.go ?? null) as AppRoom | null
      this.card.set({ hover: r })
      if (r) this.ready(r)
    }
    const unpoint = () => this.card.set({ hover: null })
    const resize = () => {
      if (this.going) return
      this.cardGeo = null
      this.setView(this.v)
      this.move.place(this.measure())
      this.placeHot()
    }
    const tick = window.setInterval(() => {
      if (!this.going) this.keepTime()
    }, 30_000)
    card.addEventListener('mousemove', see)
    card.addEventListener('mouseleave', unsee)
    for (const el of [hot, nav]) {
      el.addEventListener('pointerover', point)
      el.addEventListener('focusin', point)
      el.addEventListener('pointerleave', unpoint)
      el.addEventListener('focusout', unpoint)
    }
    window.addEventListener('resize', resize)
    this.offs.push(() => {
      card.removeEventListener('mousemove', see)
      card.removeEventListener('mouseleave', unsee)
      for (const el of [hot, nav]) {
        el.removeEventListener('pointerover', point)
        el.removeEventListener('focusin', point)
        el.removeEventListener('pointerleave', unpoint)
        el.removeEventListener('focusout', unpoint)
      }
      window.removeEventListener('resize', resize)
      window.clearInterval(tick)
    })
  }

  /** The room under the pointer on the card, the pods over the gym among them. */
  private roomUnder(e: MouseEvent): string {
    const b = this.els.card.getBoundingClientRect(), z = b.width / VIEW.w
    const x = (e.clientX - b.left) / z + VIEW.x, y = (e.clientY - b.top) / z + VIEW.y
    if (y >= 11 && y < 23 && x >= 59 && x < 294) return 'pods'
    return (Object.keys(SHIP.rooms) as RoomId[]).find((id) => {
      const r = SHIP.rooms[id]
      return x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + 40
    }) ?? ''
  }

  /* ---------- going ---------- */

  /** Shows a view at once, as its address does: a room with Dot in it, or home with Dot where it was. */
  show(v: View, r?: AppRoom): void {
    this.card.cancelWalk()
    this.going = false
    this.hushed = false
    this.made = null
    if (r) this.at = this.to = r
    if (v === 'home' || v === 'arrive') this.cardScene(v === 'arrive')
    this.setView(v)
    if (v === 'room') this.roomScene(this.to, false)
    this.move.place(this.measure())
    this.placeHot()
    this.move.set(v === 'room' || v === 'bare' ? 1 : 0)
    this.els.page.style.opacity = ''
  }

  /** Makes a room ready to come, unseen, as pointing at its name does. */
  ready(r: AppRoom): void {
    if (this.going || (this.v !== 'home' && this.v !== 'arrive') || this.made === r) return
    this.made = r
    this.to = r
    this.roomScene(r, this.at !== r)
    this.size()
    /* drawn once now, so nothing is drawn for the first time while things are moving */
    if (r === 'sim') {
      this.ws.on = true
      this.ws.render()
    } else {
      this.room.on = true
      this.room.frame(this.clock.now)
    }
    this.move.ready()
  }

  /**
   * Goes to a room: from home, the walk across the card, then the move; from
   * a room, back to the card first. `started` is told once the page under
   * the card has gone, for the room's page to come in its place; `done` once
   * the room has settled.
   */
  go(r: AppRoom, started: () => void, done: () => void): void {
    if (this.going) return
    if (this.v === 'room') {
      this.back(() => this.go(r, started, done), () => {})
      return
    }
    if (this.v === 'bare') this.show('home')
    this.ready(r)
    this.going = true
    this.hushed = true
    this.move.set(this.move.k)
    /* the page under the card goes at once, and the box gives up its height as the walk begins */
    this.setView('room')
    this.els.page.style.opacity = '0'
    started()
    const from = this.at
    const lift = () => {
      this.move.go(1, () => {
        this.at = r
        this.going = false
        this.card.cancelWalk()
        this.els.page.style.opacity = ''
        done()
      })
      /* a little over half-way, Dot walks in through the room's door */
      if (from !== r) {
        const t0 = this.clock.now
        const off = this.clock.add((now) => {
          if (now - t0 < MS[0] * 0.55) return
          off()
          if (r === 'sim') this.ws.play(clipFor(this.ws.state, { do: 'walk', to: 143, cam: 139 }))
          else {
            const a = this.room.actor('you')
            if (a) {
              a.speed = 104
              a.tx = BIG[r]
            }
          }
        })
        this.offs.push(off)
      }
    }
    if (from === r) lift()
    else this.card.walk(r, SPOT[r], lift, null)
  }

  /**
   * Back from a room to the card: the move backwards. `leaving` is told as
   * it starts, `done` once home has settled, the frame after the move ends.
   */
  back(done: () => void, leaving: () => void = () => {}): void {
    if (this.going) return
    if (this.v !== 'room') {
      this.show('home')
      leaving()
      done()
      return
    }
    this.going = true
    this.cardScene()
    this.card.on = true
    this.card.frame(this.clock.now)
    leaving()
    this.move.go(0, () => {
      /* home comes the frame after the move ends, so the move's own frames lay nothing out */
      const off = this.clock.add(() => {
        off()
        this.going = false
        this.hushed = false
        this.made = null
        this.keepTime(true)
        this.setView('home')
        this.move.settle()
        this.move.set(0)
        this.els.page.style.opacity = ''
        done()
      })
      this.clock.kick()
    })
  }

  /** Ends the walk where it was going, or takes the move to its end: a click, or a key. */
  skip(): boolean {
    if (!this.going) return false
    if (this.card.walking() && !this.move.on) this.card.endWalk()
    else this.move.skip()
    return true
  }

  /* ---------- arriving, and the tour ---------- */

  /** Calls `fn` once, `ms` from now on the clock. */
  private after(ms: number, fn: () => void): void {
    const due = this.clock.now + ms
    const off = this.clock.add((now) => {
      if (now < due) return
      off()
      fn()
    })
    this.offs.push(off)
  }

  /**
   * The grey one in the quarters takes its colour: that is Dot. It builds,
   * glad, and hops; `atOnce`, it simply has it.
   */
  colour(atOnce: boolean): void {
    const a = this.card.actor('you')
    if (!a || !a.clone) return
    a.look = this.look
    a.clone = undefined
    this.card.kick()
    if (atOnce || this.clock.still) return
    a.build = this.card.now
    a.eyes = 'glad'
    this.after(800, () => {
      a.build = null
      startMove(a, 'hop', this.card.now)
    })
    this.after(1700, () => (a.eyes = null))
  }

  /** Every standard agent starts at once. */
  jolt(): void {
    this.card.set({ jolt: this.card.now + 360 })
  }

  /**
   * The tour: a room lit by its outline, and Dot walking there; the room
   * with no job, wherever the standard agents are now. None puts it out.
   */
  tour(room: AppRoom | 'standard' | null): void {
    if (this.card.walking()) this.card.endWalk()
    if (!room) {
      this.card.set({ hover: null })
      return
    }
    const lit: RoomId = room === 'standard' ? tourRoom(this.card) : room
    const x = room === 'standard' ? 40 : SPOT[room]
    this.card.set({ hover: lit })
    const a = this.card.actor('you')
    const there = a && a.room === lit && Math.abs((a.ox ?? 0) + a.x - (ox(lit) + x)) < 2
    if (a && !there) this.card.walk(lit, x, null, null)
    if (room !== 'standard') this.at = room
  }

  /**
   * Arriving's moments, one a screen: the ship at work; the room Standard
   * Co.'s agents are in now, lit by its outline; the grey one in the
   * quarters; its colour coming up; its quarters lit.
   */
  arriving(step: number): void {
    const lit: RoomId | null = step === 1 ? tourRoom(this.card) : step >= 2 ? 'quarters' : null
    this.card.set({ hover: lit })
    if (step >= 3) this.colour(step > 3)
    const on = step >= 4
    if (!!this.card.card.lights.quarters !== on) {
      this.card.set({ lights: { ...this.card.card.lights, quarters: on }, lightAt: { ...this.card.card.lightAt, quarters: this.card.now } })
    }
  }

  /** Signed in or out: a lead in the card's bracket, which seats and lights as it comes. */
  signed(on: boolean): void {
    if (this.card.card.signed === on) return
    this.card.set({ signed: on, signedAt: on ? this.clock.now : null })
  }
}
