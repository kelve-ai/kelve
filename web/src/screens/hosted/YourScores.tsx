// Your agent's verified scores, on Your agent (boards YourAgent and
// YourAgentLive): a way back to a run still going, whichever else it shows;
// without a score, a way to get one, signing in first; with some, every
// score, whether it's shared at its own link, and a way to get another. Each
// is shared or taken down from its own screen (Run.tsx). Your agent's screen
// puts this under what it knows.

import { useCallback, useState } from 'react'
import type { ScoreView } from '../../api/types'
import { hrefOf } from '../../routes'
import { Btn } from '../../ui/kit'
import { useLoad } from '../../useLoad'
import { SignInSheet, Squares, saidOf, START, useHosted } from './common'

export function YourScores({ example }: { example?: boolean }) {
  const hosted = useHosted()
  const h = hosted.data
  const scores = useLoad<ScoreView[]>(h?.signedIn ? '/api/hosted/scores' : null, ['settings'])
  const [signing, setSigning] = useState(() => example && new URLSearchParams(location.hash.split('?')[1] ?? '').get('as') === 'sign-in')
  const onSignedIn = useCallback(() => {
    setSigning(false)
    if (!example) location.hash = hrefOf(START, example)
  }, [example])
  if (!h) return null
  const list = scores.data ?? []
  return (
    <div className="hs-page">
      {h.going && <Going run={h.going} example={example} />}
      {list.length > 0 ? (
        <section className="hs-scores" aria-labelledby="hs-scores-h">
          <header>
            <h2 id="hs-scores-h">Verified scores</h2>
            <Btn kind="primary" href={hrefOf(START, example)}>Get another score</Btn>
          </header>
          {list.map((s) => (
            <div className="hs-srow" key={s.id}>
              <div className="k">
                <a href={hrefOf(`agent/score/${encodeURIComponent(s.run)}`, example)}>{s.kindName}</a>
                <span>{s.modelName}{s.verified ? '' : s.judgeCounted ? ', no clear difference' : ', not verified'}{s.superseded ? ', no meaningful change since the one before' : ''}</span>
              </div>
              <div className="sq-at">
                <Squares squares={s.squares} small dim={!s.shown} label={saidOf(s.squares)} />
              </div>
              <div className="won"><b>{s.better}</b><span>of {s.of}</span></div>
              <div className="sh">{s.shown ? 'Shared' : 'Private'}</div>
            </div>
          ))}
        </section>
      ) : (
        !h.going && h.available && (
          <section className="hs-cta" aria-label="Verified scores">
            <p>A verified score shows how your agent does against a standard one, on tasks nobody sees.</p>
            {h.signedIn ? (
              <Btn kind="primary" size="large" href={hrefOf(START, example)}>Get a verified score</Btn>
            ) : (
              <Btn kind="primary" size="large" onClick={() => setSigning(true)}>Get a verified score</Btn>
            )}
          </section>
        )
      )}
      {signing && <SignInSheet onClose={() => setSigning(false)} onDone={onSignedIn} />}
    </div>
  )
}

/** A run still going, with a way back to it. */
function Going({ run, example }: { run: string; example?: boolean }) {
  return (
    <section className="hs-cta" aria-label="Your run">
      <p>Your agent is doing a verified run.</p>
      <Btn href={hrefOf(`agent/score/${encodeURIComponent(run)}`, example)}>See how it’s going</Btn>
    </section>
  )
}
