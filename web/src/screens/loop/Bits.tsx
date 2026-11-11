// What the loop's screens are drawn with: the agent's text with its `code`,
// and writing in the page, as the words will be kept (boards Language, LogA).

import { Fragment, forwardRef, useEffect, useImperativeHandle, useRef } from 'react'
import { NOT_A_LOGIN } from '../../ui/kit'

/** Text with `code` in it: the code as code, never its backticks. */
export function Coded({ text }: { text: string }) {
  const bits = text.split('`')
  if (bits.length % 2 === 0) return <>{text}</>
  return <>{bits.map((b, i) => (i % 2 ? <code key={i}>{b}</code> : <Fragment key={i}>{b}</Fragment>))}</>
}

/** The address of the example's `as`. */
export const asOf = () => new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')

/** Where a path after `#/` is, in the app or the example. */
export const hrefTo = (path: string, example?: boolean) => (example ? `#/example/${path || 'home'}` : `#/${path}`)

/**
 * Writing straight in the page: no box and no border, the caret in kelve's
 * red, growing with what's written. The screen's keys decide what ↵ and Esc
 * do.
 */
export const Write = forwardRef<HTMLTextAreaElement, {
  value: string
  onChange: (text: string) => void
  placeholder: string
  label: string
  autoFocus?: boolean
}>(function Write({ value, onChange, placeholder, label, autoFocus }, ref) {
  const el = useRef<HTMLTextAreaElement>(null)
  useImperativeHandle(ref, () => el.current as HTMLTextAreaElement)
  useEffect(() => {
    const t = el.current
    if (!t) return
    t.style.height = '0px'
    t.style.height = `${t.scrollHeight}px`
  }, [value])
  useEffect(() => {
    const t = el.current
    if (!autoFocus || !t) return
    t.focus({ preventScroll: true })
    t.setSelectionRange(t.value.length, t.value.length)
  }, [autoFocus])
  return (
    <textarea
      ref={el}
      className="s-write"
      rows={1}
      value={value}
      placeholder={placeholder}
      aria-label={label}
      spellCheck
      onChange={(e) => onChange(e.target.value)}
      {...NOT_A_LOGIN}
    />
  )
})
