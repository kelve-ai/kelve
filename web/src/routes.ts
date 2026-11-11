// kelve's screens, by their address after `#/`:
//   (nothing)                   home
//   teach/<skill>               going deeper in a skill: its pile, a question at a time
//   q/<debrief>                 the one question at a hand-over
//   change/<id>                 work handed over with a debrief: its question
//   handover/<id>               work handed over with no debrief, file by file
//   skills, skills/<name>       your skills, and one of them
//   skills/new                  writing a new one
//   skills/suggested/<id>       a skill kelve suggests
//   agent                       your agent
//   agent/look                  changing how it looks: a focus moment, back to your agent
//   agent/score/new             your agent, the verified run's step open
//   settings/<section>          settings: agent, model, account, checks, reading, privacy, about
//   welcome                     meeting your agent, once its first part holds
//   first-run                   the first question, or what kelve needs for one
//   log/<handover>              the decision log of work handed over, while kelve's model has a key
//   log/<handover>/questions    its questions, one at a time
//   decide                      the persona that's on: the rules your agent is given
//   persona/<id>                a persona, opened from home
//   compare                     comparing: a past task redone, picked blind, then revealed
// Work your agent handed over (#/o/<id>) is App's own: it leads to its question, or the change file by file.

export const SECTIONS = ['agent', 'model', 'account', 'checks', 'reading', 'privacy', 'about'] as const
export type Section = (typeof SECTIONS)[number]

export type Route =
  | { screen: 'home' }
  | { screen: 'teach'; skill: string }
  | { screen: 'question'; id: string }
  | { screen: 'change'; id: string }
  | { screen: 'handover'; id: string }
  | { screen: 'skills' }
  | { screen: 'skill'; name: string }
  | { screen: 'skill-new' }
  | { screen: 'skill-suggested'; id: string }
  | { screen: 'agent' }
  | { screen: 'look' }
  | { screen: 'score-new' }
  | { screen: 'settings'; section: Section }
  | { screen: 'welcome' }
  | { screen: 'first-run' }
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
  if (a === 'teach' && b && none(c)) return { screen: 'teach', skill: b }
  if (a === 'q' && b && none(c)) return { screen: 'question', id: b }
  if (a === 'change' && b && none(c)) return { screen: 'change', id: b }
  if (a === 'handover' && b && none(c)) return { screen: 'handover', id: b }
  if (a === 'skills' && none(b)) return { screen: 'skills' }
  if (a === 'skills' && b === 'new' && none(c)) return { screen: 'skill-new' }
  if (a === 'skills' && b === 'suggested' && c && none(d)) return { screen: 'skill-suggested', id: c }
  if (a === 'skills' && b && none(c)) return { screen: 'skill', name: b }
  if (a === 'agent' && none(b)) return { screen: 'agent' }
  if (a === 'agent' && b === 'look' && none(c)) return { screen: 'look' }
  if (a === 'agent' && b === 'score' && c === 'new' && none(d)) return { screen: 'score-new' }
  if (a === 'settings' && none(b)) return { screen: 'settings', section: 'agent' }
  if (a === 'settings' && SECTIONS.includes(b as Section) && none(c)) return { screen: 'settings', section: b as Section }
  if (a === 'welcome' && none(b)) return { screen: 'welcome' }
  if (a === 'first-run' && none(b)) return { screen: 'first-run' }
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

/** The header's places. */
export type Place = 'home' | 'skills' | 'decide' | 'agent' | 'settings'

/** Which of the header's places a screen is under. */
export function placeOf(route: Route): Place | null {
  switch (route.screen) {
    case 'home':
    case 'log':
    case 'questions':
    case 'teach':
    case 'question':
    case 'change':
    case 'handover':
      return 'home'
    case 'skills':
    case 'skill':
    case 'skill-new':
    case 'skill-suggested':
      return 'skills'
    case 'agent':
    case 'look':
    case 'score-new':
      return 'agent'
    case 'settings':
      return 'settings'
    case 'decide':
    case 'persona':
    case 'compare':
      return 'home'
    case 'welcome':
    case 'first-run':
      return null
  }
}

/**
 * Whether a screen is a focus moment (board LoopHeader): doing one thing,
 * with no header, only "Home Esc" in the corner, or "Your agent Esc" while
 * changing how it looks. The rest, where you look around, have the header
 * at the top, scrolling away with the page.
 */
export function isFocus(route: Route): boolean {
  return ['teach', 'question', 'change', 'handover', 'welcome', 'first-run', 'look', 'log', 'questions', 'compare', 'decide', 'persona'].includes(route.screen)
}
