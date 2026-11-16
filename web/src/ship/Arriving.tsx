// Arriving, and the tour, under the card. Arriving is two lines, a name
// written in place, and Start: as the second comes, the grey one in the
// quarters takes its colour, and that one is theirs; then every standard
// agent starts at once, and the name waits to be written, in the page like
// the lines over it. The lines don't wait on the pictures: they're all
// there within about two seconds. A name isn't needed to go on: until
// there is one, kelve says "your agent", and the quarters can name it.
//
// Start begins the tour, on the card itself: one room at a time lights by
// its outline, Dot walks there, and one line under the card says what it
// is. Return, Next or a click anywhere moves on; escape or Skip skips the
// rest. It's shown once, and ends on the sandbox's areas. Settings can show
// it again (#/tour), and skipping it from there goes home. No overlay,
// nothing dimmed, no arrows: five small squares say where it is.

import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { changed, post, put } from '../api/client'
import type { AppRoom } from '../art'
import { ROOM_NAMES } from '../routes'
import { Key } from '../ui/Key'
import { NOT_A_LOGIN } from '../ui/kit'
import { useScreenKeys } from '../ui/keys'
import { called } from '../words'
import type { ShipArt as Ship } from './art'

const ARRIVING = ['Standard Co. is a big AI company. Its agents are all the same.', 'kelve lets you make one your own.']

/** The most letters a name has, as kelve keeps it. */
const NAME_LETTERS = 24

/** The tour's steps: the room lit, its name, and its line. */
const TOUR: Array<{ room: AppRoom | 'standard'; name: string; line: string[] }> = [
  { room: 'standard', name: 'Standard Co.’s agents', line: ['The grey ones are Standard Co.’s. Same agent, same answers, for everyone.'] },
  { room: 'sim', name: ROOM_NAMES.sim, line: ['Small tasks, written as plain steps: read, ask, edit, run. Do each one your way.', 'kelve learns how you work, and your real agent starts working like that.'] },
  { room: 'log', name: ROOM_NAMES.log, line: ['Your agent’s real work, and each time kelve reminded it of your way.'] },
  { room: 'quarters', name: ROOM_NAMES.quarters, line: ['{name}’s room: how it works, what it’s like, how it looks.'] },
  { room: 'port', name: ROOM_NAMES.port, line: ['The way out, into the world. Nothing out there yet.'] },
]

export function Arriving({ ship, name, again, toured, example, done }: {
  ship: Ship
  /** The agent's name, as the person gave it: none yet, before arriving. */
  name: string
  /** The tour again, from settings: no arriving first. */
  again: boolean
  /** The tour was played or skipped before. */
  toured: boolean
  example?: boolean
  /** The tour is over: skipped, or played to its end. */
  done: (skipped: boolean) => void
}) {
  const [step, setStep] = useState(again ? 0 : -1)
  const [all, setAll] = useState(false)
  const [named, setNamed] = useState(name)
  const root = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLInputElement>(null)
  const ended = useRef(false)
  const written = useRef(false)
  // The name kelve has, until they write one of their own.
  useEffect(() => {
    if (!written.current) setNamed(name)
  }, [name])
  // Once the lines are there, the name is ready to be written, where there's a keyboard.
  useEffect(() => {
    if (all && step < 0 && !matchMedia('(hover: none)').matches) field.current?.focus({ preventScroll: true })
  }, [all, step])

  // The card gives way to the lines under it, whatever the window's height.
  useLayoutEffect(() => {
    const el = root.current
    if (!el) return
    const fit = () => ship.fitUnder(el.offsetHeight)
    fit()
    const watch = new ResizeObserver(fit)
    watch.observe(el)
    return () => watch.disconnect()
  }, [ship])

  // Arriving: Dot takes its colour, the standard agents start, and the lines are all there.
  useEffect(() => {
    if (again || ship.clock.still) {
      ship.colour(true)
      setAll(true)
      return
    }
    const t0 = ship.clock.now
    let coloured = false, jolted = false, there = false
    return ship.clock.add((now) => {
      if (!coloured && now - t0 >= 820) {
        coloured = true
        ship.colour(false)
      }
      if (!jolted && now - t0 >= 1500) {
        jolted = true
        ship.jolt()
      }
      if (!there && now - t0 >= 2100) {
        there = true
        setAll(true)
      }
    })
  }, [ship, again])

  // Each step lights its room, and Dot walks there.
  useEffect(() => {
    if (step >= 0) ship.tour(TOUR[step].room)
  }, [ship, step])
  useEffect(() => () => ship.tour(null), [ship])

  const end = (skipped: boolean) => {
    if (ended.current) return
    ended.current = true
    ship.tour(null)
    if (!example && !toured) void post('/api/toured').catch(() => {})
    done(skipped)
  }
  const begin = () => {
    ship.colour(true)
    setAll(true)
    const n = named.split(/\s+/).filter(Boolean).join(' ')
    if (!example && n && n !== name) void put('/api/persona/name', { name: n }).then(() => changed('persona'), () => {})
    if (toured && !again) return end(true)
    setStep(0)
  }
  const next = () => (step >= TOUR.length - 1 ? end(false) : setStep(step + 1))

  // While touring, a click anywhere moves on; Skip skips.
  useEffect(() => {
    if (step < 0) return
    const click = (e: MouseEvent) => {
      if (ship.busy()) return
      e.preventDefault()
      e.stopPropagation()
      if ((e.target as HTMLElement).closest('[data-skip]')) end(true)
      else next()
    }
    document.addEventListener('click', click, true)
    return () => document.removeEventListener('click', click, true)
  })

  useScreenKeys((k) => {
    if (ship.busy()) return false
    if (step >= 0) {
      if (k.key === '↵') next()
      else if (k.key === 'esc') end(true)
      else return false
      return true
    }
    if (k.key !== '↵') return false
    if (!all) {
      ship.colour(true)
      setAll(true)
    } else begin()
    return true
  })

  if (step < 0) {
    return (
      <div className="arr" ref={root}>
        {ARRIVING.map((l, i) => (
          <p key={l} className={`say in${all ? ' there' : ''}`} style={{ '--i': i } as React.CSSProperties}>
            {l}
          </p>
        ))}
        <p className={`say in${all ? ' there' : ''}`} style={{ '--i': 2 } as React.CSSProperties}>
          <input
            {...NOT_A_LOGIN}
            ref={field}
            className="arr-name"
            type="text"
            aria-label="Its name"
            placeholder="Give it a name"
            spellCheck={false}
            maxLength={NAME_LETTERS}
            value={named}
            onChange={(e) => {
              written.current = true
              setNamed(e.target.value)
            }}
          />
        </p>
        <p className={`acts in${all ? ' there' : ''}`} style={{ '--i': 3 } as React.CSSProperties}>
          <button type="button" className="act main" onClick={begin}>
            Start<Key k="↵" />
          </button>
        </p>
      </div>
    )
  }
  return (
    <div className="arr tour" ref={root}>
      {/* every step's line in one place, so the card gives way once, to the tallest */}
      <div className="tls">
        {TOUR.map((s, i) => (
          <p key={s.name} className={`tl${i === step ? ' on' : ''}`} aria-hidden={i !== step} aria-live={i === step ? 'polite' : undefined}>
            <b>{s.name}</b> {s.line[0].replace('{name}', called(named, true))}
            {s.line[1] && <span className="tl2">{s.line[1]}</span>}
          </p>
        ))}
      </div>
      <p className="acts">
        <button type="button" className="act main">
          Next<Key k="↵" />
        </button>
        <button type="button" className="act" data-skip>
          Skip<Key k="esc" />
        </button>
      </p>
      <p className="tdots" aria-hidden="true">
        {TOUR.map((s, i) => <i key={s.name} className={i === step ? 'on' : i < step ? 'was' : undefined} />)}
      </p>
    </div>
  )
}
