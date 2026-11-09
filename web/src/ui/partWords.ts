// What each state of a part of a skill is called, everywhere it shows: the
// skills page, a part, the end of a debrief, Your agent's squares and home's
// timeline use these words and no others.

import type { CheckVerdict, PartCheck } from '../api/types'

export const PART_WORDS: Record<PartCheck, string> = {
  works: 'Works',
  noDifference: 'Changed nothing',
  failed: 'Failed',
  held: 'Held',
  notChecked: 'Not checked yet',
  waiting: 'Waiting for your agent',
  checking: 'Checking now',
}

/** The states a square can show, in the order the key draws them. */
export const KEY_ORDER: PartCheck[] = ['works', 'held', 'noDifference', 'failed', 'checking', 'waiting', 'notChecked']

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
