// The sandbox's own page, beside the room: the areas by name, nothing else.
// An area holds many tasks, so they aren't listed here: choosing an area
// opens its next task, and the frame has the list. An area with nothing
// made in it yet is there, faint.

import { useEffect, useRef } from 'react'
import type { AreaView } from '../../api/types'
import { hrefOf } from '../../routes'
import { nextIn } from './data'

export function Areas({ areas, example }: { areas: AreaView[]; example?: boolean }) {
  const first = useRef<HTMLAnchorElement>(null)
  // The first area, ready for return, where there's a keyboard.
  useEffect(() => {
    if (!matchMedia('(hover: none)').matches) first.current?.focus({ preventScroll: true })
  }, [])
  let firstSet = false
  return (
    <section className="room-page sb-areas" aria-label="Sandbox">
      <h1 className="room-h">Sandbox</h1>
      <nav className="sb-names" aria-label="The areas">
        {areas.map((a) => {
          const nx = nextIn(a)
          if (!nx) return <span key={a.id} className="aname off">{a.title}</span>
          const ref = firstSet ? undefined : first
          firstSet = true
          return (
            <a key={a.id} ref={ref} className="aname" href={hrefOf(`sim/${nx.id}`, example)}>
              {a.title}
            </a>
          )
        })}
      </nav>
    </section>
  )
}
