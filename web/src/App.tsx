// The app: the top of every page, and the screen for the address.
//   #/, and the rest   kelve's screens (routes.ts); any other address goes home
//   #/example          the app's own example, answered with no server
//   #/example/art      the art's gallery: every scene, moving and stopped
//   #/states           every state of every screen, in development only

import { lazy, Suspense, useEffect, useState } from 'react'
import type { Me, Settings } from './api/types'
import { isSignedOut, listen, onSignedOut } from './api/client'
import { SignedOut } from './screens/SignedOut'
import { Screen } from './screens/Screen'
import { routeOf } from './routes'
import { useLoad } from './useLoad'
import { Loading } from './Loader'

const Example = lazy(() => import('./screens/Example').then((m) => ({ default: m.Example })))
const ArtGallery = lazy(() => import('./art/gallery/Gallery').then((m) => ({ default: m.ArtGallery })))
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
  if (location.hash.startsWith('#/example/art')) return <Suspense fallback={<Loading />}><ArtGallery /></Suspense>
  if (location.hash.startsWith('#/example')) return <Suspense fallback={<Loading />}><Example /></Suspense>
  if (import.meta.env.DEV && location.hash.startsWith('#/states')) return <Suspense fallback={<Loading />}><States /></Suspense>
  return <Kelve />
}


function Kelve() {
  const out = useSignedOut()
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
  return <Shell />
}

function Shell() {
  const parts = useRoute()
  const [screen, a] = parts
  const route = routeOf(parts)
  // Every page opens at its top, not where the last one was.
  useEffect(() => {
    window.scrollTo(0, 0)
  }, [screen, a])
  // An address kelve doesn't have, an older kelve's among them, goes home.
  useEffect(() => {
    if (!route) location.replace('#/')
  }, [route])
  if (route) return <Screen route={route} />
  return <Loading />
}
