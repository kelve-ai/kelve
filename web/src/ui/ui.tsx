// A choice of a few, on a grey track, the chosen one raised (board C-1): the
// states gallery's choice of width.

/** A choice of a few, on a grey track: the chosen one raised. */
export function Choice<T extends string>({ options, value, onChange, label }: {
  options: Array<{ value: T; label: string }>
  value: T
  onChange: (value: T) => void
  label: string
}) {
  return (
    <span className="track" role="radiogroup" aria-label={label}>
      {options.map((o) => (
        <button key={o.value} type="button" role="radio" aria-checked={o.value === value} className={o.value === value ? 'on' : undefined} onClick={() => onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </span>
  )
}
