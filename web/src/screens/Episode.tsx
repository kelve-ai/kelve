// An episode, watched: the street, large, with the window to itself, and
// the telling along its foot a line at a time, each moving on by itself
// after as long as it takes to read, or on return. Where a line came from
// the person (one of their lines, or "Who is Dot?") it says so, quietly,
// under it. With a character it's in Dot's own voice, which needs the key
// the first time (asked for here, before kelve is); with none, it's flat,
// and the last line says so, with the way to give it one. Watched only:
// nothing to choose.

import { useEffect, useRef, useState } from 'react'
import { ApiError, get } from '../api/client'
import type { EpisodesView, EpisodeView, FilmLineView, PersonaView } from '../api/types'
import { cardState, castOf, Clock, Film, FLOOR, Stage, type CastMember, type Person, type SetId } from '../art'
import { hrefOf, type PageProps } from '../routes'
import { Key } from '../ui/Key'
import { useScreenKeys } from '../ui/keys'
import { NeedsKey, useHasKey } from '../ui/NeedsKey'
import { dotLook } from '../ui/Sprite'
import { useLoad } from '../useLoad'
import '../styles/rooms.css'

/** The street, in pixels of art: wide, and a little taller than a room. */
const VW = 174
const VH = 96

/** An episode's cast, as the art draws it. */
function castFor(cast: EpisodeView['cast']): Record<string, CastMember> {
  const out: Record<string, CastMember> = {}
  for (const [id, c] of Object.entries(cast)) {
    out[id] = { x: c.x, clone: !!c.standard, hidden: !!c.hidden, ...(c.human ? { human: c.human as unknown as Person } : {}) }
  }
  return out
}

export function Episode({ params, example }: PageProps) {
  const id = params.episode
  const persona = useLoad<PersonaView>('/api/persona', ['persona']).data
  const outside = useLoad<EpisodesView>('/api/episodes', ['persona']).data
  const hasKey = useHasKey()
  const [e, setE] = useState<EpisodeView>()
  const [needsKey, setNeedsKey] = useState(false)
  const [said, setSaid] = useState<string>()
  const [tries, setTries] = useState(0)
  // Its own voice, not written yet, with no key to write it: asked for here.
  const known = hasKey !== undefined && !!outside
  const ask = known && !hasKey && outside.character && !outside.episodes.find((x) => x.id === id)?.voiced
  useEffect(() => {
    if (!known || ask) return
    let live = true
    get<EpisodeView>(`/api/episodes/${encodeURIComponent(id)}`).then(
      (v) => live && setE(v),
      (err: ApiError) => {
        if (!live) return
        if (err.status === 428) setNeedsKey(true)
        else setSaid(err.message)
      },
    )
    return () => {
      live = false
    }
  }, [id, tries, known, ask])
  if (needsKey || ask)
    return (
      <section className="room-page ep-ask" aria-label="An episode">
        <NeedsKey
          what={`${persona?.name ?? 'Dot'} in its own voice`}
          kept={() => {
            setNeedsKey(false)
            setTries(tries + 1)
          }}
        />
      </section>
    )
  if (said)
    return (
      <section className="room-page" aria-label="An episode">
        <p className="sub">{said}</p>
      </section>
    )
  if (!e) return <section className="ep-film" aria-label="An episode" aria-busy="true" />
  return <Watch e={e} persona={persona} example={example} />
}

function Watch({ e, persona, example }: { e: EpisodeView; persona?: PersonaView; example?: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const film = useRef<Film | null>(null)
  const [i, setI] = useState(-1)
  const [round, setRound] = useState(0)
  const last = e.lines.length - 1
  const lookKey = JSON.stringify(persona?.look ?? null)
  useEffect(() => {
    const cv = canvas.current
    if (!cv) return
    const clock = new Clock()
    const look = dotLook(persona?.look)
    const st = new Stage(cv, 'set', { clock })
    st.size(VW, VH, Math.round(FLOOR - VH * 0.6))
    st.card = cardState({ look, at: 'port', hour: 19 })
    const f = new Film(st, e.lines.map((l: FilmLineView) => ({ say: l.say, show: l.show })), setI)
    f.open(e.set as SetId, e.props, castOf(castFor(e.cast), look))
    f.next()
    film.current = f
    return () => {
      f.stop()
      st.dispose()
      clock.stop()
      film.current = null
    }
  }, [e, lookKey, round])
  const next = () => {
    if (i >= last) {
      location.hash = hrefOf('port', example)
      return
    }
    film.current?.next(true)
  }
  useScreenKeys((k) => {
    if (k.writing) return false
    if (k.key === '↵' || k.key === '→' || k.event.key === ' ') return next(), true
    return false
  })
  const l = i >= 0 ? e.lines[i] : null
  const echo = l?.echo
  return (
    <section className="ep-film" aria-label={e.title}>
      <div className="film-pic" onClick={next}>
        <canvas ref={canvas} className="art-px" role="img" aria-label={`${e.title}: the street`} />
        <div className="subs" aria-live="polite">
          {l && (
            <p className="sub1" key={i}>
              {l.say}
            </p>
          )}
          {echo?.kind === 'line' && (
            <p className="echo">
              {echo.place}: <q>{echo.said}</q>
            </p>
          )}
          {echo?.kind === 'character' && (
            <p className="echo">
              Who is {e.name}?: <q>{`${echo.prompt}: ${echo.answer}`}</q>
            </p>
          )}
          {echo?.kind === 'flat' && i === last && (
            <p className="echo flat">
              {echo.said}{' '}
              <a href={hrefOf('sim', example)} onClick={(ev) => ev.stopPropagation()}>
                Who is {e.name}?
              </a>
            </p>
          )}
          <p className="acts" onClick={(ev) => ev.stopPropagation()}>
            {i >= last ? (
              <>
                <a className="main" href={hrefOf('port', example)}>
                  Outside
                  <Key k="↵" />
                </a>
                <button type="button" onClick={() => setRound(round + 1)}>
                  Again
                </button>
              </>
            ) : (
              <button type="button" onClick={() => film.current?.end()}>
                Skip
              </button>
            )}
          </p>
        </div>
      </div>
    </section>
  )
}
