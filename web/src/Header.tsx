// The top of every page: kelve's mark, Dot, and its name, which leads home,
// and on the right one quiet way on: Settings, at home; the way back, with
// its key, everywhere else; nothing while arriving. A page with the window
// to itself puts what it has beside them (ui/TopBar.tsx), and the bar
// stays at the top as it scrolls.

import type { MouseEvent, ReactNode } from 'react'
import { hrefOf } from './routes'
import { Unanswered } from './Top'
import { Key } from './ui/Key'
import { Mark } from './ui/Mark'

/** The way on, at the right of the top: Settings, or back somewhere, which escape does too. */
export type Way = { to: 'settings' } | { to: string; name: ReactNode; onClick?: (e: MouseEvent) => void } | null

export function Header({ way, example, slots }: {
  way: Way
  /** In the example: every link stays in it. */
  example?: boolean
  /** Where a page puts what it has in the bar (ui/TopBar.tsx). */
  slots?: { meta: (el: HTMLElement | null) => void; acts: (el: HTMLElement | null) => void }
}) {
  return (
    <header className="hd">
      <div className="hd-l">
        <a className="hd-logo" href={hrefOf('', example)}>
          <Mark size={16} />kelve
        </a>
        {slots && <div className="hd-meta" ref={slots.meta} />}
      </div>
      <div className="hd-r">
        {slots && <div className="hd-acts" ref={slots.acts} />}
        {way && !('name' in way) && (
          <a className="hd-way" href={hrefOf('settings/account', example)}>
            Settings
          </a>
        )}
        {way && 'name' in way && (
          <a className="hd-way" href={hrefOf(way.to, example)} onClick={way.onClick} aria-keyshortcuts="Escape">
            {way.name}
            <Key k="esc" />
          </a>
        )}
      </div>
      <Unanswered />
    </header>
  )
}
