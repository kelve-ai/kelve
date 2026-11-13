// A key pasted in, shown masked, for kelve's model in Settings: a plain
// text field, never a password one, so a browser never offers to save it as
// a login.

import { useEffect, useRef } from 'react'
import { NOT_A_LOGIN } from './kit'

/** The beginnings of keys, kept as they're shown. */
const PREFIXES = ['sk-ant-oat01-', 'sk-ant-api03-', 'sk-or-v1-', 'sk-proj-', 'sk-ant-', 'sk-or-', 'sk-test-', 'sk-', 'AIza']

/** A key as it's shown: its kind's beginning, then dots. */
export function masked(key: string): string {
  if (!key) return ''
  const pre = PREFIXES.find((p) => key.startsWith(p) && key.length > p.length) ?? ''
  return pre + '•'.repeat(Math.min(16, Math.max(1, key.length - pre.length)))
}

/**
 * A key or token, pasted in: a plain text field, never a password one, so a
 * browser never offers to save it as a login, shown masked as it's kept
 * (`sk-or-••••`). A key is pasted or typed in, and taken out whole.
 */
export function KeyField({ value, onChange, className, placeholder, label, inputRef, autoFocus }: {
  value: string
  onChange: (key: string) => void
  className?: string
  placeholder?: string
  label: string
  inputRef?: React.Ref<HTMLInputElement>
  autoFocus?: boolean
}) {
  const own = useRef<HTMLInputElement>(null)
  const key = useRef(value)
  key.current = value
  const change = useRef(onChange)
  change.current = onChange
  useEffect(() => {
    const el = own.current
    if (!el) return
    // What's typed or pasted changes the key, never what's shown: all of it
    // chosen, or nothing there yet, and it's replaced; else it's added to.
    const before = (e: InputEvent) => {
      const all = el.selectionStart === 0 && el.selectionEnd === el.value.length
      if (e.inputType.startsWith('delete')) {
        e.preventDefault()
        change.current('')
      } else if (e.inputType.startsWith('insert') && e.inputType !== 'insertFromPaste' && e.inputType !== 'insertLineBreak') {
        const text = (e.data ?? e.dataTransfer?.getData('text/plain') ?? '').replace(/\s/g, '')
        e.preventDefault()
        change.current(all ? text : key.current + text)
      }
    }
    const paste = (e: ClipboardEvent) => {
      e.preventDefault()
      const text = (e.clipboardData?.getData('text/plain') ?? '').trim()
      const all = el.selectionStart === 0 && el.selectionEnd === el.value.length
      change.current(all ? text : key.current + text)
    }
    el.addEventListener('beforeinput', before)
    el.addEventListener('paste', paste)
    return () => {
      el.removeEventListener('beforeinput', before)
      el.removeEventListener('paste', paste)
    }
  }, [])
  const setRefs = (el: HTMLInputElement | null) => {
    own.current = el
    if (typeof inputRef === 'function') inputRef(el)
    else if (inputRef) (inputRef as React.MutableRefObject<HTMLInputElement | null>).current = el
  }
  return (
    <input
      {...NOT_A_LOGIN}
      ref={setRefs}
      className={className}
      type="text"
      inputMode="text"
      spellCheck={false}
      autoCapitalize="off"
      autoCorrect="off"
      autoFocus={autoFocus}
      value={masked(value)}
      // Anything a browser changes without saying so first (a drop, say): the key is what was added.
      onChange={(e) => {
        const now = e.target.value
        const shown = masked(value)
        if (now.length < shown.length) onChange('')
        else onChange(now.startsWith(shown) ? value + now.slice(shown.length) : now)
      }}
      placeholder={placeholder}
      aria-label={label}
    />
  )
}
