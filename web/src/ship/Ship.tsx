// kelve's screens, on the ship (art.ts): the top of the page, the card and
// the room that lifts off it, the four rooms named under the card, and the
// page for the address: home's, arriving and the tour, a room's, or
// settings.
//
// An address shows its screen at once. Going to a room from home (a name, or
// the room on the card) is the walk and the move; its address follows once
// the room has settled. Escape, the way back at the top, or a click on the
// room's picture goes home the same way backwards.

import { type MouseEvent, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { flushSync } from 'react-dom'
import type { Me, PersonaView } from '../api/types'
import { DOT, drawnLook, look, type AppRoom } from '../art'
import { useLoad } from '../useLoad'
import { Header, type Way } from '../Header'
import { hrefOf, pathOf, ROOM_NAMES, ROOMS, roomRoute, type Route } from '../routes'
import { Settings } from '../screens/Settings'
import { useScreenKeys } from '../ui/keys'
import { TopSlots, type Slots } from '../ui/TopBar'
import { Arriving } from './Arriving'
import { Home } from './Home'
import { ShipArt, type View } from './art'
import { ShipContext } from './context'
import '../styles/ship.css'

declare global {
  interface Window {
    /** The ship, in the example, for its tests. */
    __ship?: ShipArt
  }
}

const keyOf = (r: Route) => JSON.stringify(r)

/** The ship's view for a screen. */
function viewOf(r: Route): View {
  switch (r.screen) {
    case 'home':
      return 'home'
    case 'arrive':
    case 'tour':
      return 'arrive'
    case 'settings':
      return 'bare'
    case 'room':
      return r.page.bare ? 'bare' : 'room'
  }
}

const roomOf = (r: Route): AppRoom | undefined => (r.screen === 'room' ? r.room : undefined)

export function Ship({ route, me, example }: { route: Route; me: Me; example?: boolean }) {
  const els = {
    root: useRef<HTMLDivElement>(null),
    box: useRef<HTMLDivElement>(null),
    card: useRef<HTMLDivElement>(null),
    hot: useRef<HTMLDivElement>(null),
    pic: useRef<HTMLDivElement>(null),
    room: useRef<HTMLDivElement>(null),
    inner: useRef<HTMLDivElement>(null),
    cv: useRef<HTMLCanvasElement>(null),
    rv: useRef<HTMLCanvasElement>(null),
    wv: useRef<HTMLCanvasElement>(null),
    nav: useRef<HTMLElement>(null),
    page: useRef<HTMLDivElement>(null),
  }
  const [ship, setShip] = useState<ShipArt>()
  const [shown, setShown] = useState(route)
  const [see, setSee] = useState<string | null>(null)
  // The top bar's places a page fills (ui/TopBar.tsx).
  const [slots, setSlots] = useState<Slots>({ meta: null, acts: null })
  const slotRefs = useRef({
    meta: (el: HTMLElement | null) => setSlots((s) => (s.meta === el ? s : { ...s, meta: el })),
    acts: (el: HTMLElement | null) => setSlots((s) => (s.acts === el ? s : { ...s, acts: el })),
  }).current
  /** A walk or a move is putting a screen on the page: its address follows. */
  const moving = useRef(false)
  const signedIn = me.account.signedIn

  useLayoutEffect(() => {
    const e = Object.fromEntries(Object.entries(els).map(([k, r]) => [k, r.current])) as unknown as ConstructorParameters<typeof ShipArt>[0]
    const s = new ShipArt(e, { look: look(DOT), signed: signedIn, onSee: setSee })
    setShip(s)
    // The example's tests reach the ship, to know when it's still.
    if (example) window.__ship = s
    return () => {
      s.dispose()
      if (window.__ship === s) delete window.__ship
    }
    // The ship is made once; what changes is told to it.
  }, [])

  // The agent as the persona has it: its look, and its name, once it has one.
  const persona = useLoad<PersonaView>('/api/persona', ['persona']).data
  const drawn = persona?.look
  useEffect(() => ship?.setLook(drawn ? drawnLook(drawn) : look(DOT)), [ship, drawn])
  const name = persona?.name ?? ''

  // Signed in or out: the card's lead comes or goes.
  useEffect(() => ship?.signed(signedIn), [ship, signedIn])

  // An address shows its screen at once, unless a move is putting it there.
  const routeKey = keyOf(route)
  useEffect(() => {
    if (!moving.current) setShown(route)
    // The route is the same route while its key is.
  }, [routeKey])
  const shownKey = keyOf(shown)
  useLayoutEffect(() => {
    if (ship && !moving.current) ship.show(viewOf(shown), roomOf(shown))
  }, [ship, shownKey])

  const go = (r: Route) => {
    const href = hrefOf(pathOf(r), example)
    if (location.hash !== href) location.hash = href
  }
  /** To a room, as a person goes: the walk, then the move; a room whose page has the window to itself, then that. */
  const travel = (room: AppRoom) => {
    if (!ship || ship.busy()) return
    const to = roomRoute(room)
    moving.current = true
    ship.go(
      room,
      () => flushSync(() => setShown(to)),
      () => {
        moving.current = false
        if (viewOf(to) === 'bare') ship.show('bare', room)
        go(to)
      },
    )
  }
  /** Home from a room: the move backwards. From anywhere else, at once. */
  const home = () => {
    if (!ship || ship.busy()) return
    if (ship.view() !== 'room') return go({ screen: 'home' })
    moving.current = true
    ship.back(() => {
      moving.current = false
      flushSync(() => setShown({ screen: 'home' }))
      go({ screen: 'home' })
    })
  }

  // A click while Dot walks ends the walk; one while the room moves ends the move.
  useEffect(() => {
    const skip = (e: globalThis.MouseEvent) => {
      if (!ship?.skip()) return
      e.preventDefault()
      e.stopPropagation()
    }
    document.addEventListener('click', skip, true)
    return () => document.removeEventListener('click', skip, true)
  }, [ship])

  // Escape: ends a walk or a move, and goes back a step. A page that uses it first keeps it.
  useScreenKeys((k) => {
    if (!ship) return false
    if (ship.skip()) return true
    if (k.key !== 'esc' || k.writing) return false
    const back = shown.screen === 'room' ? shown.page.way?.(shown.params) : undefined
    if (back) location.hash = hrefOf(back.to, example)
    else if (shown.screen === 'room' && shown.page.bare) go(roomRoute(shown.room))
    else if (shown.screen === 'room' || shown.screen === 'settings') home()
    else return false
    return true
  })

  const choose = (room: AppRoom) => (e: MouseEvent) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.button !== 0) return
    e.preventDefault()
    travel(room)
  }
  const back = (e: MouseEvent) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.button !== 0) return
    e.preventDefault()
    home()
  }
  const way: Way =
    shown.screen === 'home' ? { to: 'settings' }
    : shown.screen === 'arrive' || shown.screen === 'tour' ? null
    : shown.screen === 'room' && shown.page.way ? shown.page.way(shown.params)
    : shown.screen === 'room' && shown.page.bare ? { to: pathOf(roomRoute(shown.room)), name: ROOM_NAMES[shown.room] }
    : { to: '', name: 'Home', onClick: back }

  return (
    <div className="app ship" ref={els.root} data-view="home">
      <Header way={way} example={example} slots={slotRefs} />
      <main className="ship-main">
        <div className="art-box ship-box" ref={els.box}>
          <div className="art-layer art-card" ref={els.card}>
            <canvas ref={els.cv} role="img" aria-label="The card: six rooms, cut away" />
            <div className="ship-hot" ref={els.hot}>
              {ROOMS.map((r) => (
                <a key={r} href={hrefOf(r, example)} data-go={r} tabIndex={-1} aria-label={ROOM_NAMES[r]} title={ROOM_NAMES[r]} onClick={choose(r)} />
              ))}
            </div>
          </div>
          <div className="art-layer art-pic" ref={els.pic}>
            <div className="art-room" ref={els.room} onClick={shown.screen === 'room' ? back : undefined}>
              <div className="art-room-in" ref={els.inner}>
                <canvas ref={els.rv} role="img" aria-label="The room" />
                <canvas ref={els.wv} role="img" aria-label="The sandbox" />
              </div>
            </div>
          </div>
          <nav className="ship-places" ref={els.nav} aria-label="The rooms">
            {ROOMS.map((r) => (
              <a key={r} href={hrefOf(r, example)} data-go={r} onClick={choose(r)}>
                <b>{ROOM_NAMES[r]}</b>
              </a>
            ))}
          </nav>
        </div>
        <div className="ship-page" ref={els.page}>
          {shown.screen === 'home' && <Home me={me} see={see} example={example} />}
          {(shown.screen === 'arrive' || shown.screen === 'tour') && ship && (
            <Arriving key={shown.screen} ship={ship} name={name} again={shown.screen === 'tour'} toured={me.toured} example={example} done={(skipped) => (skipped && shown.screen === 'tour' ? go({ screen: 'home' }) : travel('sim'))} />
          )}
          {shown.screen === 'room' && (
            <ShipContext.Provider value={ship}>
              <TopSlots.Provider value={slots}>
                <shown.page.Page room={shown.room} params={shown.params} example={example} />
              </TopSlots.Provider>
            </ShipContext.Provider>
          )}
          {shown.screen === 'settings' && <Settings section={shown.section} me={me} example={example} />}
        </div>
      </main>
    </div>
  )
}
