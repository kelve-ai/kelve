// How a part's check stands, in the same words everywhere it shows: the
// skills page's margin, the question page under a part, and home. One status:
// a dot in its state colour, the words, and what showed it.

import type { CheckProgress, CheckRun, CheckVerdict, PartCheck, PartVerdict } from '../api/types'

/** Whether a skill, by name, is How you work, kept as `everywhere`: it's never checked, so its parts show no state, and it can't be scored. */
export const neverChecked = (skill: string) => skill === 'everywhere'

/** Each verdict's state colour, as kelve's core gives it: holds, a grey finding, not, or waiting. */
export const VERDICT_COLOUR: Record<CheckVerdict, 'holds' | 'finding' | 'not' | 'waiting'> = {
  changes: 'holds',
  alreadyDoes: 'finding',
  notTakenUp: 'not',
  noClearChange: 'finding',
  notEnough: 'waiting',
  worse: 'not',
}

/** Each verdict in the person's words, as kelve's core says them (`CheckVerdict::words`): for drawings of the app. */
export const VERDICT_WORDS: Record<CheckVerdict, string> = {
  changes: 'Changes what your agent does',
  alreadyDoes: 'Your agent already does this',
  notTakenUp: 'Not taken up',
  noClearChange: 'No clear change',
  notEnough: 'Not enough yet',
  worse: 'Makes things worse',
}

/** A part checked before the six verdicts, as the verdict its state reads as. */
const VERDICT_OF: Partial<Record<PartCheck, CheckVerdict>> = { works: 'changes', noDifference: 'alreadyDoes', failed: 'notTakenUp' }

/** A status's dot: the state colours, and checking's own. */
export type StatusDot = 'unchecked' | 'waiting' | 'checking' | 'holds' | 'finding' | 'not'

/** How a part's check stands: its dot, the words, and what showed it, or how far it's got, in a sentence or none. */
export type Status = { dot: StatusDot; words: string; line: string }

/** What a status is read from: a part, as the skills page and the question page both have it. */
export type StatusOf = {
  check: PartCheck
  verdict: PartVerdict | null
  progress: CheckProgress | null
  /** What a check from before the six verdicts found. */
  hint?: string
  /** Its skill's check, while it's on. */
  run?: CheckRun | null
}

/** How a part's check stands, in the words every page uses. Never "0 of 0". */
export function statusOf(p: StatusOf): Status {
  const done = p.progress?.done ?? 0
  const of = p.progress?.of ?? 0
  const redone = of > 0 ? `${done} of ${of} past ${of === 1 ? 'task' : 'tasks'} redone` : ''
  if (p.check === 'checking') {
    if (p.run?.stage === 'comparing') return { dot: 'checking', words: 'Comparing the runs', line: '' }
    return { dot: 'checking', words: 'Checking it now', line: redone && done === 0 ? `${redone}, with it and without` : redone }
  }
  if (p.check === 'waiting') {
    if (p.run?.quiet) return { dot: 'waiting', words: 'Waiting for your agent', line: 'It went quiet, so the check waits for it again.' }
    return { dot: 'waiting', words: 'Waiting for your agent', line: done > 0 ? redone : '' }
  }
  if (p.verdict) return { dot: VERDICT_COLOUR[p.verdict.verdict], words: p.verdict.words, line: p.verdict.line }
  const old = VERDICT_OF[p.check]
  if (old) return { dot: VERDICT_COLOUR[old], words: VERDICT_WORDS[old], line: p.hint ?? '' }
  if (p.check === 'held') return { dot: 'holds', words: 'Followed in your work', line: p.hint ?? '' }
  return { dot: 'unchecked', words: 'Not checked yet', line: '' }
}

/** A status as one sentence, as the question page says it: "Not enough yet: none of your past work touches it so far." */
export function statusSaid(s: Status): string {
  const line = s.line.trim().replace(/\.$/, '')
  if (!line) return `${s.words}.`
  // Lower case to follow the colon, unless it starts with a name: "Claude Code", "SQL".
  const named = /^\S+\s/.test(line) ? /^[A-Z]\S*\s[A-Z]/.test(line) || /^[A-Z]{2}/.test(line) : /^[A-Z]{2}/.test(line)
  return `${s.words}: ${named ? line : `${line.charAt(0).toLowerCase()}${line.slice(1)}`}.`
}
