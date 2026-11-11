// The keys on kelve's buttons. Each is the letter alone, and with Option (Alt
// elsewhere) while you're writing, when a letter alone would be a letter. Going
// by the key's place, so what Option types there doesn't matter. Digits and
// brackets stay out of it: Option+3 is how a UK keyboard types #.

import { useEffect, useRef } from 'react'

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

/**
 * The loop's screens' keys (boards Language and Ways), in one handler a
 * screen: `on` is given the key as the screen names it, a letter, ↵, Esc,
 * ↑, ↓, ←, →, ⌫, or a digit, and says whether it used it. A letter alone
 * is a key only where nothing is being written; while writing it's ⌥ and
 * the letter, and the rest of the keyboard writes. Never with ⌘ or Ctrl.
 */
export type ScreenKey = { key: string; writing: boolean; empty: boolean; event: KeyboardEvent }

const NAMED: Record<string, string> = { Enter: '↵', Escape: 'esc', ArrowDown: '↓', ArrowUp: '↑', ArrowLeft: '←', ArrowRight: '→', Backspace: '⌫', Delete: '⌫' }

/** What a key press is to a loop screen, or null when it's only writing. */
export function screenKey(e: KeyboardEvent): ScreenKey | null {
  if (e.metaKey || e.ctrlKey || e.isComposing) return null
  const t = e.target instanceof HTMLElement ? e.target : null
  const field = t?.closest('input, textarea, select, [contenteditable="true"]') as HTMLInputElement | HTMLTextAreaElement | null
  const writing = !!field
  const empty = !field || !('value' in field) || field.value === ''
  const { key, held } = keyOf(e)
  if (held) return /^[a-z]$/.test(key) ? { key, writing, empty, event: e } : null
  if (e.altKey) return null
  const named = NAMED[e.key]
  // Shift and ↵ is a new line, where there's writing.
  if (named === '↵' && e.shiftKey) return null
  if (named) return { key: named, writing, empty, event: e }
  if (e.shiftKey) return null
  // A letter or a digit alone, where nothing is being written.
  if (!writing && /^[a-z0-9]$/.test(e.key)) return { key: e.key, writing, empty, event: e }
  return null
}

/** Listens for a loop screen's keys while it shows: `on` says whether it used each, and what it uses goes no further. */
export function useScreenKeys(on: (k: ScreenKey) => boolean | void) {
  const latest = useRef(on)
  latest.current = on
  useEffect(() => {
    const listen = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return
      const k = screenKey(e)
      if (k && latest.current(k)) e.preventDefault()
    }
    window.addEventListener('keydown', listen)
    return () => window.removeEventListener('keydown', listen)
  }, [])
}
