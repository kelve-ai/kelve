// The keys on kelve's buttons. Each is the letter alone, and with Option (Alt
// elsewhere) while you're writing, when a letter alone would be a letter. Going
// by the key's place, so what Option types there doesn't matter. Digits and
// brackets stay out of it: Option+3 is how a UK keyboard types #.

export const MAC = typeof navigator !== 'undefined' && /Mac/.test(navigator.platform)
const HELD = MAC ? '⌥' : 'Alt+'

/** What a key means here: the letter, whichever way it was asked for, or null if it's nothing to us. */
export function keyOf(e: KeyboardEvent): { key: string; held: boolean } {
  if (!e.altKey || e.ctrlKey || e.metaKey) return { key: e.key, held: false }
  if (/^Key[A-Z]$/.test(e.code)) return { key: e.code.slice(3).toLowerCase(), held: true }
  if (e.code === 'ArrowUp') return { key: '[', held: true }
  if (e.code === 'ArrowDown') return { key: ']', held: true }
  return { key: '', held: true }
}

/** What Skip, in the answer's own editor, says to the question page as it's clicked: the event rises from it. */
export const SKIP = 'kelve-skip'

/** A letter's key as it's pressed while you're writing: ⌥S on a Mac, Alt+S elsewhere. */
export const heldKey = (k: string) => `${HELD}${k.toUpperCase()}`

/** A key, as a button shows it: while you're writing, what it takes then. */
export function Key({ k }: { k: string }) {
  const writing = /^[a-z]$/.test(k) ? `${HELD}${k}` : k === '[' ? `${HELD}↑` : k === ']' ? `${HELD}↓` : undefined
  return <kbd aria-hidden="true" data-w={writing}>{k}</kbd>
}
