// kelve's controls, as the canvas draws them (styles in kit.css): buttons, a
// segmented choice, a switch, something to copy and a toast. One main action
// a screen, and it names what it does.

import { type ReactNode, useCallback, useEffect, useState } from 'react'

type BtnProps = {
  children?: ReactNode
  /** `primary`: the one main action; `secondary`: a white key beside it; `quiet`: words until pointed at. */
  kind?: 'primary' | 'secondary' | 'quiet'
  size?: 'small' | 'large'
  /** Only an icon: `label` says what it does. */
  icon?: boolean
  label?: string
  /** A toggle: on or off, read aloud as pressed. */
  pressed?: boolean
  /** A link that looks like a button. */
  href?: string
  onClick?: () => void
  disabled?: boolean
  type?: 'button' | 'submit'
  title?: string
}

const KIND = { primary: 'btn-p', secondary: 'btn-s', quiet: 'btn-g' }

export function Btn({ children, kind = 'secondary', size, icon, label, pressed, href, onClick, disabled, type = 'button', title }: BtnProps) {
  const cls = ['btn', KIND[kind], size === 'small' && 'btn-sm', size === 'large' && 'btn-lg', icon && 'btn-icon'].filter(Boolean).join(' ')
  if (href) {
    return (
      <a className={cls} href={disabled ? undefined : href} aria-disabled={disabled || undefined} aria-label={label} title={title ?? (icon ? label : undefined)} onClick={onClick}>
        {children}
      </a>
    )
  }
  return (
    <button type={type} className={cls} onClick={onClick} disabled={disabled} aria-label={label} aria-pressed={pressed} title={title ?? (icon ? label : undefined)}>
      {children}
    </button>
  )
}

/** A choice of a few, side by side: the chosen one a white key on a soft track. */
export function Segmented<T extends string>({ options, value, onChange, label, small }: {
  options: Array<{ value: T; label: ReactNode }>
  value: T
  onChange: (value: T) => void
  label: string
  small?: boolean
}) {
  return (
    <div className={`seg${small ? ' sm' : ''}`} role="group" aria-label={label}>
      {options.map((o) => (
        <button key={o.value} type="button" aria-pressed={o.value === value} onClick={() => onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </div>
  )
}

/** On or off, red when on. `label` is what it turns on. */
export function Toggle({ on, onChange, label, disabled }: { on: boolean; onChange: (on: boolean) => void; label: string; disabled?: boolean }) {
  return <button type="button" className="sw" role="switch" aria-checked={on} aria-label={label} disabled={disabled} onClick={() => onChange(!on)} />
}

/**
 * What every input, text area and editable text in kelve carries, so no
 * password manager takes it for a login: the attributes 1Password, LastPass,
 * Bitwarden, Dashlane and the browsers' own honour.
 */
export const NOT_A_LOGIN = {
  autoComplete: 'off',
  'data-1p-ignore': '',
  'data-lpignore': 'true',
  'data-bwignore': '',
  'data-form-type': 'other',
} as const

/**
 * Something to copy: a command, with a `$` before it, or words to say to an
 * agent, without one. Copy says Copied for a moment.
 */
export function CopyLine({ text, words }: { text: string; words?: boolean }) {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const t = window.setTimeout(() => setCopied(false), 1600)
    return () => window.clearTimeout(t)
  }, [copied])
  const copy = () => {
    void navigator.clipboard?.writeText(text).then(() => setCopied(true), () => {})
  }
  return (
    <div className={`copy${words ? ' words' : ''}`}>
      <span className="cwell">{!words && <span className="ps" aria-hidden="true">$ </span>}{text}</span>
      <Btn size="small" onClick={copy} label={copied ? 'Copied' : `Copy ${words ? 'the words' : 'the command'}`}>{copied ? 'Copied' : 'Copy'}</Btn>
    </div>
  )
}

/** A line at the foot of the page, read aloud as it comes, with one thing to do at most. */
export function Toast({ children, action }: { children: ReactNode; action?: { label: string; run: () => void } }) {
  return (
    <div className="toast" role="status">
      <span>{children}</span>
      {action && <button type="button" onClick={action.run}>{action.label}</button>}
    </div>
  )
}

/** A toast that goes by itself: `say` shows a line for a few seconds. */
export function useToast(ms = 2600): [ReactNode, (text: string) => void] {
  const [text, setText] = useState('')
  useEffect(() => {
    if (!text) return
    const t = window.setTimeout(() => setText(''), ms)
    return () => window.clearTimeout(t)
  }, [text, ms])
  const say = useCallback((t: string) => setText(t), [])
  return [text ? <Toast>{text}</Toast> : null, say]
}

/** A kind of event, in its colour: a debrief, a check, a skill, a score, a new part, or done. */
export type Tone = 'debrief' | 'check' | 'skill' | 'score' | 'part' | 'done'
