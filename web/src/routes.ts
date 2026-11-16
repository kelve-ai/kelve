// kelve's screens, by their address after `#/`:
//   (nothing)                   home: the card, the four rooms named under it
//   arrive                      arriving, until the tour has been played or skipped
//   tour                        the tour again, from settings
//   quarters, sim, port, log    the rooms, and the pages under each (PAGES), each with
//                               the window to itself: only the ship has a picture
//   settings/<section>          settings: account, kelve's model, agents, appearance, about
// Any other address, an older kelve's among them, goes home (App).

import type { ComponentType } from 'react'
import type { Me } from './api/types'
import type { AppRoom } from './art'
import { Compare } from './screens/Compare'
import { Log } from './screens/Log'
import { Look } from './screens/Look'
import { Outside } from './screens/Outside'
import { Quarters } from './screens/Quarters'
import { Session } from './screens/Session'
import { WhoIs } from './screens/WhoIs'
import { SandboxTask, SandboxTree, SandboxTry } from './screens/sandbox/Sandbox'

/** What a room's page is given: its room, the parts of its address it names, and whether it's in the example. */
export type PageProps = { room: AppRoom; params: Record<string, string>; example?: boolean }

/**
 * A page of a room, at its address under the room: `''` is the room's own
 * page, `':task'` a page with a part of its own. Each has the window to
 * itself, under the top bar. Its way back, at the top and on escape, is
 * home from a room's own page, the room's own page from the rest, or
 * `way`'s.
 */
export interface Page {
  room: AppRoom
  at: string
  Page: ComponentType<PageProps>
  way?: (params: Record<string, string>) => { to: string; name: string }
}

const HOME = () => ({ to: '', name: 'Home' })

/** Every room's pages, one line each: the first whose address matches is shown. */
export const PAGES: Page[] = [
  { room: 'quarters', at: '', Page: Quarters, way: HOME },
  { room: 'quarters', at: 'who', Page: WhoIs },
  { room: 'quarters', at: 'look', Page: Look },
  { room: 'quarters', at: 'compare', Page: Compare },
  { room: 'quarters', at: 'compare/:task', Page: Compare },
  { room: 'sim', at: '', Page: SandboxTree, way: HOME },
  { room: 'sim', at: ':task', Page: SandboxTask },
  { room: 'sim', at: ':task/try', Page: SandboxTry, way: (p) => ({ to: `sim/${encodeURIComponent(p.task)}`, name: 'Your flow' }) },
  { room: 'port', at: '', Page: Outside, way: HOME },
  { room: 'log', at: '', Page: Log, way: HOME },
  { room: 'log', at: ':session', Page: Session },
]

/** The four rooms, by their addresses: `port` is Outside. */
export const ROOMS: readonly AppRoom[] = ['quarters', 'sim', 'port', 'log']

/** What each room is called. */
export const ROOM_NAMES: Record<AppRoom, string> = { quarters: 'Quarters', sim: 'Sandbox', port: 'Outside', log: 'Log' }

export const SECTIONS = ['account', 'model', 'agents', 'appearance', 'about'] as const
export type Section = (typeof SECTIONS)[number]

export type Route =
  | { screen: 'home' }
  | { screen: 'arrive' }
  | { screen: 'tour' }
  | { screen: 'room'; room: AppRoom; page: Page; params: Record<string, string> }
  | { screen: 'settings'; section: Section }

/** A room's page, if one is at these parts of an address under it. */
function pageOf(room: AppRoom, parts: string[]): Route | null {
  for (const page of PAGES) {
    if (page.room !== room) continue
    const at = page.at ? page.at.split('/') : []
    if (at.length !== parts.length) continue
    const params: Record<string, string> = {}
    const matches = at.every((a, i) => {
      if (!a.startsWith(':')) return a === parts[i]
      params[a.slice(1)] = parts[i]
      return parts[i] !== ''
    })
    if (matches) return { screen: 'room', room, page, params }
  }
  return null
}

/** A room's own page. */
export function roomRoute(room: AppRoom): Route {
  return pageOf(room, []) as Route
}

/** The screen an address's parts name, or none: `home` is the example's own name for home. */
export function routeOf(parts: string[]): Route | null {
  const [a = '', b, c] = parts
  const none = (...rest: Array<string | undefined>) => rest.every((p) => p === undefined || p === '')
  if ((a === '' || a === 'home') && none(b)) return { screen: 'home' }
  if ((a === 'arrive' || a === 'tour') && none(b)) return { screen: a }
  if (ROOMS.includes(a as AppRoom)) {
    const rest = parts.slice(1)
    if (rest[rest.length - 1] === '') rest.pop()
    return pageOf(a as AppRoom, rest)
  }
  if (a === 'settings' && none(b)) return { screen: 'settings', section: 'account' }
  if (a === 'settings' && SECTIONS.includes(b as Section) && none(c)) return { screen: 'settings', section: b as Section }
  return null
}

/** Where an address leads: its screen; home, for one kelve doesn't have; arriving, from home, until the tour has been played or skipped. */
export function landing(route: Route | null, me: Me): Route {
  if (!route) return { screen: 'home' }
  if (route.screen === 'home' && !me.toured) return { screen: 'arrive' }
  return route
}

/** A route's address after `#/`. */
export function pathOf(route: Route): string {
  switch (route.screen) {
    case 'home':
      return ''
    case 'arrive':
    case 'tour':
      return route.screen
    case 'settings':
      return `settings/${route.section}`
    case 'room': {
      const rest = route.page.at.split('/').filter(Boolean).map((a) => encodeURIComponent(a.startsWith(':') ? route.params[a.slice(1)] : a))
      return [route.room, ...rest].join('/')
    }
  }
}

/**
 * Where a path after `#/` is: in the app, or in its example, which answers
 * with no server and whose home is `#/example/home`.
 */
export function hrefOf(path: string, example?: boolean): string {
  if (!example) return `#/${path}`
  return `#/example/${path || 'home'}`
}
