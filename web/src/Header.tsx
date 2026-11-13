// The top of every page: kelve's mark, Dot, and its name, which leads home,
// and on the right one quiet way on: Settings, at home; the way back, with
// its key, everywhere else; nothing while arriving. It scrolls away with
// the page.

import type { MouseEvent, ReactNode } from 'react'
import { hrefOf } from './routes'
import { Unanswered } from './Top'
import { Key } from './ui/Key'
import { Mark } from './ui/Mark'

/** The way on, at the right of the top: Settings, or back somewhere, which escape does too. */
export type Way = { to: 'settings' } | { to: string; name: ReactNode; onClick?: (e: MouseEvent) => void } | null

export function Header({ way, example }: {
  way: Way
  /** In the example: every link stays in it. */
  example?: boolean
}) {
  return (
    <header className="hd">
      <div className="hd-l">
        <a className="hd-logo" href={hrefOf('', example)}>
          <Mark size={16} />kelve
        </a>
      </div>
      <div className="hd-r">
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
