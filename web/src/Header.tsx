// The top of every page: kelve's square and its name, which leads home,
// then Settings and light or dark, each a quiet word, Settings with its
// key, S. It sits at the top of the page and scrolls away with it.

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
