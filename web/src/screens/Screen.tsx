// Each screen of kelve (routes.ts), by its address.

import { useEffect } from 'react'
import { Header } from '../Header'
import { hrefOf, type Route, SECTIONS, type Section } from '../routes'
import { SettingsSection } from './agent/Settings'
import { Home } from './Home'

/** What each settings section is called. */
const SECTION_NAMES: Record<Section, string> = {
  model: 'kelve’s model',
  agent: 'Agents',
  appearance: 'Appearance',
  privacy: 'Privacy',
  about: 'About',
}

function Settings({ section, example }: { section: Section; example?: boolean }) {
  return (
    <div className="sets">
      <nav className="sets-nav" aria-label="Settings">
        <h1 className="sr-only">Settings</h1>
        {SECTIONS.map((s) => (
          <a key={s} className="nv" href={hrefOf(`settings/${s}`, example)} aria-current={s === section ? 'page' : undefined}>
            {SECTION_NAMES[s]}
          </a>
        ))}
      </nav>
      <section className="sets-body" aria-label={SECTION_NAMES[section]}>
        <h2>{SECTION_NAMES[section]}</h2>
        <SettingsSection section={section} example={example} />
      </section>
    </div>
  )
}

/** The screen for an address: the header, then the page. `example` keeps every link in the example. */
export function Screen({ route, example }: { route: Route; example?: boolean }) {
  const key = JSON.stringify(route)
  // Every screen opens at its top.
  useEffect(() => {
    window.scrollTo(0, 0)
  }, [key])
  return (
    <div className="app">
      <Header here={route.screen} example={example} />
      <main className="app-main">
        {route.screen === 'settings' ? <Settings section={route.section} example={example} /> : <Home />}
      </main>
    </div>
  )
}
