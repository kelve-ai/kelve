// Every scene of the art, for the gallery (#/example/art): each mounts into
// an element on the page's one clock, and hands back how to take it down.
// Moving, they loop; on a stopped clock they are drawn at a moment the
// gallery steps the clock to, the same every time.

import {
  cardState, Clock, clipFor, COLOURS, DOT, drawAgent, drawBubble, drawPerson, FLOOR, FLOW_VERBS, GREY_LOOK, happening, lightRoom, look, MEANS, mountCard, mountRoom, mountWorkshop,
  MOVE_NAMES, PAL, player, ROAM, ROAM_BIG, SPOT, Stage, startMove, tourRoom, walkIntoWorkshop, type Actor, type AppRoom, type CardShow, type Emote, type Arm, type Way, type WsState, type SkinId,
} from '../index'
import { rng, use } from '../pixels'
import { PEOPLE, SESSION, STREET } from './fixtures'
import { mountShell, type Shell } from './shell'

export interface Ctx {
  clock: Clock
  /** Drawn at a moment, not moving: some scenes show their key moment rather than their start. */
  stopped: boolean
  /** What a test can reach. */
  handles: Record<string, unknown>
}
export interface GalleryScene {
  id: string
  title: string
  line: string
  mount(el: HTMLElement, c: Ctx): () => void
}

/* ---------- small helpers ---------- */
/** A canvas `w` by `h` pixels of art, shown `z` screen pixels to one. */
function pxCanvas(parent: HTMLElement, w: number, h: number, z: number, label: string): HTMLCanvasElement {
  const c = document.createElement('canvas')
  c.className = 'art-px'
  c.width = w
  c.height = h
  c.style.width = `${w * z}px`
  c.style.height = `${h * z}px`
  c.setAttribute('role', 'img')
  c.setAttribute('aria-label', label)
  parent.appendChild(c)
  return c
}
/** A room's frame, `w` by `h` pixels of art at `z`, with a canvas in it. */
function framed(parent: HTMLElement, w: number, h: number, z: number, label: string, cls = ''): HTMLCanvasElement {
  const hold = document.createElement('div')
  hold.className = 'ag-hold'
  hold.style.padding = `${z * 2}px`
  const room = document.createElement('div')
  room.className = `art-room ${cls}`
  room.style.setProperty('--z', String(z))
  room.style.width = `${w * z}px`
  room.style.height = `${h * z}px`
  hold.appendChild(room)
  parent.appendChild(hold)
  const c = pxCanvas(room, w, h, z, label)
  c.style.position = 'absolute'
  return c
}
/** Every `ms` on the clock, from `first`. */
function every(clock: Clock, ms: number, fn: (n: number) => void, first = ms): () => void {
  let due = clock.now + first, n = 0
  return clock.add((now) => {
    while (now >= due) {
      fn(n++)
      due += ms
    }
  })
}
const all = (...offs: Array<() => void>) => () => offs.forEach((f) => f())

/** The way out's shutter, going up and coming down every three seconds, and its lamp catching once it's up. */
function shutter(st: Stage, clock: Clock): () => void {
  const p = st.sc!.p
  let from = 0, to = 0, t0 = -1e9
  p.hatch = 0
  return all(
    every(clock, 3000, () => { from = Number(p.hatch); to = to ? 0 : 1; t0 = clock.now }, 600),
    clock.add((now) => {
      const k = Math.min(1, (now - t0) / 700), was = Number(p.hatch)
      p.hatch = from + (to - from) * (k < 0.5 ? 4 * k * k * k : 1 - Math.pow(-2 * k + 2, 3) / 2)
      if (p.hatch >= 0.9 && was < 0.9) p.hatchAt = now
    }),
  )
}

/** The card, as home shows it, roaming its room. */
function card(el: HTMLElement, c: Ctx, o: CardShow, z = 3, roam = true): { st: Stage; off: () => void } {
  const st = mountCard(pxCanvas(el, 316, 134, z, 'The card: six rooms, cut away'), o, c.clock)
  const r = rng(9)
  const off = roam
    ? every(c.clock, 4600, () => {
        const a = st.actor('you')
        if (a && !o.off && !a.path && !a.move) a.tx = Math.round(ROAM[o.at][0] + r() * (ROAM[o.at][1] - ROAM[o.at][0]))
      }, 2400)
    : () => {}
  return { st, off: all(off, () => st.dispose()) }
}
const cardBox = (el: HTMLElement) => {
  const b = document.createElement('div')
  b.className = 'ag-card'
  el.appendChild(b)
  return b
}

/* ---------- the scenes ---------- */
export const SCENES: GalleryScene[] = [
  {
    id: 'card',
    title: 'The card',
    line: 'Home, at ten in the morning: Dot in its quarters, the standard agents at leg day.',
    mount(el, c) {
      const { off } = card(cardBox(el), c, { look: DOT, at: 'quarters', hour: 10, hap: happening('legs') })
      return off
    },
  },
  {
    id: 'card-day',
    title: 'The routine by the hour',
    line: 'Breakfast, the lunch queue, a birthday that is everyone’s, and night in the pods with Dot switched off.',
    mount(el, c) {
      const grid = document.createElement('div')
      grid.className = 'ag-grid2'
      el.appendChild(grid)
      const ones: Array<[CardShow, string]> = [
        [{ look: DOT, at: 'quarters', hour: 7, hap: happening('breakfast') }, 'breakfast'],
        [{ look: { s: 5, c: 2, e: 1 }, at: 'sim', hour: 12, hap: happening('lunch-queue') }, 'lunch'],
        [{ look: { s: 9, c: 4, e: 2 }, at: 'log', hour: 16, hap: happening('birthday') }, 'birthday'],
        [{ look: DOT, at: 'quarters', hour: 23, minute: 40, hap: happening('dream'), off: true }, 'night'],
      ]
      return all(...ones.map(([o]) => card(cardBox(grid), c, o, 2).off))
    },
  },
  {
    id: 'card-kept',
    title: 'What the card keeps',
    line: 'Signed in, a lead in the bracket; lamps by the rooms with something new; the hatch ajar after a trip; a menu on the shelf and the wrench in hand; wet footprints.',
    mount(el, c) {
      const { st, off } = card(cardBox(el), c, { look: DOT, at: 'quarters', hour: 15, hap: happening('menu'), signed: true, lights: { sim: true, log: true, port: true }, shelf: { menu: true }, hatch: 0.32, carry: 'wrench' })
      st.set({ foot: true })
      return off
    },
  },
  {
    id: 'card-tour',
    title: 'The tour',
    line: 'One room lit at a time by its outline, and Dot walking there: the standard agents, the sandbox, the log, the quarters, Outside.',
    mount(el, c) {
      const { st, off } = card(cardBox(el), c, { look: DOT, at: 'quarters', hour: 10, hap: happening('step') }, 3, false)
      const steps: Array<AppRoom | null> = [null, 'sim', 'log', 'quarters', 'port']
      const show = (n: number) => {
        const s = steps[n % steps.length], room = s ?? tourRoom(st)
        if (st.walking()) st.endWalk()
        lightRoom(st, room)
        st.walk(room, s ? SPOT[s] : 40, null, null)
      }
      show(0)
      return all(off, every(c.clock, 2800, (n) => show(n + 1)))
    },
  },
  {
    id: 'card-walk',
    title: 'The walk',
    line: 'From the quarters to Outside, by the lift, past the cafeteria at lunch: they all wave. Then back.',
    mount(el, c) {
      const { st, off } = card(cardBox(el), c, { look: DOT, at: 'quarters', hour: 13, hap: happening('lunch') }, 3, false)
      let there = false
      const go = () => { st.walk(there ? 'quarters' : 'port', there ? SPOT.quarters : SPOT.port, null, null); there = !there }
      go()
      return all(off, every(c.clock, 4200, go))
    },
  },
  {
    id: 'characters',
    title: 'Dot and the others',
    line: 'Every look; every small move (hop, perk, start, tilt, rock, nod, land, stretch); what it means over its head; arms and what a hand holds; the standard ones, and people.',
    mount(el, c) {
      const W = 232, Hh = 152, cv = framed(el, W, Hh, 4, 'Every look, pose and expression')
      const g = cv.getContext('2d')!
      const rowA = SHAPES_ROW(), rowB = MOVE_NAMES.map((_name, i): Actor => ({ look: look(DOT), x: 6 + i * 24, seed: i * 300 }))
      const emotes: Emote[] = ['?', '!', '…', '✓', '♥', '♪', 'z']
      const rowC: Actor[] = [...emotes.map((em, i): Actor => ({ look: look({ s: 3, c: i % 8, e: 0 }), x: 6 + i * 24, emote: em, seed: i * 500 })), { look: look(DOT), x: 6 + 7 * 24, eyes: 'glad' }, { look: look(DOT), x: 6 + 8 * 24, walking: true, tWalk0: 0, dir: 1 }]
      const arms: Array<[Arm | null, string | null, boolean]> = [['upL', null, false], ['upR', null, false], ['up2', null, false], ['outL', null, false], ['out2', null, false], ['halfR', null, false], ['upR', null, true], ['upR', 'wrench', false], ['halfR', 'menu', false], ['upR', 'banana', false], ['outR', 'key', false], ['upR', 'cup', false]]
      const rowD = arms.map(([arm, hold, work], i): Actor => ({ look: look(DOT), x: 4 + i * 19, arm, hold, work, workAt: 0, seed: i * 200 }))
      const greys: Actor[] = [
        { look: GREY_LOOK, clone: true, x: 4 }, { look: GREY_LOOK, clone: true, x: 20, walking: true }, { look: GREY_LOOK, clone: true, x: 36 },
        { look: GREY_LOOK, clone: true, x: 52, arm: 'up2', work: true }, { look: GREY_LOOK, clone: true, x: 68, arm: 'outL', hold: 'tray', gaze: -1 }, { look: GREY_LOOK, clone: true, x: 84, eyes: 'shut' },
      ]
      const people: Actor[] = (['none', 'watch', 'pointR', 'pointL', 'up', 'tap'] as const).map((pose, i) => ({ look: GREY_LOOK, x: 108 + i * 18, pose, poseAt: -1e9, h: i % 2 ? PEOPLE.owner : PEOPLE.host }))
      people.push({ look: GREY_LOOK, x: 216, walking: true, h: PEOPLE.host })
      const at = (feet: number, fn: () => void) => { g.save(); g.translate(0, feet - FLOOR); fn(); g.restore() }
      const off = c.clock.add((now) => {
        use(g)
        g.setTransform(1, 0, 0, 1, 0, 0)
        g.fillStyle = PAL.k1
        g.fillRect(0, 0, W, Hh)
        for (const [i, a] of rowA.entries()) { a.blink = (now + i * 700) % 3200 < 120 ? now + 1 : 0; at(26, () => drawAgent(a, now)) }
        for (const [i, a] of rowB.entries()) { const t0 = Math.floor(now / 1800) * 1800; if (!a.move || a.move.t0 !== t0) a.move = { name: MOVE_NAMES[i], t0 }; at(56, () => { drawAgent(a, now) }) }
        for (const a of rowC) {
          if (a.emote) { const t0 = Math.floor(now / 2600) * 2600; if (a.emoteAt !== t0) { a.emoteAt = t0; a.emoteUntil = a.emote === 'z' ? 1e15 : t0 + 2200; const m = MEANS[a.emote]; if (m) startMove(a, m, t0) } if (a.emote === 'z') a.eyes = 'shut' }
          at(88, () => { drawAgent(a, now); drawBubble(a, now, -1e9) })
        }
        for (const a of rowD) at(112, () => drawAgent(a, now))
        for (const a of greys) { a.blink = now % 4200 < 140 ? now + 1 : 0; if (a.x === 36) a.hop = now % 1400 < 360 ? now - (now % 1400) + 360 : 0; at(148, () => drawAgent(a, now)) }
        for (const a of people) at(148, () => drawPerson(a, now))
      })
      return off
    },
  },
  ...(['quarters', 'port', 'log'] as const).map((place): GalleryScene => ({
    id: place === 'port' ? 'outside-room' : place,
    title: place === 'quarters' ? 'The quarters' : place === 'port' ? 'Outside’s room' : 'The log',
    line: place === 'quarters' ? 'Dot’s room, large: its porthole, the shelf of what it has brought home, its bed in its own colours, a lamp that catches.' : place === 'port' ? 'The way out, large: the hatch’s shutter going up, its lamp catching red to green, and the daylight coming in.' : 'Shelves of sessions, a ladder, and a desk with a lamp to read one at.',
    mount(el, c) {
      const env = cardState({ look: DOT, at: 'quarters', hour: 10, shelf: { menu: true, wrench: true } })
      const st = mountRoom(framed(el, 122, 72, 4, `The ${place === 'port' ? 'way out' : place}`), place, { env, look: DOT, clock: c.clock })
      const r = rng(4), a = st.actor('you')
      const offs = [every(c.clock, 4200, () => { if (a && !a.move) a.tx = Math.round(ROAM_BIG[place][0] + r() * (ROAM_BIG[place][1] - ROAM_BIG[place][0])) }, 1500)]
      if (place === 'port') offs.push(shutter(st, c.clock))
      return all(...offs, () => st.dispose())
    },
  })),
  {
    id: 'sandbox',
    title: 'The sandbox',
    line: 'The workshop, a station for each verb: Dot walks in from its door, and a standard one stands by the bench.',
    mount(el, c) {
      const ws = mountWorkshop(framed(el, 224, 72, 4, 'The sandbox'), { look: DOT, clock: c.clock, init: { 'std.on': 1, 'std.x': 96 } })
      walkIntoWorkshop(ws)
      return () => ws.dispose()
    },
  },
  {
    id: 'sandbox-forming',
    title: 'The simulation assembling',
    line: 'Pointing at an area, the room puts itself together for it, a station at a time from the floor up: software, research, planning.',
    mount(el, c) {
      const ws = mountWorkshop(framed(el, 224, 72, 4, 'The sandbox, assembling'), { look: DOT, clock: c.clock })
      const skins: SkinId[] = ['research', 'planning', 'workshop']
      ws.dress('workshop')
      ws.form(1400)
      const off = every(c.clock, 3600, (n) => { ws.dress(skins[n % 3]); ws.form(1400) })
      return all(off, () => ws.dispose())
    },
  },
  {
    id: 'skins',
    title: 'The three areas',
    line: 'The same stations dressed for software, research and planning.',
    mount(el, c) {
      const offs = (['workshop', 'research', 'planning'] as SkinId[]).map((skin) => {
        const ws = mountWorkshop(framed(el, 224, 72, 3, `The sandbox, dressed for ${skin}`), { look: DOT, clock: c.clock, skin, init: { 'you.x': 80, notes: 4, p1: 'new', lamp0: 'g', lamp1: 'g', lamp2: 'r' } })
        return () => ws.dispose()
      })
      return all(...offs)
    },
  },
  ...([false, true] as const).map((late): GalleryScene => ({
    id: late ? 'session-late' : 'session',
    title: late ? 'A session, late' : 'A session’s real place',
    line: late ? 'The same place by lamplight, for a session in the evening.' : 'Where a session happened: the person at the window, their computer, and every verb on real things. A slip from kelve comes down before the run, and the run after it is careful.',
    mount(el, c) {
      const cv = framed(el, 224, 72, 4, 'Where the session happened', 'real')
      const ws = mountWorkshop(cv, { look: DOT, clock: c.clock, skin: 'desk', late })
      const p = player(ws, { steps: SESSION, init: { 'you.x': 143, cam: 139 } }, { rest: (_i, done) => { if (done) again = c.clock.now + 1200 } })
      let again: number | null = null
      const off = c.clock.add((now) => { if (again != null && now >= again) { again = null; p.play(0) } })
      p.play(late ? 4 : 0)
      c.handles[late ? 'sessionLate' : 'session'] = p
      return all(off, () => p.kill(), () => ws.dispose())
    },
  })),
  {
    id: 'street',
    title: 'The street',
    line: 'Where Outside leads, on a Friday evening: the queue at the host’s stand, the book, the board, and the café round the corner.',
    mount(el, c) {
      const z = 5, vw = 174, vh = 96
      const st = new Stage(framed(el, vw, vh, z, 'The street outside', 'street'), 'set', { clock: c.clock })
      st.size(vw, vh, Math.round(FLOOR - vh * 0.6))
      st.card = cardState({ look: DOT, at: 'port', hour: 19 })
      st.scene({ set: 'bistro', p: { ...STREET.props }, cam: 40, actors: STREET.cast(look(DOT)) })
      // The camera goes along the street to the queue and back, and Dot with it.
      const a = st.actor('you')
      const off = every(c.clock, 4200, (n) => {
        st.camT = n % 2 ? 40 : 150
        if (a) a.tx = n % 2 ? 30 : 92
      }, 1200)
      return all(off, () => st.dispose())
    },
  },
  {
    id: 'verbs',
    title: 'The verbs, and four manners',
    line: 'Read, search, edit, run, think, ask, plan, hand and say: yours untrained, careful, quick, and a standard one’s, with no wind-up and no settle.',
    mount(el, c) {
      const ways: Array<Way | 'std'> = ['own', 'careful', 'quick', 'std']
      const grid = document.createElement('div')
      grid.className = 'ag-verbs'
      el.appendChild(grid)
      grid.innerHTML = `<span></span>${ways.map((w) => `<b>${w === 'own' ? 'Untrained' : w === 'std' ? 'Standard Co.' : w === 'careful' ? 'Careful' : 'Quick'}</b>`).join('')}`
      const offs: Array<() => void> = []
      for (const verb of FLOW_VERBS) {
        const label = document.createElement('b')
        label.textContent = verb
        grid.appendChild(label)
        for (const way of ways) {
          const cell = document.createElement('div')
          grid.appendChild(cell)
          const std = way === 'std', init: WsState = { 'you.on': std ? 0 : 1, 'std.on': std ? 1 : 0, 'you.x': 120, 'std.x': 120, cam: 120 }
          const ws = mountWorkshop(pxCanvas(cell, 96, 72, 2, `${verb}, ${way}`), { look: DOT, clock: c.clock, vw: 96, init })
          const step = { do: verb, who: std ? ('std' as const) : ('you' as const), way: std ? undefined : way, lamps: verb === 'run' ? 'gggr' : undefined, n: verb === 'say' ? 2 : undefined }
          const clip = clipFor({ ...ws.state }, step)
          if (c.stopped) ws.pose(clip, clip.marks.key)
          else {
            const loop = () => { ws.set({ ...ws.state, ...init, 'you.x': 120, 'std.x': 120 }); ws.play(clipFor({ ...ws.state }, step), () => { due = c.clock.now + 700 }) }
            let due: number | null = null
            offs.push(c.clock.add((now) => { if (due != null && now >= due) { due = null; loop() } }))
            ws.play(clip, () => { due = c.clock.now + 700 })
          }
          offs.push(() => ws.dispose())
        }
      }
      return all(...offs)
    },
  },
  {
    id: 'move',
    title: 'Move A, between the card and a room',
    line: 'Point at a room’s name and click: Dot walks there, and the room lifts off the card. Escape, or a click on the room, goes back. In the sandbox or the log, Return opens a file in a frame as wide as the window; escape goes back a step.',
    mount(el, c) {
      const sh: Shell = mountShell(el, c.clock, { look: DOT, hour: 10 })
      c.handles.shell = sh
      return () => sh.dispose()
    },
  },
]

/* every look, each in its own colour and eyes */
function SHAPES_ROW(): Actor[] {
  return Array.from({ length: 11 }, (_, i): Actor => ({ look: look({ s: i, c: i % COLOURS.length, e: i % 3 }), x: 4 + i * 20, seed: i * 400 }))
}
