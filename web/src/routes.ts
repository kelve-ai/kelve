// kelve's screens, by their address after `#/`:
//   (nothing)                   home: the work handed over, and the personas
//   log/<handover>              the decision log of work handed over
//   log/<handover>/questions    its questions, one at a time
//   decide                      the persona that's on: the rules your agent is given
//   persona/<id>                a persona, opened from home
//   compare                     comparing: a past task redone, picked blind, then revealed
//   settings/<section>          settings: kelve's model, agents, reading, privacy, about
// Any other address, an older kelve's among them, goes home (App).

export const SECTIONS = ['model', 'agent', 'reading', 'privacy', 'about'] as const
export type Section = (typeof SECTIONS)[number]

export type Route =
  | { screen: 'home' }
  | { screen: 'settings'; section: Section }
  | { screen: 'log'; handover: number }
  | { screen: 'questions'; handover: number }
  | { screen: 'decide' }
  | { screen: 'persona'; id: number }
  | { screen: 'compare' }

/** The screen an address's parts name, or none: `home` is the example's own name for home. */
export function routeOf(parts: string[]): Route | null {
  const [a = '', b, c, d] = parts
  const none = (...rest: Array<string | undefined>) => rest.every((p) => p === undefined || p === '')
  if ((a === '' || a === 'home') && none(b)) return { screen: 'home' }
  if (a === 'settings' && none(b)) return { screen: 'settings', section: 'model' }
  if (a === 'settings' && SECTIONS.includes(b as Section) && none(c)) return { screen: 'settings', section: b as Section }
  if (a === 'log' && Number(b) > 0 && none(c)) return { screen: 'log', handover: Number(b) }
  if (a === 'log' && Number(b) > 0 && c === 'questions' && none(d)) return { screen: 'questions', handover: Number(b) }
  if (a === 'decide' && none(b)) return { screen: 'decide' }
  if (a === 'persona' && Number(b) > 0 && none(c)) return { screen: 'persona', id: Number(b) }
  if (a === 'compare' && none(b)) return { screen: 'compare' }
  return null
}

/**
 * Where a path after `#/` is: in the app, or in its example, which answers
 * with no server and whose home is `#/example/home`.
 */
export function hrefOf(path: string, example?: boolean): string {
  if (!example) return `#/${path}`
  return `#/example/${path || 'home'}`
}

/** The header's places: home, and settings. */
export type Place = 'home' | 'settings'

/** Which of the header's places a screen is under. */
export function placeOf(route: Route): Place {
  return route.screen === 'settings' ? 'settings' : 'home'
}

/**
 * Whether a screen is a focus moment (board LoopHeader): doing one thing,
 * with no header, only "Home Esc" in the corner. Home and settings, where
 * you look around, have the header at the top, scrolling away with the page.
 */
export function isFocus(route: Route): boolean {
  return ['log', 'questions', 'compare', 'decide', 'persona'].includes(route.screen)
}
