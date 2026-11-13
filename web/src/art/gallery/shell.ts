// A small stand-in for kelve's screens, for the gallery and its tests: home
// (the card, with the four rooms named under it), a room on the side of its
// page, and a file in a frame as wide as the window, with the room's picture
// in a place made for it beside the file. It places things as n-ship does
// (its `fit`), and goes between them as n-ship does: the walk across the
// card, then move A, and back.
//
// It measures every placement against the layout the incoming view will
// have: the view's mode is put on the page first, and only then is anything
// measured (n-ship once measured a list while the page was still laid out
// for the wider file it was leaving, and everything snapped 12 pixels when
// home settled).

import { BIG, clipFor, DOOR, floorOf, GREY_LOOK, Move, SPOT, VIEW, look as lookOf, mountCard, mountRoom, mountWorkshop, ox, type AppRoom, type Clock, type LookKey, type Places, type Stage, type Workshop } from '../index'

export type Mode = 'home' | 'list' | 'file'
const NAME: Record<AppRoom, string> = { quarters: 'Quarters', sim: 'Sandbox', port: 'Outside', log: 'Log' }
const ROOMS: AppRoom[] = ['quarters', 'sim', 'port', 'log']
const clamp = (v: number) => Math.max(0, Math.min(1, v))

export interface Shell {
  readonly root: HTMLElement
  readonly move: Move
  readonly card: Stage
  readonly room: Stage
  readonly ws: Workshop
  mode(): Mode
  at(): AppRoom
  busy(): boolean
  /** Makes a room ready, unseen, as pointing at its name does. */
  ready(room: AppRoom): void
  /** Goes to a room: the walk, then the move (or the move alone). */
  go(room: AppRoom, o?: { walk?: boolean }): Promise<void>
  /** Opens the room's file, in its frame (the sandbox's and the log's). */
  open(): void
  /** Back a step: a file to its list, or a list home. */
  back(): Promise<void>
  dispose(): void
}

export function mountShell(el: HTMLElement, clock: Clock, o: { look: LookKey; hour: number }): Shell {
  el.innerHTML = `<div class="ag-shell" data-mode="home">
    <div class="art-box ag-box">
      <div class="art-layer art-card"><canvas aria-label="The card: six rooms, cut away" role="img"></canvas></div>
      <div class="art-layer art-pic"><div class="art-room"><div class="art-room-in"><canvas class="ag-rv" role="img" aria-label="The room"></canvas><canvas class="ag-wv" role="img" aria-label="The sandbox"></canvas></div></div></div>
      <nav class="ag-places" aria-label="The rooms">${ROOMS.map((r) => `<a href="#" data-go="${r}">${NAME[r]}</a>`).join('')}</nav>
    </div>
    <section class="ag-page"></section>
  </div>`
  const root = el.querySelector<HTMLElement>('.ag-shell')!, box = root.querySelector<HTMLElement>('.ag-box')!, page = root.querySelector<HTMLElement>('.ag-page')!
  const cardL = root.querySelector<HTMLElement>('.art-card')!, picL = root.querySelector<HTMLElement>('.art-pic')!, roomEl = root.querySelector<HTMLElement>('.art-room')!, inner = root.querySelector<HTMLElement>('.art-room-in')!
  const cv = cardL.querySelector('canvas')!, rv = root.querySelector<HTMLCanvasElement>('.ag-rv')!, wv = root.querySelector<HTMLCanvasElement>('.ag-wv')!, nav = root.querySelector<HTMLElement>('.ag-places')!
  let mode: Mode = 'home', at: AppRoom = 'quarters', to: AppRoom = 'quarters', busy = false, hushed = false, made: AppRoom | null = null
  const card = mountCard(cv, { look: o.look, at, hour: o.hour }, clock)
  const room = mountRoom(rv, 'quarters', { env: card.card, look: o.look, clock })
  const ws = mountWorkshop(wv, { look: o.look, clock, init: { 'std.on': 1, 'std.x': 96 } })
  room.on = false
  ws.on = false

  /* ---------- where things go: n-ship's `fit` ---------- */
  const homeGeo = () => {
    const boxW = box.clientWidth, vh = window.innerHeight
    const zC = Math.max(1, Math.min(Math.floor(Math.min(boxW, 1100) / 320), Math.floor((vh * 0.56) / VIEW.h)))
    const zR = Math.max(3, Math.min(Math.floor(boxW / 226), Math.floor((vh * 0.56) / 72)))
    return { boxW, vh, zC, homeH: Math.max(VIEW.h * zC, 72 * zR) + 4 * zR }
  }
  /** Where everything is, for the page as it is laid out now. */
  const measure = (): Places => {
    const { boxW, vh, zC, homeH } = homeGeo()
    const cardAt = { x: Math.round((boxW - VIEW.w * zC) / 2), y: Math.round((homeH - VIEW.h * zC) / 2), z: zC }
    const slot = page.querySelector<HTMLElement>('.ag-slot')
    if (mode === 'file' && slot) {
      const z = slot.clientWidth >= 500 ? 4 : 3, vw = Math.min(122, Math.floor((slot.clientWidth - 2 * z - 24) / z)), pw = vw * z, ph = 72 * z
      const b = box.getBoundingClientRect(), r = slot.getBoundingClientRect()
      return { card: cardAt, room: to, pic: { x: Math.round(r.left - b.left + (r.width - pw) / 2), y: Math.round(r.top - b.top + z + 12), w: pw, h: ph } }
    }
    const z = boxW >= 1180 && vh >= 680 ? 4 : 3, vw = Math.min(122, Math.floor(boxW / z)), pw = vw * z, ph = 72 * z, gap = z === 4 ? 56 : 40
    const x0 = Math.max(z, Math.round((boxW - (pw + gap + 640)) / 2))
    return { card: cardAt, room: to, pic: { x: x0, y: z + 12, w: pw, h: ph } }
  }
  /** Sizes the pictures for where they go: before anything moves. */
  const size = (p: Places) => {
    const z = Math.round(p.pic.h / 72), vw = Math.round(p.pic.w / z)
    roomEl.style.setProperty('--z', String(z))
    roomEl.classList.toggle('real', mode === 'file' && to === 'log')
    if (to === 'sim' || (mode === 'file' && to === 'log')) {
      ws.size(vw)
      wv.style.width = `${p.pic.w}px`
      wv.style.height = `${72 * z}px`
      wv.style.display = 'block'
      rv.style.display = 'none'
    } else {
      room.size(vw, 72, 0)
      rv.style.width = `${p.pic.w}px`
      rv.style.height = `${p.pic.h}px`
      rv.style.display = 'block'
      wv.style.display = 'none'
    }
    page.style.setProperty('--side', `${p.pic.x + p.pic.w + (z === 4 ? 56 : 40)}px`)
  }
  /** Puts a view's mode on the page: its box, its page, its width. Nothing is measured until this is done. */
  const setMode = (m: Mode) => {
    mode = m
    root.dataset.mode = m
    const { homeH } = homeGeo()
    box.style.height = m === 'home' ? `${homeH}px` : '0px'
    nav.style.top = `${homeH}px`
    page.innerHTML =
      m === 'home' ? '' :
      m === 'list' ? `<h1>${NAME[to]}</h1><p>A list, beside the room.</p>${to === 'sim' || to === 'log' ? '<p><button type="button" class="ag-open">Open a file</button></p>' : ''}` :
      `<div class="ag-frame"><div class="ag-file">${Array.from({ length: 14 }, (_, i) => `<p>${i + 1}&nbsp;&nbsp;${['read', 'think', 'edit', 'run', 'say'][i % 5]} …</p>`).join('')}</div><aside class="ag-side"><div class="ag-slot"></div><p>What the session was.</p></aside></div>`
    if (m === 'file') page.querySelector<HTMLElement>('.ag-slot')!.style.height = `${72 * 4 + 2 * 4 + 20}px`
  }
  const move = new Move({ card: cardL, pic: picL, room: roomEl, inner }, {
    clock,
    measure,
    onK: (k, mv) => {
      nav.style.opacity = String(hushed ? 0 : clamp(1 - k * 2.5))
      nav.style.visibility = k >= 1 || hushed ? 'hidden' : ''
      if (mv.on) page.style.opacity = String(clamp((k - 0.6) / 0.4))
      card.on = k < 0.999
      const picOn = k > 0.001
      room.on = picOn && rv.style.display !== 'none'
      ws.on = picOn && wv.style.display !== 'none'
    },
  })
  setMode('home')
  move.place(measure())

  /* ---------- going ---------- */
  const ready = (r: AppRoom) => {
    if (busy || mode !== 'home' || made === r) return
    made = r
    to = r
    if (r === 'sim') ws.set({ ...ws.state, 'you.x': at === 'sim' ? 143 : DOOR.sim, 'you.on': 1, 'std.on': 1, 'std.x': 96, cam: 139 })
    else {
      room.scene({ set: r, calm: true, p: {}, actors: [{ id: 'you', look: lookOf(o.look), x: at === r ? BIG[r] : DOOR[r], dir: DOOR[r] > BIG[r] ? -1 : 1, z: 3 }] })
    }
    size(measure())
    /* drawn once now, so nothing is drawn for the first time while things are moving */
    if (r === 'sim') { ws.on = true; ws.render() } else { room.on = true; room.frame(clock.now) }
    move.ready()
  }
  const lift = (done: () => void) => {
    const from = at
    move.go(1, () => { at = to; busy = false; card.cancelWalk(); done() })
    /* a little over half-way, it walks in through the room's door */
    if (from !== to) {
      const t0 = clock.now, off = clock.add((now) => {
        if (now - t0 < 400 * 0.55) return
        off()
        if (to === 'sim') { ws.state['you.x'] = DOOR.sim; ws.play(clipFor(ws.state, { do: 'walk', to: 143, cam: 139 })) }
        else { const a = room.actor('you'); if (a) { a.speed = 104; a.tx = BIG[to as 'quarters' | 'port' | 'log'] } }
      })
    }
  }
  const go = (r: AppRoom, g: { walk?: boolean } = {}) =>
    new Promise<void>((done) => {
      if (busy || mode !== 'home') return done()
      ready(r)
      busy = true
      hushed = true
      move.set(move.k)
      /* the page under the card goes at once, and the box gives up its height as the walk begins */
      setMode('list')
      page.style.opacity = '0'
      size(measure())
      if (g.walk === false || at === r) lift(done)
      else card.walk(r, SPOT[r], () => lift(done), null)
    })
  const open = () => {
    if (busy || mode !== 'list' || (to !== 'sim' && to !== 'log')) return
    setMode('file')
    const p = measure()
    size(p)
    move.place(p)
  }
  const back = () =>
    new Promise<void>((done) => {
      if (busy) return done()
      if (mode === 'file') {
        /* its mode first, then measured: a list is placed for a list's page, never for the file's */
        setMode('list')
        const p = measure()
        size(p)
        move.place(p)
        return done()
      }
      if (mode !== 'list') return done()
      busy = true
      card.scene({ calm: true, p: {}, actors: [{ id: 'you', look: lookOf(o.look), room: at, ox: ox(at), fy: floorOf(at), x: SPOT[at], z: 3 }, card.sc?.actors.find((a) => a.id === 'clone') ?? { id: 'clone', look: GREY_LOOK, clone: true, room: 'sim', ox: ox('sim'), fy: floorOf('sim'), x: 44, z: 1 }] })
      card.on = true
      card.frame(clock.now)
      move.go(0, () => {
        /* home's page comes the frame after the move ends, so the move's own frames lay nothing out */
        const off = clock.add(() => {
          off()
          busy = false
          hushed = false
          made = null
          setMode('home')
          move.settle()
          move.set(0)
          done()
        })
        clock.kick()
      })
    })
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape') { if (move.on) move.skip(); else if (card.walking()) card.endWalk(); else void back() }
    if (e.key === 'Enter' && mode === 'list') open()
  }
  const onClick = (e: MouseEvent) => {
    const t = e.target as HTMLElement
    if (card.walking() && !move.on) { e.preventDefault(); card.endWalk(); return }
    if (move.on) { e.preventDefault(); move.skip(); return }
    const a = t.closest<HTMLElement>('[data-go]')
    if (a) { e.preventDefault(); void go(a.dataset.go as AppRoom) }
    if (t.closest('.ag-open')) open()
    if (t.closest('.art-room') && mode === 'list') void back()
  }
  const onOver = (e: Event) => { const a = (e.target as HTMLElement).closest<HTMLElement>('[data-go]'); if (a) { ready(a.dataset.go as AppRoom); card.set({ hover: a.dataset.go as AppRoom }) } }
  const onOut = () => card.set({ hover: null })
  document.addEventListener('keydown', onKey)
  root.addEventListener('click', onClick)
  nav.addEventListener('pointerover', onOver)
  nav.addEventListener('pointerleave', onOut)
  return {
    root, move, card, room, ws,
    mode: () => mode,
    at: () => at,
    busy: () => busy,
    ready,
    go,
    open,
    back,
    dispose() {
      document.removeEventListener('keydown', onKey)
      move.dispose()
      card.dispose()
      room.dispose()
      ws.dispose()
    },
  }
}
