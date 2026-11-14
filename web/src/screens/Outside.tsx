// Outside: the way out, beside its room. There's nothing out there yet,
// and one quiet line says so, as the log says it has no sessions.

import '../styles/rooms.css'

export function Outside() {
  return (
    <section className="room-page" aria-label="Outside">
      <h1 className="room-h">Outside</h1>
      <p className="sub yet">Nothing out here yet.</p>
    </section>
  )
}
