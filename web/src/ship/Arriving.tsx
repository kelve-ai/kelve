// Arriving, and the tour, under the card.
//
// Arriving is five screens over the ship, a line or two each, with Next:
// the ship at work; the room Standard Co.'s agents are in; the grey one in
// the quarters; its colour coming up; its quarters lit. Then naming it, with
// the window to itself (Naming.tsx). Then the tour, on the card: one room
// at a time lights by its outline, the agent walks there, and one line says
// what it is. Return or Next moves on; escape or Skip ends it. Then
// straight into the first task, whose first note begins "Start here."
//
// Settings can show the tour again (#/tour), alone, and it ends at home.
// No overlay, nothing dimmed, no arrows: small squares say where it is.

import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { post } from '../api/client'
import type { Look as Drawn } from '../api/types'
import type { AppRoom } from '../art'
import { ROOM_NAMES } from '../routes'
import { Key } from '../ui/Key'
import { useScreenKeys } from '../ui/keys'
import type { ShipArt as Ship } from './art'
import { Naming } from './Naming'
import { shownInExample } from '../screens/rooms'

/** Arriving's five screens, word for word. */
export const ARRIVING: ReadonlyArray<readonly [string, string]> = [
  ['Agents do the work now.', 'They plan it, build it, and run for hours without you.'],
  ['Standard Co. trained them. One way of thinking, for everyone.', 'How they reason, what they try, when they stop: the same in all of them.'],
  ['Your years of knowing better aren’t in there.', 'What you check first. When you push back. What good looks like.'],
  ['kelve puts them there.', 'Your judgement, in an agent that works the way you would.'],
  ['It’s yours. Not your company’s. Not Standard Co.’s.', 'It goes with you into every agent you use.'],
]

/** The tour's steps: the room lit, and its line. */
export const TOUR: Array<{ room: AppRoom; line: string }> = [
  { room: 'sim', line: 'Show it how you’d do it.' },
  { room: 'log', line: 'Watch it work your way.' },
  { room: 'quarters', line: 'Everything it’s taken from you. Change any of it.' },
  { room: 'port', line: 'Closed, for now.' },
]

/** Where arriving is: a screen of the five, naming, or a step of the tour. */
type At = { manifesto: number } | 'naming' | { tour: number }

/** In the example, where its address asks arriving to be: `?as=arrive-3`, `?as=name`, `?as=tour-2`. */
function shown(example?: boolean): At | null {
  const as = shownInExample(example, 'as') ?? ''
  const m = /^(arrive|tour)-(\d)$/.exec(as)
  if (as === 'name') return 'naming'
  if (!m) return null
  return m[1] === 'arrive' ? { manifesto: Math.min(ARRIVING.length, Number(m[2])) - 1 } : { tour: Math.min(TOUR.length, Number(m[2])) - 1 }
}

function Dots({ n, at }: { n: number; at: number }) {
  return (
    <p className="tdots" aria-hidden="true">
      {Array.from({ length: n }, (_, i) => (
        <i key={i} className={i === at ? 'on' : i < at ? 'was' : undefined} />
      ))}
    </p>
  )
}

export function Arriving({ ship, name, look, again, example, done }: {
  ship: Ship
  /** The agent's name and look, as the person gave them: none yet, before arriving. */
  name: string
  look: Drawn | null
  /** The tour again, from settings: no arriving first. */
  again: boolean
  example?: boolean
  /** Over: into the first task after arriving; home after the tour again. */
  done: () => void
}) {
  const [at, setAt] = useState<At>(() => shown(example) ?? (again ? { tour: 0 } : { manifesto: 0 }))
  const root = useRef<HTMLDivElement>(null)
  const ended = useRef(false)
  const naming = at === 'naming'

  // The card gives way to the lines under it, whatever the window's height.
  useLayoutEffect(() => {
    const el = root.current
    if (!el) return
    const fit = () => ship.fitUnder(el.offsetHeight)
    fit()
    const watch = new ResizeObserver(fit)
    watch.observe(el)
    return () => watch.disconnect()
  }, [ship, naming])

  // Each screen has its moment on the ship; naming has the window to itself.
  const key = JSON.stringify(at)
  useEffect(() => {
    if (at === 'naming') ship.show('bare')
    else if ('manifesto' in at) ship.arriving(at.manifesto)
    else {
      if (ship.view() !== 'arrive') ship.show('arrive')
      ship.colour(true)
      ship.tour(TOUR[at.tour].room)
    }
    // What's shown changes with where arriving is, by its key.
  }, [ship, key])
  useEffect(() => () => ship.tour(null), [ship])

  const end = () => {
    if (ended.current) return
    ended.current = true
    ship.tour(null)
    if (!example && !again) void post('/api/toured').catch(() => {})
    done()
  }
  const next = () => {
    if (at === 'naming') return
    if ('manifesto' in at) setAt(at.manifesto < ARRIVING.length - 1 ? { manifesto: at.manifesto + 1 } : 'naming')
    else if (at.tour < TOUR.length - 1) setAt({ tour: at.tour + 1 })
    else end()
  }

  useScreenKeys((k) => {
    if (at === 'naming') return false
    if (k.key === '↵') return next(), true
    if (k.key === 'esc' && 'tour' in at) return end(), true
    return false
  })

  if (at === 'naming') return <Naming name={name} look={look} first example={example} done={() => setAt({ tour: 0 })} />
  if ('manifesto' in at) {
    const [one, two] = ARRIVING[at.manifesto]
    return (
      <div className="arr" ref={root}>
        <div key={at.manifesto} className="rise" aria-live="polite">
          <p className="say">{one}</p>
          <p className="say2">{two}</p>
        </div>
        <p className="acts">
          <button type="button" className="act main" onClick={next}>
            Next<Key k="↵" />
          </button>
        </p>
        <Dots n={ARRIVING.length} at={at.manifesto} />
      </div>
    )
  }
  const step = TOUR[at.tour]
  return (
    <div className="arr tour" ref={root}>
      <p key={at.tour} className="tl rise" aria-live="polite">
        <b>{ROOM_NAMES[step.room]}</b> {step.line}
      </p>
      <p className="acts">
        <button type="button" className="act main" onClick={next}>
          Next<Key k="↵" />
        </button>
        <button type="button" className="act" onClick={end}>
          Skip<Key k="esc" />
        </button>
      </p>
      <Dots n={TOUR.length} at={at.tour} />
    </div>
  )
}
