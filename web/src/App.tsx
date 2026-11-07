// The app: the top of every page, and the screen for the address.
//   #/, and the rest   kelve's screens under its header (routes.ts)
//   #/o/<id>           work your agent handed over: its debrief, or the change file by file
//   #/example          the app's own example, answered with no server
//   #/states           every state of every screen, in development only

import { lazy, Suspense, useEffect, useState } from 'react'
import type { Me, Opened, Settings } from './api/types'
import { isSignedOut, listen, onSignedOut } from './api/client'
import { SignedOut } from './screens/SignedOut'
import { Moved } from './screens/Moved'
import { isMoved, onMoved, showHere } from './tabs'
import { Screen } from './screens/Screen'
import { routeOf } from './routes'
import { met } from './screens/agent/looks'
import { Header } from './Header'
import { useLoad } from './useLoad'
import { Loading } from './Loader'
import { Toast } from './ui/kit'

const Example = lazy(() => import('./screens/Example').then((m) => ({ default: m.Example })))
const States = lazy(() => import('./screens/States').then((m) => ({ default: m.States })))

function useRoute() {
  const [hash, setHash] = useState(location.hash)
  useEffect(() => {
    const on = () => setHash(location.hash)
    window.addEventListener('hashchange', on)
    return () => window.removeEventListener('hashchange', on)
  }, [])
  return hash.replace(/^#\/?/, '').split('?')[0].split('/').map((p) => decodeURIComponent(p))
}

/** Whether this browser is signed out: the first call that says so turns the whole app to the signed-out page. */
function useSignedOut() {
  const [out, setOut] = useState(isSignedOut)
  useEffect(() => onSignedOut(() => setOut(true)), [])
  return out
}

export function App() {
  // The example answers itself: it needs no kelve, and no signing in.
  if (location.hash.startsWith('#/example')) return <Suspense fallback={<Loading />}><Example /></Suspense>
  if (import.meta.env.DEV && location.hash.startsWith('#/states')) return <Suspense fallback={<Loading />}><States /></Suspense>
  return <Kelve />
}

/** Whether what this tab showed is open in a newer one. */
function useMoved() {
  const [moved, setMoved] = useState(isMoved)
  useEffect(() => onMoved(() => setMoved(isMoved())), [])
  return moved
}

function Kelve() {
  const out = useSignedOut()
  const moved = useMoved()
  const me = useLoad<Me>('/api/me', ['settings', 'agent'])
  const settings = useLoad<Settings>('/api/settings', ['settings'])
  // How code and text are drawn, from settings.
  const s = settings.data
  useEffect(() => {
    if (!s) return
    const root = document.documentElement.dataset
    root.code = s.codeSize
    root.text = s.textSize
    root.highlighting = s.highlighting
    try {
      localStorage.setItem('kelve.drawn', JSON.stringify({ code: s.codeSize, text: s.textSize, highlighting: s.highlighting }))
    } catch {
      // Drawn from settings each time instead.
    }
  }, [s])
  // Changes on the server, as they happen, once kelve knows who you are.
  const known = !!me.data
  useEffect(() => (known ? listen() : undefined), [known])
  if (out) return <SignedOut />
  if (moved) return <Moved showHere={showHere} />
  return <Shell />
}

/**
 * Work your agent handed over while you were meeting it: the tab stays on
 * that (tabs.ts), and home says so once you're there, with the way to it.
 */
function useHandedWhileMeeting(meeting: boolean, atHome: boolean): [string | null, () => void] {
  const [later, setLater] = useState<string | null>(null)
  useEffect(() => {
    if (!meeting) return
    const on = (e: Event) => setLater((e as CustomEvent<string>).detail)
    window.addEventListener('kelve-more-work', on)
    return () => window.removeEventListener('kelve-more-work', on)
  }, [meeting])
  // Said on home; leaving home is having seen it.
  const shown = !!later && atHome
  useEffect(() => {
    if (!shown) return
    return () => setLater(null)
  }, [shown])
  return [shown ? later : null, () => setLater(null)]
}

/** Where an address kelve no longer has leads now: settings, and home for the start page. */
function movedTo(screen: string, part?: string): string | null {
  if (screen === 'you') return `#/settings/${part === 'reading' || part === 'marks' ? 'reading' : 'agent'}`
  if (screen === 'start' || screen === 'adding') return '#/'
  return null
}

function Shell() {
  const parts = useRoute()
  const [screen, a] = parts
  const route = routeOf(parts)
  const settings = useLoad<Settings>('/api/settings', ['settings'])
  // Every page opens at its top, not where the last one was.
  useEffect(() => {
    window.scrollTo(0, 0)
  }, [screen, a])
  // Someone new meets their agent before anything else: home sends them there.
  const meet = route?.screen === 'home' && !met.now && !!settings.data && !settings.data.hints.includes('met')
  useEffect(() => {
    // Only from home still: the address may have moved on while settings came.
    if (meet && ['', '#', '#/'].includes(location.hash)) location.replace('#/welcome')
  }, [meet])
  const moved = movedTo(screen, a)
  useEffect(() => {
    if (moved) location.replace(moved)
  }, [moved])
  const [handed, seen] = useHandedWhileMeeting(route?.screen === 'welcome', route?.screen === 'home')
  if (screen === 'o' && Number(a) > 0) return <HandedOver key={a} id={Number(a)} />
  // Someone new meets their agent first: home, until they have.
  if (route?.screen === 'home' && !settings.data) return <Loading />
  if (route) {
    return (
      <>
        <Screen route={route} />
        {handed && (
          <Toast action={{ label: 'See it', run: () => { seen(); location.hash = handed } }}>Your agent handed work over while you were meeting it.</Toast>
        )}
      </>
    )
  }
  if (moved) return <Loading />
  return (
    <div className="app">
      <Header here={null} />
      <main className="app-main narrow">
        <h1 className="h1" style={{ marginTop: 120 }}>There’s no page here.</h1>
        <p className="p soft" style={{ marginTop: 14 }}><a className="link" href="#/">Go back</a></p>
      </main>
    </div>
  )
}

/** Where work handed over shows: its debrief, or the change file by file while it has none. */
function handedOverAt(opened: Opened): string | null {
  if (opened.debrief != null) return `#/debrief/${opened.debrief}`
  if (opened.handover != null) return `#/handover/${opened.handover}`
  return null
}

/**
 * Work your agent handed over, by its number, as kelve's links name it: it
 * goes to its debrief, or to the change file by file. A folder or a file
 * kelve opened before it showed only work handed over leads nowhere.
 */
function HandedOver({ id }: { id: number }) {
  const opened = useLoad<Opened>(`/api/opened/${id}`, ['opened', 'debriefs'])
  const to = opened.data ? handedOverAt(opened.data) : null
  useEffect(() => {
    if (to) location.replace(to)
  }, [to])
  if (!opened.data || to) return <Loading error={opened.error} />
  return (
    <div className="app">
      <Header here={null} />
      <main className="app-main narrow">
        <h1 className="h1" style={{ marginTop: 120 }}>kelve doesn’t show this any more.</h1>
        <p className="p soft" style={{ marginTop: 14 }}>It shows the work your agent hands over, for its debrief. <a className="link" href="#/">Go home</a></p>
      </main>
    </div>
  )
}
