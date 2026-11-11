// Each screen of kelve (routes.ts), by its address.

import { lazy, Suspense, useEffect } from 'react'
import { Corner, Header } from '../Header'
import { Loading } from '../Loader'
import { hrefOf, isFocus, placeOf, type Route, SECTIONS, type Section } from '../routes'
import { SettingsSection } from './agent/Settings'
import { Home } from './Home'
import { LogScreen, QuestionsScreen } from './loop/Log'
import { Decide } from './loop/Decide'

// Comparing: fetched only when it's opened.
const Compare = lazy(() => import('./loop/Compare').then((m) => ({ default: m.Compare })))

/** What each settings section is called. */
const SECTION_NAMES: Record<Section, string> = {
  model: 'kelve’s model',
  agent: 'Agents',
  reading: 'Reading',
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

/** The screen for an address: the header, or in a focus moment only the way home, then the page. `example` keeps every link in the example. */
export function Screen({ route, example }: { route: Route; example?: boolean }) {
  const key = JSON.stringify(route)
  // Every screen opens at its top.
  useEffect(() => {
    window.scrollTo(0, 0)
  }, [key])
  const loop = route.screen !== 'home' && route.screen !== 'settings'
  // The questions go back to their log, and comparing to how you decide.
  const back = route.screen === 'questions' ? { path: `log/${route.handover}`, label: 'The log' } : route.screen === 'compare' ? { path: 'decide', label: 'Back' } : undefined
  return (
    <div className={loop ? 'app s-page' : 'app'}>
      {isFocus(route) ? <Corner example={example} back={back} /> : <Header here={placeOf(route)} example={example} />}
      <main className={route.screen === 'settings' ? 'app-main' : 'app-own'}>
        {route.screen === 'log' ? (
          <LogScreen key={route.handover} handover={route.handover} example={example} />
        ) : route.screen === 'questions' ? (
          <QuestionsScreen key={route.handover} handover={route.handover} example={example} />
        ) : route.screen === 'decide' || route.screen === 'persona' ? (
          <Decide key={route.screen === 'persona' ? route.id : 'on'} which={route.screen === 'persona' ? route.id : null} example={example} />
        ) : route.screen === 'compare' ? (
          <Suspense fallback={<Loading />}>
            <Compare example={example} />
          </Suspense>
        ) : route.screen === 'settings' ? (
          <Settings section={route.section} example={example} />
        ) : (
          <Home example={example} />
        )}
      </main>
    </div>
  )
}
