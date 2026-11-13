// Outside: the episodes, by name, beside the way out. One that's coming is
// there, faint. With no character yet, one line says it's flat out here,
// and the way to give it one.

import type { EpisodesView } from '../api/types'
import { hrefOf, type PageProps } from '../routes'
import { useLoad } from '../useLoad'
import '../styles/rooms.css'

export function Outside({ example }: PageProps) {
  const v = useLoad<EpisodesView>('/api/episodes', ['persona']).data
  return (
    <section className="room-page" aria-label="Outside">
      <h1 className="room-h">Outside</h1>
      {v && (
        <>
          <div className="list">
            {v.episodes.map((e) =>
              e.coming ? (
                <div key={e.id} className="line off">
                  <span className="t">{e.title}</span>
                </div>
              ) : (
                <a key={e.id} className="line" href={hrefOf(`port/${e.id}`, example)}>
                  <span className="t">{e.title}</span>
                </a>
              ),
            )}
          </div>
          {!v.character && (
            <p className="sub yet">
              No character yet, so it’s flat out here.{' '}
              <a className="go" href={hrefOf('quarters?who', example)}>
                Who is {v.name}?
              </a>
            </p>
          )}
        </>
      )}
    </section>
  )
}
