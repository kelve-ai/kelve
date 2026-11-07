// What each state of a part of a skill is called, everywhere it shows: the
// skills page, a part, the end of a debrief, Your agent's squares and home's
// timeline use these words and no others.

import type { PartCheck } from '../api/types'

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
