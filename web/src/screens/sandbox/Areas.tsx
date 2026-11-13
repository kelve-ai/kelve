// The sandbox's own page, beside the room: the areas by name, nothing else.
// An area holds many tasks, so they aren't listed here: choosing an area
// opens its next task, and the frame has the list. An area with nothing
// made in it yet is there, faint. The sandbox is a simulation: point at an
// area and the room puts itself together as its next task's.

import { useEffect, useRef } from 'react'
import type { AreaView } from '../../api/types'
import { hrefOf } from '../../routes'
import { useShip } from '../../ship/context'
import { nextIn } from './data'

export function Areas({ areas, example }: { areas: AreaView[]; example?: boolean }) {
  const first = useRef<HTMLAnchorElement>(null)
  const ship = useShip()
  // Left as itself, however the page goes.
  useEffect(() => () => ship?.dress(null), [ship])
  // The first area, ready for return, where there's a keyboard.
  useEffect(() => {
    if (!matchMedia('(hover: none)').matches) first.current?.focus({ preventScroll: true })
  }, [])
  let firstSet = false
  return (
    <section className="room-page sb-areas" aria-label="Sandbox">
      <h1 className="room-h">Sandbox</h1>
      <nav className="sb-names" aria-label="The areas" onMouseLeave={() => ship?.dress(null)}>
        {areas.map((a) => {
          const nx = nextIn(a)
          if (!nx) return <span key={a.id} className="aname off">{a.title}</span>
          const ref = firstSet ? undefined : first
          firstSet = true
          return (
            <a key={a.id} ref={ref} className="aname" href={hrefOf(`sim/${nx.id}`, example)} onMouseEnter={() => ship?.dress(nx.skin)} onFocus={() => ship?.dress(nx.skin)}>
              {a.title}
            </a>
          )
        })}
      </nav>
    </section>
  )
}
