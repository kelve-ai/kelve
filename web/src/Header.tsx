// The top of every page where you look around (boards Shell and LoopHeader):
// kelve's square and its name, the three places, Home, Skills and Your
// agent, then the docs, the tactile Settings button with its cog, and light
// or dark, one click away. It sits at the top of the page and scrolls away
// with it. Where you do one thing, a focus moment, there's no header: only
// "Home Esc" in the corner (`Corner`), and Esc goes home once nothing on the
// page has used it, so the code beside a question closes first. A question
// is never let go by it: it stays. Changing how your agent looks goes back
// to Your agent, and has Undo across from it.

import { type ReactNode, useEffect } from 'react'
import { useLoopOn } from './loop'
import { hrefOf, type Place } from './routes'
import { ThemeSwitch, Unanswered } from './Top'

const PLACES = [
  { place: 'home', label: 'Home', path: '' },
  { place: 'skills', label: 'Skills', path: 'skills' },
  { place: 'agent', label: 'Your agent', path: 'agent' },
] as const

/** While kelve's own model has a key: How you decide takes the place of Skills. */
const LOOP_PLACES = [
  { place: 'home', label: 'Home', path: '' },
  { place: 'decide', label: 'How you decide', path: 'decide' },
  { place: 'agent', label: 'Your agent', path: 'agent' },
] as const

const GEAR = (
  <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <circle cx="12" cy="12" r="3" />
    <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1Z" />
  </svg>
)

export function Header({ here, example }: {
  /** The place the page is under, said as the current page. */
  here?: Place | null
  /** In the example: every link stays in it. */
  example?: boolean
}) {
  const loop = useLoopOn(example)
  return (
    <header className="hd">
      <div className="hd-l">
        <a className="hd-logo" href={hrefOf('', example)}>
          <i aria-hidden="true" />kelve
        </a>
        <nav className="hd-nav" aria-label="kelve">
          {(loop ? LOOP_PLACES : PLACES).map((p) => (
            <a key={p.place} href={hrefOf(p.path, example)} data-label={p.label} aria-current={here === p.place ? 'page' : undefined}>
              {p.label}
            </a>
          ))}
        </nav>
      </div>
      <div className="hd-r">
        <a className="hd-docs" href="https://kelve.ai/docs/" target="_blank" rel="noopener">Docs</a>
        <a className="hd-set" href={hrefOf('settings/agent', example)} aria-label="Settings" aria-current={here === 'settings' ? 'page' : undefined}>
          {GEAR}<span>Settings</span>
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
