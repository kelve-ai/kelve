// A panel that opens from the right, over the page: Language, the task
// file's format, and what the agent learnt. Escape, Close, or a click
// outside it closes it. Its inner edge drags (or takes the arrow keys) to
// make it wider or narrower, between 320 and 900 pixels; the width is
// remembered, in this browser, and every panel shares it.

import { useEffect, useLayoutEffect, useRef, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { Key } from './Key'

const WIDTH_KEY = 'kelve.panel'
const NARROWEST = 320
const WIDEST = 900

/** A width the window has room for: never so wide the page goes. */
const fit = (w: number) => Math.round(Math.max(NARROWEST, Math.min(Math.min(WIDEST, window.innerWidth - 120), w)))

function setWidth(w: number) {
  document.documentElement.style.setProperty('--pw', `${fit(w)}px`)
}

function keepWidth(w: number) {
  try {
    localStorage.setItem(WIDTH_KEY, String(fit(w)))
  } catch {
    // Not kept in this browser: the panel opens as wide as it starts.
  }
}

function keptWidth(): number | null {
  try {
    return Number(localStorage.getItem(WIDTH_KEY)) || null
  } catch {
    return null
  }
}

/** The panel's inner edge, to drag. */
function Grip({ panel }: { panel: React.RefObject<HTMLElement | null> }) {
  return (
    <div
      className="grip"
      role="separator"
      aria-orientation="vertical"
      aria-label="Drag to make this wider or narrower"
      tabIndex={0}
      onPointerDown={(e) => {
        const g = e.currentTarget
        e.preventDefault()
        g.setPointerCapture(e.pointerId)
        document.documentElement.classList.add('sizing')
        let w = panel.current?.getBoundingClientRect().width ?? 520
        const move = (m: PointerEvent) => {
          w = window.innerWidth - m.clientX
          setWidth(w)
        }
        const up = () => {
          g.removeEventListener('pointermove', move)
          g.removeEventListener('pointerup', up)
          g.removeEventListener('pointercancel', up)
          document.documentElement.classList.remove('sizing')
          keepWidth(w)
        }
        g.addEventListener('pointermove', move)
        g.addEventListener('pointerup', up)
        g.addEventListener('pointercancel', up)
      }}
      onKeyDown={(e) => {
        if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return
        e.preventDefault()
        const w = (panel.current?.getBoundingClientRect().width ?? 520) + (e.key === 'ArrowLeft' ? 24 : -24)
        setWidth(w)
        keepWidth(w)
      }}
    />
  )
}

/** A panel from the right, titled, over the page, until it's closed. */
export function Side({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  const panel = useRef<HTMLElement>(null)
  const close = useRef(onClose)
  close.current = onClose
  // As wide as it was left.
  useLayoutEffect(() => {
    const w = keptWidth()
    if (w) setWidth(w)
  }, [])
  useEffect(() => {
    const was = document.activeElement instanceof HTMLElement ? document.activeElement : null
    panel.current?.focus({ preventScroll: true })
    document.body.classList.add('panel-open')
    // Escape closes it first, wherever focus is, unless a line in it is being changed.
    const esc = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented) return
      if (e.target instanceof HTMLElement && e.target.closest('.cl-ed')) return
      e.preventDefault()
      e.stopImmediatePropagation()
      close.current()
    }
    document.addEventListener('keydown', esc, true)
    return () => {
      document.removeEventListener('keydown', esc, true)
      document.body.classList.remove('panel-open')
      if (was?.isConnected) was.focus({ preventScroll: true })
    }
  }, [])
  return createPortal(
    <div className="panel" onPointerDown={(e) => e.target === e.currentTarget && close.current()}>
      <aside className="panel-in" ref={panel} tabIndex={-1} role="dialog" aria-label={title}>
        <Grip panel={panel} />
        <div className="panel-top">
          <h2>{title}</h2>
          <button type="button" className="panel-x" onClick={() => close.current()}>
            Close
            <Key k="esc" />
          </button>
        </div>
        {children}
      </aside>
    </div>,
    document.body,
  )
}
