// The log: the person's agent's real sessions, the latest first, beside the
// log's room. Each says what was asked, when, for how long, on which agent,
// and how many times kelve reminded it of their way.

import type { PersonaView, SessionRow } from '../api/types'
import { hrefOf, type PageProps } from '../routes'
import { dotLook, Sprite } from '../ui/Sprite'
import { useLoad } from '../useLoad'
import { called } from '../words'
import { clock, count, day } from './rooms'
import '../styles/rooms.css'

export function Log({ example }: PageProps) {
  const sessions = useLoad<SessionRow[]>('/api/sessions', ['persona', 'log'])
  const persona = useLoad<PersonaView>('/api/persona', ['persona']).data
  const all = sessions.data
  const look = dotLook(persona?.look)
  return (
    <section className="room-page" aria-label="Log">
      <h1 className="room-h">Log</h1>
      {all && (
        <>
          <div className="list">
            {all.map((s) => (
              <a key={s.id} className="line ses" href={hrefOf(`log/${encodeURIComponent(s.id)}`, example)}>
                <span className="t">{s.title}</span>
                <span className="d">
                  {day(s.started)}, {clock(s.started)}, {count(s.minutes, 'minute')}, {s.agent}
                </span>
                {s.reminders > 0 && (
                  <span className="k">
                    <Sprite look={look} size={14} label={called(persona?.name, true)} />
                    {count(s.reminders, 'reminder')}
                  </span>
                )}
              </a>
            ))}
          </div>
          {all.length === 0 ? <p className="sub yet">No sessions yet.</p> : !all.some((s) => s.reminders > 0) && <p className="sub yet">No reminders yet.</p>}
        </>
      )}
    </section>
  )
}
