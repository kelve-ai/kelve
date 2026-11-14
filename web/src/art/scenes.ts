// The scenes kelve's screens put on a stage: home on the card, a room drawn
// large, and the sandbox and a session in the workshop.
// Each mounts on a canvas it's given and hands back what it made, to be told
// what to show and disposed of when the screen goes.

import { GREY_LOOK, lookFrom as lookOf, type Actor, type Look, type LookKey } from './agent'
import { floorOf, freshCard, ox, type AppRoom, type CardState } from './card'
import { theClock, type Clock } from './clock'
import { greyRoom, periodOf, pickHappening, type Happening } from './day'
import { BIG, DOOR, SPOT } from './move'
import { rng } from './pixels'
import { Stage } from './stage'
import { Workshop } from './workshop/stage'
import type { SkinId } from './workshop/room'
import { clipFor, type Way } from './workshop/verbs'
import type { WsState } from './workshop/clip'

/** What the card shows of the person's kelve. */
export interface CardShow {
  /** Dot's look. */
  look: LookKey | Look
  /** The room it is in. */
  at: AppRoom
  /** The hour on the person's computer, and its minutes. */
  hour: number
  minute?: number
  /** What the standard ones are doing (one is picked for the hour if not). */
  hap?: Happening
  /** Off: its lamp goes out and it sleeps. */
  off?: boolean
  /** What it carries home. */
  carry?: string | null
  shelf?: CardState['shelf']
  hatch?: number
  lights?: CardState['lights']
  signed?: boolean
  /** Arriving: grey, like the others, until it takes its colour. */
  grey?: boolean
}

/** Dot on the card as it rests: asleep if off, holding what it carries. */
function rest(o: CardShow): Partial<Actor> {
  return { ...(o.off ? { eyes: 'shut' as const, emote: 'z' as const, emoteUntil: 1e15 } : {}), ...(o.carry ? { hold: o.carry } : {}) }
}

/** What the card state is for what it shows. */
export function cardState(o: CardShow, last: string | null = null, seed = 1): CardState {
  const s = freshCard(lookOf(o.look).col)
  s.hap = o.hap ?? pickHappening(o.hour, last, rng(seed)())
  s.night = periodOf(o.hour) === 'night'
  s.clock = [o.hour, o.minute ?? 0]
  s.off = !!o.off
  s.shelf = o.shelf ?? {}
  s.hatch = o.hatch ?? 0
  s.lights = o.lights ?? {}
  s.signed = !!o.signed
  return s
}

/** Home: the card, Dot in its room, and a standard one in the sandbox. */
export function mountCard(canvas: HTMLCanvasElement, o: CardShow, clock: Clock = theClock()): Stage {
  const st = new Stage(canvas, 'card', { clock, env: cardState(o) })
  st.scene({
    calm: true,
    p: {},
    actors: [
      { id: 'you', look: o.grey ? GREY_LOOK : lookOf(o.look), clone: o.grey || undefined, room: o.at, ox: ox(o.at), fy: floorOf(o.at), x: SPOT[o.at], z: 3, ...rest(o) },
      { id: 'clone', look: GREY_LOOK, clone: true, room: 'sim', ox: ox('sim'), fy: floorOf('sim'), x: 44, z: 1 },
    ],
  })
  return st
}

/** Lights a room by its outline, as the tour does (and as pointing at one does); none, to put it out. */
export function lightRoom(card: Stage, room: CardState['hover']): void {
  card.set({ hover: room })
}

/** The room the tour's first step lights: wherever the standard agents are at this hour. */
export function tourRoom(card: Stage): 'gym' | 'cafe' {
  return card.card.hap ? greyRoom(card.card.hap) : 'gym'
}

/** A room drawn large: the quarters, Outside's room, or the log, with Dot in it. */
export function mountRoom(canvas: HTMLCanvasElement, place: 'quarters' | 'port' | 'log', o: { env: CardState; look: LookKey | Look; off?: boolean; carry?: string | null; clock?: Clock }): Stage {
  const st = new Stage(canvas, 'set', { clock: o.clock, env: o.env })
  st.size(122, 72, 0)
  st.scene({ set: place, calm: true, p: {}, actors: [{ id: 'you', look: lookOf(o.look), x: BIG[place], z: 3, ...rest({ look: o.look, at: 'quarters', hour: 10, off: o.off, carry: o.carry }) }] })
  return st
}

/** Dot waits at the room's door, on the side the card has it, before it walks in. */
export function atDoor(st: Stage, place: 'quarters' | 'port' | 'log'): void {
  const a = st.actor('you')
  if (!a) return
  a.x = a.tx = DOOR[place]
  a.dir = DOOR[place] > BIG[place] ? -1 : 1
  st.kick()
}

/** And walks in, a little quicker than it strolls. */
export function walkIn(st: Stage, place: 'quarters' | 'port' | 'log'): void {
  const a = st.actor('you')
  if (!a || a.x !== DOOR[place]) return
  a.speed = 104
  a.tx = BIG[place]
}

/** The sandbox, or a session's real place: the workshop, with a standard one in it or not. */
export function mountWorkshop(canvas: HTMLCanvasElement, o: { skin?: SkinId; look?: LookKey | Look; init?: WsState; vw?: number; late?: boolean; clock?: Clock } = {}): Workshop {
  const ws = new Workshop(canvas, { clock: o.clock, skin: o.skin, vw: o.vw, look: o.look ? lookOf(o.look) : undefined, init: { 'you.x': 143, cam: 139, ...o.init } })
  ws.late = !!o.late
  return ws
}

/** Dot walks into the sandbox from its door, as it comes from the card. */
export function walkIntoWorkshop(ws: Workshop, way: Way = 'own'): void {
  ws.state['you.x'] = DOOR.sim
  ws.play(clipFor(ws.state, { do: 'walk', to: 143, cam: 139, way }))
}
