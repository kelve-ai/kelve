// Times as people say them: "just now", "this morning", "on Friday".
// Rough times only, never clock times.

import type { Timestamp } from './api/types'

const DAY = 24 * 60 * 60 * 1000

function startOfDay(d: Date) {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
}

/** When something happened, roughly: "just now", "this morning", "yesterday", "on Friday", "on 3 October". */
export function roughly(at: Timestamp, now = new Date()): string {
  const t = new Date(at)
  if (Number.isNaN(t.getTime())) return 'a while ago'
  const ago = now.getTime() - t.getTime()
  if (ago < 5 * 60 * 1000) return 'just now'
  const days = Math.round((startOfDay(now) - startOfDay(t)) / DAY)
  if (days <= 0) {
    if (ago < 60 * 60 * 1000) return 'in the last hour'
    const h = t.getHours()
    return h < 12 ? 'this morning' : h < 18 ? 'this afternoon' : 'this evening'
  }
  if (days === 1) return 'yesterday'
  if (days < 7) return `on ${t.toLocaleDateString('en-GB', { weekday: 'long' })}`
  return `on ${dayMonth(at)}`
}

/** "3 October". */
function dayMonth(at: Timestamp): string {
  return new Date(at).toLocaleDateString('en-GB', { day: 'numeric', month: 'long' })
}


/** What kelve calls the person's agent: the name they gave it, or "your agent" until they give one ("Your agent", to start a sentence). */
export function called(name: string | undefined, start = false): string {
  const n = name?.trim()
  if (n) return n
  return start ? 'Your agent' : 'your agent'
}
