// The persona loop's screens (docs/persona.md, boards Ways to CompareA): the
// decision log, its questions, how you decide and comparing. What they
// share: whether kelve's model has a key, where the person was in a log,
// and how numbers and the agent's text are said.

import type { LogDecision, ModelView, PersonaView } from './api/types'
import { useLoad } from './useLoad'

let lastReady: boolean | undefined
try {
  const kept = localStorage.getItem('kelve.loop')
  lastReady = kept === null ? undefined : kept === 'on'
} catch {
  // Read from the server each time instead.
}

/**
 * Whether kelve's own model has a key: until it has, home asks for one. As
 * it was last time until the server says, so home doesn't change under the
 * person; unknown the very first time. In the example, it has one unless
 * `as=needs-key`.
 */
export function useModelReady(example?: boolean): boolean | undefined {
  const model = useLoad<ModelView>(example ? null : '/api/settings/model', ['settings'])
  if (example) return new URLSearchParams(location.hash.split('?')[1] ?? '').get('as') !== 'needs-key'
  const ready = model.data ? model.data.ready : lastReady
  if (model.data && ready !== lastReady) {
    lastReady = ready
    try {
      localStorage.setItem('kelve.loop', ready ? 'on' : 'off')
    } catch {
      // Kept for this page only.
    }
  }
  return ready
}

/** Where the person was in a log, and in its questions, kept while kelve is open. */
export type LogPlace = {
  /** The decision or fold in focus: `d12` or `f0`. */
  cur: string | null
  /** Whether it's opened. */
  open: boolean
  /** The requests whose smaller decisions are unfolded. */
  unfolded: number[]
  /** The question the person is on, by its decision, when they left it for the log. */
  asking: number | null
}

const places = new Map<number, LogPlace>()

export function logPlace(handover: number): LogPlace {
  let p = places.get(handover)
  if (!p) {
    p = { cur: null, open: false, unfolded: [], asking: null }
    places.set(handover, p)
  }
  return p
}

const WORDS = ['no', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten']

/** A small number in words, as the boards say it: "five". */
export const count = (n: number) => WORDS[n] ?? String(n)

/** "Three questions", "One question". */
export function questionsSaid(n: number): string {
  const w = count(n)
  return `${w.charAt(0).toUpperCase()}${w.slice(1)} ${n === 1 ? 'question' : 'questions'}`
}

/** "once", "twice", "three times". */
export const times = (n: number) => (n === 1 ? 'once' : n === 2 ? 'twice' : `${count(n)} times`)

/** Whether a decision's account doesn't match what it did. */
export const mismatched = (d: LogDecision) => d.checked === 'contradicted' || d.mismatches.length > 0

/** The rule kept from the person's words on a decision: an answer or a correction, once kelve's model has written it down. */
export function ruleFrom(persona: PersonaView | undefined, decision: number) {
  return persona?.records.find((r) => r.state.kind === 'active' && r.inputs.some((i) => i.decision === decision))
}

/** Whether the person's words on a decision are waiting for kelve's model. */
export function waitingOn(persona: PersonaView | undefined, decision: number): boolean {
  return !!persona?.waiting.some((i) => i.decision === decision)
}

/** The one grey line after the person's words: what their agent will now do. */
export function willNow(persona: PersonaView | undefined, decision: number): string {
  const r = ruleFrom(persona, decision)
  if (r) return `Your agent will now be told: ${r.rule}`
  return 'kelve is writing this down as a rule for your agent.'
}

/** The title of work, as it reads after "Your agent handed over": "the CSV export" stays, "Retries that back off" goes lower case. */
export function inSentence(title: string): string {
  if (title.length > 1 && title[1] === title[1].toUpperCase() && /[A-Z]/.test(title[1])) return title
  return `${title.charAt(0).toLowerCase()}${title.slice(1)}`
}
