// The app's own example, answered from what the sandbox recorded, with no
// server: the states gallery and the screenshot tests draw every screen from
// it. #/example alone is the example's home. `theme=light` or `theme=dark`
// after the address draws it that way; `as=update` draws a newer kelve out,
// in settings; `as=signed-in` and `as=opening` the account signed in, and
// signing in; `as=new` the quarters and the log before anything is named,
// learnt or written. kelve's screens have their addresses after #/example/ too
// (routes.ts), home as #/example/home, and #/example/kit shows every
// control; `as=toast` shows its toast.

import { useEffect, useState } from 'react'
import { answerFromExample, type Fixture } from '../api/client'
import type { LineView, Me, PersonaView, SessionRow, UpdateView } from '../api/types'
import { ledger } from '../example/ledger'
import { Loading } from '../Loader'
import { hrefOf, routeOf } from '../routes'
import { Ship } from '../ship/Ship'
import { exampleModel } from '../example/model'
import { Kit } from './Kit'

/** The example's own screens: the rest are kelve's screens under its header, or its controls. */
const OWN = ['', 'kit']

/** The screen the example's address names. */
function screenOf(hash: string): string {
  const [, screen = ''] = hash.split('?')[0].replace(/^#\//, '').split('/')
  return screen
}

export function Example() {
  const [f, setF] = useState<Fixture | null>(null)
  // Drawn again as its address changes: the header's links lead between screens.
  const [hash, setHash] = useState(location.hash)
  useEffect(() => {
    const on = () => setHash(location.hash)
    window.addEventListener('hashchange', on)
    return () => window.removeEventListener('hashchange', on)
  }, [])
  const screen = screenOf(hash)
  // Nothing after it: home, where the example starts, drawn as asked.
  const bare = screen === ''
  useEffect(() => {
    const query = location.hash.split('?')[1]
    if (bare) location.replace(`${hrefOf('', true)}${query ? `?${query}` : ''}`)
  }, [bare])
  useEffect(() => {
    const theme = new URLSearchParams(location.hash.split('?')[1] ?? '').get('theme')
    if (theme === 'light' || theme === 'dark') document.documentElement.dataset.theme = theme
    void import('../example/example.json').then((m) => {
      const fixture = structuredClone(m.default) as unknown as Fixture
      const as = new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')
      // kelve is up to date; with `as=update`, a newer one is out.
      const update: UpdateView = as === 'update'
        ? { version: '0.2.0', newer: { version: '0.3.0', line: 'Lines your agent is given as it works.' } }
        : { version: '0.2.0', newer: null }
      fixture.answers['/api/update'] = update
      fixture.answers['/api/settings/model'] = exampleModel(as)
      // The long session, made here, with its line in the log's list.
      const lines = (fixture.answers['/api/persona'] as PersonaView).areas.flatMap((a) => a.lines)
      const line = (id: number) => lines.find((l) => l.id === id) as LineView
      const long = ledger({ test: line(1), hand: line(5) })
      fixture.answers['/api/sessions/ledger'] = long
      const row = (fixture.answers['/api/sessions'] as SessionRow[]).find((r) => r.id === 'ledger')
      if (row) Object.assign(row, { reminders: long.reminders, yourWay: long.yourWay.length })
      // An answer recorded for `as` takes the place of the usual one: `as=new`, before the agent has a name or has learnt anything.
      for (const key of Object.keys(fixture.answers).filter((k) => k.includes('?as='))) {
        const [path, was] = key.split('?as=')
        if (was === as) fixture.answers[path] = fixture.answers[key]
        delete fixture.answers[key]
      }
      const me = fixture.answers['/api/me'] as Me
      me.account = { signedIn: as === 'signed-in', opening: as === 'opening' }
      me.hasKey = as !== 'no-key'
      answerFromExample(fixture)
      setF(fixture)
    })
  }, [screen])
  // kelve's screens under its header are answered from the example once it's
  // loaded; its controls need nothing from it.
  const route = OWN.includes(screen) ? null : routeOf(hash.split('?')[0].replace(/^#\//, '').split('/').slice(1).map((p) => decodeURIComponent(p)))
  if (route) return f ? <Ship route={route} me={f.answers['/api/me'] as Me} example /> : <Loading />
  if (screen === 'kit') return f ? <Kit /> : <Loading />
  if (!f || bare) return <Loading />
  return <Loading error="There’s no page here." />
}
