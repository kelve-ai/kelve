// The log (#/log): the person's agent's real sessions, the latest first.
// Each is what was asked, then when, for how long, on which agent and how
// many times kelve reminded it, then how many times it did it their way.

import type { SessionRow } from '../api/types'
import { hrefOf, type PageProps } from '../routes'
import { useLoad } from '../useLoad'
import { clock, count, day, duration, yourWay } from './rooms'

export function Log({ example }: PageProps) {
  const sessions = useLoad<SessionRow[]>('/api/sessions', ['persona', 'log']).data
  return (
    <section className="pg" aria-label="Log">
      <header className="pg-rail">
        <h1>Log</h1>
      </header>
      <div className="pg-body">
        {sessions && sessions.length === 0 && <p className="yet">No sessions yet.</p>}
        {sessions && sessions.length > 0 && (
          <ul className="sess">
            {sessions.map((s) => (
              <li key={s.id}>
                <a href={hrefOf(`log/${encodeURIComponent(s.id)}`, example)}>
                  <b>{s.title}</b>
                  <span>
                    {day(s.started)}, {clock(s.started)}, {duration(s.minutes)}, {s.agent}
                    {s.reminders > 0 ? `, ${count(s.reminders, 'reminder')}` : ''}
                  </span>
                  {s.yourWay > 0 && <span className="way">{yourWay(s.yourWay)}</span>}
                </a>
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  )
}
