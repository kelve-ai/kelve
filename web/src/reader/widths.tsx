// How wide the code beside a question is, and the list of folders and files
// beside the code at full width. Drag the edge between them to change it, or
// move it with the arrow keys; what you set is kept in this browser.

import { useCallback, useEffect, useMemo, useRef, useState } from 'react'

export type PaneKind = 'code' | 'files'

const DEFAULTS: Record<PaneKind, number> = {
  // The code beside a question: until it's set, the page's own (teach.css).
  code: 0,
  // The folders and files beside the code at full width: until it's set, the page's own (reading.css).
  files: 0,
}
// Only what you set is kept, so the defaults reach you as they change.
const KEY = 'kelve:widths'

/** Narrower than this, a pane can't be read. */
const LEAST = 340
/** What a pane always leaves for the work. */
const LEAVES = 420
/** Narrower than this, the list of files can't be read. */
export const LEAST_FILES = 200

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
    files: windowWidth < PHONE || !w.files ? 0 : Math.max(LEAST_FILES, Math.min(w.files, windowWidth - LEAVES)),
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

/**
 * A pane's edge, to drag wider or narrower; arrow keys move it too. The
 * code's is its left edge, inside it; the list of files' is its right edge
 * (`after`), the grip sitting just after the list.
 */
export function Grip({ width, set, label, after, least = LEAST }: { width: number; set: (width: number) => void; label: string; after?: boolean; least?: number }) {
  const from = useRef<{ x: number; width: number } | null>(null)
  const fit = (w: number) => Math.max(least, Math.min(w, window.innerWidth - LEAVES))
  /** The pane as the page lays it out, until a width is set. */
  const own = (grip: HTMLElement) => width || ((after ? (grip.previousElementSibling as HTMLElement | null) : grip.parentElement)?.offsetWidth ?? least)
  // Dragging away from what the pane is beside widens it: left for the code, right for the files.
  const wider = after ? 1 : -1
  return (
    <div
      className={`pane-grip${after ? ' after' : ''}`}
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={width}
      aria-valuemin={least}
      tabIndex={0}
      onPointerDown={(e) => {
        e.preventDefault()
        e.currentTarget.setPointerCapture(e.pointerId)
        from.current = { x: e.clientX, width: own(e.currentTarget) }
        document.body.classList.add('resizing')
      }}
      onPointerMove={(e) => {
        if (from.current) set(fit(from.current.width + wider * (e.clientX - from.current.x)))
      }}
      onPointerUp={() => {
        from.current = null
        document.body.classList.remove('resizing')
      }}
      onKeyDown={(e) => {
        const now = own(e.currentTarget)
        if (e.key === 'ArrowLeft') set(fit(now - wider * 24))
        else if (e.key === 'ArrowRight') set(fit(now + wider * 24))
        else return
        e.preventDefault()
      }}
    />
  )
}
