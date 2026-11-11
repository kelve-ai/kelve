// kelve's controls (board C-1): raised, never black. The one main action on a
// page is a raised white button; everything else beside it is a plain link. A
// choice of a few is a grey track with the chosen one raised. Something to copy
// sits in a light well with a Copy button. A hint is shown once, with an arrow,
// beside what it explains.

import type { ReactNode } from 'react'

/** A plain grey link beside the main action: "Not now", "Cancel". */
export function Quiet({ children, onClick }: { children: ReactNode; onClick?: () => void }) {
  return (
    <button type="button" className="quiet-link" onClick={onClick}>
      {children}
    </button>
  )
}

/** A choice of a few, on a grey track: the chosen one raised. */
export function Choice<T extends string>({ options, value, onChange, label, small }: {
  /** `dot`, when there is one: what the green dot by an option means, as its title. */
  options: Array<{ value: T; label: ReactNode; dot?: string }>
  value: T
  onChange: (value: T) => void
  label: string
  small?: boolean
}) {
  return (
    <span className={`track${small ? ' small' : ''}`} role="radiogroup" aria-label={label}>
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={o.value === value}
          className={o.value === value ? 'on' : undefined}
          title={o.dot}
          onClick={() => onChange(o.value)}
        >
          {o.dot && <i className="found" aria-hidden="true" />}
          {o.label}
        </button>
      ))}
    </span>
  )
}

/** An on or off switch, with its label read aloud. */
export function Switch({ on, onChange, label }: { on: boolean; onChange: (on: boolean) => void; label: string }) {
  // On or off, as any other choice: plain words, the chosen one softly filled.
  return (
    <Choice small label={label} value={on ? 'on' : 'off'} onChange={(v) => onChange(v === 'on')} options={[{ value: 'on', label: 'On' }, { value: 'off', label: 'Off' }]} />
  )
}

/** Where something stands, as kelve's square: waiting (hollow), being done (red), done (filled); a dash for what's no one's work. */
/**
 * A mark on a row (boards Marks-1 to Marks-3): a square for something to
 * read, filled while it waits for you (`ready`) and hollow once read (`read`); a dial for your agent's work,
 * waiting (`queued`), at work (`now`) or done (`done`).
 */
export function State({ state, label }: { state: 'ready' | 'read' | 'now' | 'dash' | 'queued' | 'done'; label?: string }) {
  return <span className={`lsq ${state === 'read' ? '' : state}`} role={label ? 'img' : undefined} aria-label={label} aria-hidden={label ? undefined : true} />
}
