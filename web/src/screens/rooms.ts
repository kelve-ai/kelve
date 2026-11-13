// What the quarters, the log and Outside share: their words for times and
// counts, the agents a list names, and where a line came from.

import type { LineView, Timestamp } from '../api/types'
import { hrefOf } from '../routes'

/** "1 reminder", "3 reminders". */
export function count(n: number, word: string): string {
  return `${n} ${word}${n === 1 ? '' : 's'}`
}

/** "13 November". */
export function dayMonth(at: Timestamp): string {
  return new Date(at).toLocaleDateString('en-GB', { day: 'numeric', month: 'long' })
}

/** "14:05", on this computer's clock. */
export function clock(at: Timestamp): string {
  const t = new Date(at)
  return `${String(t.getHours()).padStart(2, '0')}:${String(t.getMinutes()).padStart(2, '0')}`
}

/** The day a session was: "Today", "Yesterday", "Friday", or "3 October". */
export function day(at: Timestamp, now = new Date()): string {
  const start = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
  const t = new Date(at)
  const days = Math.round((start(now) - start(t)) / 86_400_000)
  if (days <= 0) return 'Today'
  if (days === 1) return 'Yesterday'
  if (days < 7) return t.toLocaleDateString('en-GB', { weekday: 'long' })
  return dayMonth(at)
}

/** Names as a sentence lists them: "Claude Code", "Claude Code and Codex", "A, B and C". */
export function listed(names: string[]): string {
  if (names.length < 2) return names.join('')
  return `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`
}

/** Where a line came from, to go to: the task in the sandbox, or the line of a session in the log. */
export function originHref(l: LineView, example?: boolean): string | null {
  const o = l.origin
  if (o.kind === 'task') return hrefOf(`sim/${o.task}`, example)
  if (o.kind === 'session') return hrefOf(`log/${encodeURIComponent(o.session)}?line=${o.seq}`, example)
  return null
}
