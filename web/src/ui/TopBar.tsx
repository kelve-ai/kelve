// The top bar's two places a page fills: beside kelve's name on the left
// (a task's file name, and the tasks either side of it), and on the right,
// before the way back (Try it, Language, See the format). The shell keeps
// the places; a page puts what it has there with <InTop>.

import { createContext, useContext, type ReactNode } from 'react'
import { createPortal } from 'react-dom'

export type Slots = { meta: HTMLElement | null; acts: HTMLElement | null }

export const TopSlots = createContext<Slots>({ meta: null, acts: null })

/** What a page puts in the top bar, while it shows. */
export function InTop({ at, children }: { at: keyof Slots; children: ReactNode }) {
  const el = useContext(TopSlots)[at]
  return el ? createPortal(children, el) : null
}
