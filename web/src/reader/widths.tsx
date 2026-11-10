// How wide the code beside a question is. Drag its left edge to change it;
// what you set is kept in this browser.

import { useCallback, useEffect, useMemo, useRef, useState } from 'react'

export type PaneKind = 'code'

const DEFAULTS: Record<PaneKind, number> = {
  // The code beside a question: until it's set, the page's own (teach.css).
  code: 0,
}
// Only what you set is kept, so the defaults reach you as they change.
const KEY = 'kelve:widths'

/** Narrower than this, a pane can't be read. */
const LEAST = 340
/** What a pane always leaves for the work. */
const LEAVES = 420

function kept(): Record<PaneKind, number> {
  try {
    const k = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Record<PaneKind, number>>
    return { ...DEFAULTS, ...Object.fromEntries(Object.entries(k).filter(([key, v]) => key in DEFAULTS && typeof v === 'number')) }
  } catch {
    return { ...DEFAULTS }
  }
}

/** Narrower than this, the code goes under the question rather than beside it (teach.css). */
const PHONE = 1000

/**
 * What's kept, as it fits the window it's shown in: a code width set on a
 * wide screen never squeezes the reading on a narrower one, and on a phone
 * there's none, so the page lays the code out as a phone's.
 */
function fitting(w: Record<PaneKind, number>, windowWidth: number): Record<PaneKind, number> {
  return {
    ...w,
    code: windowWidth < PHONE || !w.code ? 0 : Math.max(LEAST, Math.min(w.code, windowWidth - LEAVES)),
  }
}

export function usePaneWidths(): [Record<PaneKind, number>, (kind: PaneKind, width: number) => void] {
  const [set_, setWidths] = useState(kept)
  const windowWidth = useWindowWidth()
  const widths = useMemo(() => fitting(set_, windowWidth), [set_, windowWidth])
  const set = useCallback((kind: PaneKind, width: number) => {
    setWidths((w) => ({ ...w, [kind]: Math.round(width) }))
    try {
      const mine = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Record<PaneKind, number>>
      localStorage.setItem(KEY, JSON.stringify({ ...mine, [kind]: Math.round(width) }))
    } catch {
      // Storage can be off; the width then lasts until the page closes.
    }
  }, [])
  return [widths, set]
}

/** The window's width, as it changes. */
function useWindowWidth() {
  const [width, setWidth] = useState(() => window.innerWidth)
  useEffect(() => {
    const on = () => setWidth(window.innerWidth)
    window.addEventListener('resize', on)
    return () => window.removeEventListener('resize', on)
  }, [])
  return width
}

const fit = (w: number) => Math.max(LEAST, Math.min(w, window.innerWidth - LEAVES))

/** A pane's left edge, to drag wider or narrower; arrow keys move it too. */
export function Grip({ width, set, label }: { width: number; set: (width: number) => void; label: string }) {
  const from = useRef<{ x: number; width: number } | null>(null)
  return (
    <div
      className="pane-grip"
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={width}
      aria-valuemin={LEAST}
      tabIndex={0}
      onPointerDown={(e) => {
        e.preventDefault()
        e.currentTarget.setPointerCapture(e.pointerId)
        // Until a width is set, the pane's own, as the page lays it out.
        from.current = { x: e.clientX, width: width || (e.currentTarget.parentElement?.offsetWidth ?? LEAST) }
        document.body.classList.add('resizing')
      }}
      onPointerMove={(e) => {
        // Dragging left, away from what it's beside, widens it.
        if (from.current) set(fit(from.current.width - (e.clientX - from.current.x)))
      }}
      onPointerUp={() => {
        from.current = null
        document.body.classList.remove('resizing')
      }}
      onKeyDown={(e) => {
        const now = width || (e.currentTarget.parentElement?.offsetWidth ?? LEAST)
        if (e.key === 'ArrowLeft') set(fit(now + 24))
        else if (e.key === 'ArrowRight') set(fit(now - 24))
        else return
        e.preventDefault()
      }}
    />
  )
}
