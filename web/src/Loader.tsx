// kelve's loader: Dot, wherever a whole screen is on its way. It breathes,
// looks left, blinks and looks right (styles in app.css); under reduced
// motion it stays still. `still` is Dot at rest, for a page that's waiting
// rather than loading.

import { Mark } from './ui/Mark'

export function Loader({ label = 'Loading', still = false }: { label?: string; still?: boolean }) {
  return (
    <span className={`ld-dot${still ? ' still' : ''}`} role={still ? 'img' : 'status'} aria-label={label}>
      <Mark size={48} />
    </span>
  )
}

/** A whole screen loading, or saying why it couldn't. */
export function Loading({ error, label = 'Loading' }: { error?: string; label?: string }) {
  if (error) return <div className="col" style={{ marginTop: 120 }}><p className="p">{error}</p></div>
  return <div className="loading"><Loader label={label} /></div>
}
