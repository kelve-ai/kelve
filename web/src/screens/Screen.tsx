// Each screen of kelve under the header (routes.ts), by its address.

import { lazy, Suspense, useEffect } from 'react'
import { Corner, Header } from '../Header'
import { Loading } from '../Loader'
import { hrefOf, isFocus, placeOf, type Route, SECTIONS, type Section } from '../routes'
import { Customise } from './agent/Customise'
import { SettingsSection } from './agent/Settings'
import { FirstSkill } from './agent/FirstSkill'
import { Welcome } from './agent/Welcome'
import { YourAgent } from './agent/YourAgent'
import { AccountSection } from './hosted/Account'
import { Address } from './hosted/Address'
import { Run } from './hosted/Run'
import { RunSetup } from './hosted/RunSetup'
import { isSkillsRoute, SkillsScreens } from './Skills'
import { Debrief } from './Debrief'
import { FirstRun } from './FirstRun'
import { Home } from './Home'
import { Question, Teach } from './Teach'

// Work handed over: fetched only when it's opened.
const Change = lazy(() => import('./Change').then((m) => ({ default: m.Change })))

/** What each settings section is called. */
const SECTION_NAMES: Record<Section, string> = {
  agent: 'Your agent',
  account: 'Account',
  checks: 'Skill checks',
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
        {section === 'account' ? <AccountSection example={example} /> : <SettingsSection section={section} example={example} />}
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
  // Changing how your agent looks has a header of its own, with Cancel and Save.
  if (route.screen === 'look') return <Customise example={example} />
  return (
    <div className="app">
      {isFocus(route) ? <Corner example={example} /> : <Header here={placeOf(route)} example={example} />}
      <main className={['home', 'debrief', 'teach', 'question', 'change', 'handover', 'welcome', 'first-run'].includes(route.screen) ? 'app-own' : 'app-main'}>
        {route.screen === 'settings' ? (
          <Settings section={route.section} example={example} />
        ) : isSkillsRoute(route) ? (
          <SkillsScreens route={route} example={example} />
        ) : route.screen === 'home' ? (
          <Home example={example} />
        ) : route.screen === 'teach' ? (
          <Teach key={`${route.skill}:${new URLSearchParams(location.hash.split('?')[1] ?? '').get('as') ?? ''}`} skill={route.skill} example={example} />
        ) : route.screen === 'question' ? (
          <Question key={`${route.id}:${new URLSearchParams(location.hash.split('?')[1] ?? '').get('as') ?? ''}`} id={route.id} example={example} />
        ) : route.screen === 'debrief' ? (
          <Debrief key={`${route.id}:${new URLSearchParams(location.hash.split('?')[1] ?? '').get('as') ?? ''}`} id={route.id} example={example} />
        ) : route.screen === 'change' || route.screen === 'handover' ? (
          <Suspense fallback={<Loading />}>
            <Change key={`${route.screen}:${route.id}`} id={route.id} example={example} handover={route.screen === 'handover'} />
          </Suspense>
        ) : route.screen === 'first' ? (
          <FirstSkill example={example} />
        ) : route.screen === 'welcome' ? (
          <Welcome example={example} />
        ) : route.screen === 'first-run' ? (
          <FirstRun example={example} />
        ) : route.screen === 'address' ? (
          <Address example={example} />
        ) : route.screen === 'score-new' ? (
          <RunSetup example={example} />
        ) : route.screen === 'score' ? (
          <Run id={route.id} example={example} />
        ) : (
          <YourAgent example={example} />
        )}
      </main>
    </div>
  )
}
