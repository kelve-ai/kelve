// The app: kelve's screens on the ship, for the address.
//   #/, and the rest   kelve's screens (routes.ts); any other address goes home,
//                      or to arriving until the tour has been played or skipped
//   #/example          the app's own example, answered with no server
//   #/example/art      the art's gallery: every scene, moving and stopped
//   #/states           every state of every screen, in development only

import { landing, routeOf } from './routes'
import { lazy, Suspense, useEffect, useState } from 'react'
import type { Me } from './api/types'
import { isSignedOut, listen, onSignedOut } from './api/client'
import { SignedOut } from './screens/SignedOut'
import { Ship } from './ship/Ship'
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
  // Changes on the server, as they happen, once kelve knows who you are.
  const known = !!me.data
  useEffect(() => (known ? listen() : undefined), [known])
  if (out) return <SignedOut />
  if (!me.data) return <Loading error={me.error} />
  return <Shell me={me.data} />
}

function Shell({ me }: { me: Me }) {
  const parts = useRoute()
  const route = routeOf(parts)
  const to = landing(route, me)
  // An address kelve doesn't have, an older kelve's among them, goes home.
  const moved = !route || to !== route
  useEffect(() => {
    if (moved) location.replace(to.screen === 'arrive' ? '#/arrive' : '#/')
  }, [moved, to.screen])
  if (moved) return <Loading />
  return <Ship route={to} me={me} />
}
