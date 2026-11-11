// The top of every page where you look around (boards Shell and LoopHeader):
// kelve's square and its name, which leads home, then Settings and light or
// dark, each a quiet word in the loop's own style, Settings with its key, S. It sits
// at the top of the page and scrolls away with it. Where you do one thing,
// a focus moment, there's no header: only "Home Esc" in the corner
// (`Corner`), and Esc goes home once nothing on the page has used it.

import { type ReactNode, useEffect } from 'react'
import { hrefOf, type Place } from './routes'
import { ThemeSwitch, Unanswered } from './Top'
import { useScreenKeys } from './ui/keys'

export function Header({ here, example }: {
  /** The place the page is under, said as the current page. */
  here?: Place | null
  /** In the example: every link stays in it. */
  example?: boolean
}) {
  const settings = hrefOf('settings/model', example)
  // S opens Settings, from anywhere with the header, while nothing's being written.
  useScreenKeys((k) => {
    if (k.writing || k.key !== 's' || here === 'settings') return false
    location.hash = settings
    return true
  })
  return (
    <header className="hd">
      <div className="hd-l">
        <a className="hd-logo" href={hrefOf('', example)}>
          <i aria-hidden="true" />kelve
        </a>
      </div>
      <div className="hd-r">
        <a className="hd-set" href={settings} aria-current={here === 'settings' ? 'page' : undefined} aria-keyshortcuts="S">
          Settings<span className="s-k" aria-hidden="true" style={here === 'settings' ? { visibility: 'hidden' } : undefined}>S</span>
        </a>
        <ThemeSwitch />
      </div>
      <Unanswered />
    </header>
  )
}

/** Whether something on the page that Esc closes is open: a dialog or a menu. */
function somethingOpen(): boolean {
  return !!document.querySelector('[role="dialog"], dialog[open], [role="menu"]')
}

/**
 * A focus moment's one way back (board LoopHeader): "Home Esc", quietly, in
 * the corner. Esc goes home, once nothing on the page used it first: a pane
 * closed, or a field left, which takes an Esc of its own. On the question
 * page it goes home from the answer at once, and the question stays (Teach).
 * `back` is where else it leads, as changing how your agent looks goes back
 * to Your agent; `children` sit across from it, as Undo does there.
 */
export function Corner({ example, back, children }: { example?: boolean; back?: { path: string; label: string }; children?: ReactNode }) {
  const to = hrefOf(back?.path ?? '', example)
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || e.repeat) return
      if (somethingOpen()) return
      const t = e.target instanceof HTMLElement ? e.target : null
      const field = t?.closest('input, textarea, select, [contenteditable="true"]')
      // After every handler has had it: one that used it says so. In a
      // field, Esc leaves the field first; the next goes home.
      window.setTimeout(() => {
        if (e.defaultPrevented) return
        if (field instanceof HTMLElement) field.blur()
        else location.hash = to
      }, 0)
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [to])
  return (
    <div className="fx">
      <a href={to}>{back?.label ?? 'Home'}</a>
      <kbd aria-hidden="true">Esc</kbd>
      <Unanswered />
      {children}
    </div>
  )
}
