// Move A: the room lifts off the card. The card stays exactly where it is
// and dims away; the room starts as exactly its own rectangle on the card
// and grows to its place on the page: one rectangle, one easing (cubic,
// out), 400 ms in and 340 out. Leaving is the same move backwards, eased the
// other way round so it settles into the card.
//
// Why it does not stall (n-ship's notes, kept):
// - Only `transform` and `opacity` change: nothing is laid out, no canvas is
//   resized, and nothing is drawn for the first time while things move.
// - The room is one clipped rectangle from first frame to last: the outer
//   box (`room`) is scaled to the rectangle wanted, and what is in it
//   (`inner`) is scaled back so the picture keeps its shape. It is cropped,
//   never squashed.
// - A room can be made ready before it is asked for (`ready`): its layer is
//   put where the browser paints it though it cannot be seen (opacity
//   0.003), so the first frame of the move has nothing to make.
// - The move's clock starts one frame after it is asked for, after a forced
//   layout: making a room ready costs a layout and a first painting of its
//   page, which fall in the frame after.
// - One clock: the card's characters and the move are moved in the same
//   frame (`Clock`).
//
// Where everything is placed is measured by the screen (`measure`), and
// measured again at the moment the move starts, after the forced layout: so
// it is always measured against the layout the incoming view will have.
// (n-ship measured a list's places while the page was still laid out for
// the wider file it was leaving, and the room and the card snapped 12 pixels
// when home settled. Here a screen applies the incoming view's layout first,
// and the move measures once that layout is in place; `settle` measures once
// more at the end and puts right anything that changed, which should be
// nothing.)

import { SHIP, VIEW, type RoomId } from './card'
import { theClock, type Clock } from './clock'

export interface Rect {
  x: number
  y: number
  w: number
  h: number
}

/** Where things are, in the box both layers stand in, in CSS pixels. */
export interface Places {
  /** The card's layer: its top left, and how many screen pixels to one of its own. */
  card: { x: number; y: number; z: number }
  /** The room being gone to, on the card. */
  room: RoomId
  /** Where the room lands. */
  pic: Rect
  /** The room is large (an episode's, or a room over a page): the card is in the way for longer. */
  large?: boolean
}

/** The four elements a move moves: the card's layer, the room's layer, the room's clip, and what is in it. */
export interface Layers {
  card: HTMLElement
  pic: HTMLElement
  room: HTMLElement
  inner: HTMLElement
}

export interface MoveOptions {
  clock?: Clock
  /** Measures where things are now: called when a move starts, after the page is laid out. */
  measure: () => Places
  /** In and out, in milliseconds. */
  ms?: readonly [number, number]
  /**
   * Called every frame with where the move is, 0 at home and 1 in the room:
   * for a screen's own fades. Fade only elements with `will-change: opacity`:
   * otherwise opacity crossing 1 costs a layout, mid-move.
   */
  onK?: (k: number, m: Move) => void
}

const clamp = (v: number) => Math.max(0, Math.min(1, v))
const out3 = (p: number) => 1 - Math.pow(1 - p, 3)
const mix = (a: number, b: number, e: number) => a + (b - a) * e
/* a size or a place, written only when it changes: writing the same again can still cost a layout */
const px = (el: HTMLElement, prop: 'left' | 'top' | 'width' | 'height', v: number) => {
  const s = `${v}px`
  if (el.style[prop] !== s) el.style[prop] = s
}

/** The room's rectangle on the card, in the box. */
export function roomOnCard(p: Places): Rect {
  const r = SHIP.rooms[p.room], z = p.card.z
  return { x: p.card.x + (r.x - VIEW.x) * z, y: p.card.y + (r.y - VIEW.y) * z, w: r.w * z, h: 40 * z }
}

export class Move {
  /** Where it is: 0 at home, 1 in the room. */
  k = 0
  /** Moving now. */
  on = false
  /** The room is ready to come: painted, though it cannot be seen, until it has come and gone. */
  private readied = false
  /** The places it was last measured to. */
  places: Places
  private from = 0
  private to = 0
  private t0: number | null = null
  private lead = 0
  private ms = 0
  private done: (() => void) | null = null
  private readonly clock: Clock
  private readonly layers: Layers
  private readonly opts: MoveOptions
  private readonly off: () => void

  constructor(layers: Layers, o: MoveOptions) {
    this.layers = layers
    this.opts = o
    this.clock = o.clock ?? theClock()
    this.places = o.measure()
    this.place(this.places)
    this.off = this.clock.add((now) => this.tick(now))
  }

  dispose(): void {
    this.off()
  }

  /** Puts the layers where `p` says, at once, keeping where the move is. */
  place(p: Places): void {
    this.places = p
    const { card, pic } = this.layers
    const z = p.card.z
    px(card, 'left', p.card.x)
    px(card, 'top', p.card.y)
    px(card, 'width', VIEW.w * z)
    px(card, 'height', VIEW.h * z)
    px(pic, 'left', p.pic.x)
    px(pic, 'top', p.pic.y)
    px(pic, 'width', p.pic.w)
    px(pic, 'height', p.pic.h)
    this.set(this.k)
  }

  /** Measures again, and puts right anything that moved. */
  settle(): void {
    const p = this.opts.measure()
    if (JSON.stringify(p) !== JSON.stringify(this.places)) this.place(p)
  }

  /** Makes the room ready to come: painted, though it cannot be seen. */
  ready(): void {
    if (this.on || this.k > 0) return
    this.readied = true
    this.layers.pic.style.visibility = 'visible'
    this.layers.pic.style.opacity = '0.003'
  }

  /** Places everything at `k`, in one frame, by transform and opacity only. */
  set(k: number): void {
    this.k = k
    const { card, pic, room, inner } = this.layers, p = this.places
    const R0 = roomOnCard(p), R1 = p.pic, c1 = [R1.x + R1.w / 2, R1.y + R1.h / 2]
    const back = this.on && this.to < this.from
    let cardO = 1, picT = 'none', roomT = 'none', inT = 'none', picO = 0
    if (k >= 1) {
      cardO = 0
      picO = 1
    } else {
      /* leaving is the same move backwards, so it eases the other way round */
      const e = back ? 1 - out3(1 - k) : out3(k)
      const cx = mix(R0.x + R0.w / 2, c1[0], e), cy = mix(R0.y + R0.h / 2, c1[1], e), w = mix(R0.w, R1.w, e), h = mix(R0.h, R1.h, e)
      const sx = w / R1.w, sy = h / R1.h
      picT = `translate(${cx - c1[0]}px, ${cy - c1[1]}px)`
      roomT = `scale(${sx}, ${sy})`
      inT = `scale(${sy / sx}, 1)`
      cardO = 1 - clamp(k / (p.large ? 0.8 : 0.62))
      picO = clamp(k / 0.08)
    }
    const cardOn = cardO > 0.004, picOn = k > 0.001
    /* a room made ready stays painted, unseen, through the walk: hidden, the browser would drop its layer and paint it for the first time as the move starts (n-ship did, for a quarter of a second, after a walk) */
    if (!picOn && this.readied) picO = 0.003
    card.style.opacity = String(cardO)
    card.style.visibility = cardOn ? 'visible' : 'hidden'
    pic.style.transform = picT
    room.style.transform = roomT
    inner.style.transform = inT
    pic.style.opacity = String(picO)
    pic.style.visibility = picOn || this.readied ? 'visible' : 'hidden'
    this.opts.onK?.(k, this)
  }

  /** Goes to the room (1) or home (0); `done` once there. Under reduced motion it is there at once. */
  go(to: 0 | 1, done?: () => void): void {
    /* the page is laid out now, for the view that is coming, and measured as it will be */
    void this.layers.card.parentElement?.offsetHeight
    const p = this.opts.measure()
    this.from = this.k
    this.to = to
    this.done = done ?? null
    this.place(p)
    if (this.clock.still) {
      this.on = false
      if (to === 0) this.readied = false
      this.set(to)
      const d = this.done
      this.done = null
      d?.()
      return
    }
    this.on = true
    this.t0 = null
    this.lead = 1
    this.ms = to === 1 ? (this.opts.ms ?? [400, 340])[0] : (this.opts.ms ?? [400, 340])[1]
    this.clock.kick()
  }

  /** Takes a move straight to its end: a click, or any key. */
  skip(): void {
    if (this.on) {
      this.lead = 0
      this.t0 = -1e9
    }
  }

  private tick(now: number): void {
    if (!this.on) return
    if (this.lead > 0) {
      this.lead--
      return
    }
    if (this.t0 == null) this.t0 = now
    const q = this.ms ? Math.min(1, (now - this.t0) / this.ms) : 1
    this.set(this.from + (this.to - this.from) * q)
    if (q >= 1) {
      this.on = false
      if (this.to === 0) this.readied = false
      const d = this.done
      this.done = null
      d?.()
    }
  }
}

/** How a room on the card is drawn large: the doors and where Dot stands, for the walk in. */
export const SPOT: Record<'quarters' | 'sim' | 'port' | 'log', number> = { quarters: 22, sim: 29, port: 30, log: 35 }
/** Where Dot stands in a room drawn large, and where it roams. */
export const BIG: Record<'quarters' | 'port' | 'log', number> = { quarters: 40, port: 66, log: 60 }
export const ROAM: Record<'quarters' | 'sim' | 'port' | 'log', [number, number]> = { quarters: [12, 30], sim: [22, 33], port: [8, 40], log: [24, 37] }
export const ROAM_BIG: Record<'quarters' | 'port' | 'log', [number, number]> = { quarters: [26, 62], port: [60, 80], log: [28, 66] }
/** Where each room's door is, as the card has it: the quarters' and the sandbox's on the right, Outside's and the log's on the left. */
export const DOOR: Record<'quarters' | 'sim' | 'port' | 'log', number> = { quarters: 113, port: -5, log: -5, sim: 213 }
