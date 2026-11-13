// kelve's screens, by their address after `#/`:
//   (nothing)                   home: kelve 0.2.0, being built
//   settings/<section>          settings: kelve's model, agents, appearance, privacy, about
// Any other address, an older kelve's among them, goes home (App).

export const SECTIONS = ['model', 'agent', 'appearance', 'privacy', 'about'] as const
export type Section = (typeof SECTIONS)[number]

export type Route = { screen: 'home' } | { screen: 'settings'; section: Section }

/** The screen an address's parts name, or none: `home` is the example's own name for home. */
export function routeOf(parts: string[]): Route | null {
  const [a = '', b, c] = parts
  const none = (...rest: Array<string | undefined>) => rest.every((p) => p === undefined || p === '')
  if ((a === '' || a === 'home') && none(b)) return { screen: 'home' }
  if (a === 'settings' && none(b)) return { screen: 'settings', section: 'model' }
  if (a === 'settings' && SECTIONS.includes(b as Section) && none(c)) return { screen: 'settings', section: b as Section }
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
