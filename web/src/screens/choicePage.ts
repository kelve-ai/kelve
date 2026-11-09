// A choice in a debrief is one markdown page (board DebriefMdInk): your
// agent's question as its heading, a line of why and its ways into a rule,
// then what you write. Everything on it is editable. What your agent wrote
// reads in its ink until you change it; what you wrote, or changed, is yours,
// and only that is taught. Research lands under its question the same way.
//
// Which words are whose isn't kept anywhere: a line is your agent's while
// it's exactly as your agent wrote it.

import type { DecisionView, HintKind } from '../api/types'

/** How each way into a rule starts its line. */
export const HINT_WORDS: Record<HintKind, string> = {
  mistake: 'A mistake I make',
  default: 'A default',
  step: 'A step I skip',
}

const QUESTION = /^\s*\?\s*(\S.*)$/
const asked = (text: string) => text.trim().replace(/\s+/g, ' ').toLowerCase()
const same = (line: string) => line.trim()

/** What your agent wrote on a choice, as the page starts. */
export function preambleOf(a: DecisionView, ask: string): string {
  const hints = a.hints.map((h) => `- **${HINT_WORDS[h.kind]}:** ${h.text}`)
  return [`### ${ask}`, a.why.trim(), hints.join('\n')].filter(Boolean).join('\n\n')
}

/** Research as it goes into the page: without the heading it's written under. */
export function researchBody(markdown: string): string {
  return markdown.replace(/^\s*#{1,6}[^\n]*\n+/, '').trim()
}

/** Every line your agent wrote on this page: its preamble and what it found. */
export function agentLines(a: DecisionView, ask: string): Set<string> {
  const texts = [preambleOf(a, ask), ...a.questions.flatMap((q) => (q.state === 'ready' && q.markdown ? [researchBody(q.markdown)] : []))]
  return new Set(texts.flatMap((t) => t.split('\n')).map(same).filter(Boolean))
}

/** Whether a line is still as your agent wrote it. */
export const isAgents = (line: string, agent: Set<string>) => !!line.trim() && agent.has(same(line))

/** The page to start from: what was kept, or your agent's preamble with anything kept from before it. */
export function pageOf(a: DecisionView, ask: string, kept: string): string {
  // A page kept since it was one still holds something your agent wrote, or starts with the question as you made it.
  const agent = agentLines(a, ask)
  if (/^###\s/.test(kept) || kept.split('\n').some((l) => isAgents(l, agent))) return kept
  const pre = preambleOf(a, ask)
  return kept.trim() ? `${pre}\n\n${kept.trim()}` : `${pre}\n\n`
}

/**
 * Research that's back and not yet in the page goes under its question, as
 * text of yours to keep, change or delete. Each is placed once: `placed`
 * says which went in, so they're never put back.
 */
export function withResearch(text: string, a: DecisionView, done: Set<number>): { text: string; placed: number[] } {
  let out = text
  const placed: number[] = []
  for (const q of a.questions) {
    if (q.state !== 'ready' || !q.markdown || q.placed || done.has(q.id)) continue
    const body = researchBody(q.markdown)
    const lines = out.split('\n')
    const at = lines.findIndex((l) => {
      const m = QUESTION.exec(l)
      return !!m && asked(m[1]) === asked(q.question)
    })
    if (at < 0) out = `${out.trimEnd()}\n\n${body}\n`
    else {
      const rest = lines.slice(at + 1).join('\n').replace(/^\n+/, '')
      out = `${lines.slice(0, at + 1).join('\n')}\n\n${body}\n\n${rest}`.replace(/\n{3,}$/, '\n\n')
    }
    placed.push(q.id)
  }
  return { text: out, placed }
}

/** What's yours on the page, to teach: every line you wrote or changed, without the marks that only make it a page. */
export function yoursIn(text: string, agent: Set<string>): string {
  const labels = Object.values(HINT_WORDS).join('|')
  const lead = new RegExp(`^(\\s*[-*+]\\s+)?\\*\\*(${labels}):\\*\\*\\s*`)
  const out: string[] = []
  let fence = false
  for (const line of text.split('\n')) {
    if (/^\s*(`{3,}|~{3,})/.test(line)) fence = !fence
    if (!fence && (QUESTION.test(line) || isAgents(line, agent))) {
      if (out.length && out[out.length - 1] !== '') out.push('')
      continue
    }
    out.push(fence ? line : line.replace(/^\s*#{1,6}\s+/, '').replace(lead, '$1'))
  }
  const words = out.join('\n').replace(/\n{3,}/g, '\n\n').trim()
  // One line, carried on from the list above it, is a sentence, not a list.
  return words.includes('\n') ? words : words.replace(/^[-*+]\s+/, '')
}

/** Whether words chosen on the page are only your agent's, as it wrote them. */
export function onlyAgents(words: string, agent: Set<string>): boolean {
  const lines = words.split('\n').map(same).filter(Boolean)
  return lines.length > 0 && lines.every((l) => [...agent].some((x) => x.includes(l)))
}
