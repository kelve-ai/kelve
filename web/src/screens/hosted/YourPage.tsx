// Every score, on Your agent (board GrowTakeDown): a way back to a run still
// going, whichever else it shows; without a score, a way to get one, signing
// in first; with some, each score in a line with one switch: shared puts it
// on the agent's page and opens its own link, and private takes both down.
// Then a way to take everything down, page and all. The page's address sits
// under the agent's name (YourAgent.tsx).

import { useCallback, useState } from 'react'
import type { HostedView, ScoreView } from '../../api/types'
import { hrefOf } from '../../routes'
import { Btn, useToast } from '../../ui/kit'
import { useLoad } from '../../useLoad'
import { SignInSheet, monthOf, scoreLine, send, START, useHosted } from './common'

/** `onChange` says what's shared changed, for the address under the agent's name. */
export function YourPage({ example, onChange }: { example?: boolean; onChange?: () => void }) {
  const hosted = useHosted()
  const h = hosted.data
  const scores = useLoad<ScoreView[]>(h?.signedIn ? '/api/hosted/scores' : null, ['settings'])
  const [signing, setSigning] = useState(() => example && new URLSearchParams(location.hash.split('?')[1] ?? '').get('as') === 'sign-in')
  const [toast, say] = useToast()
  const onSignedIn = useCallback(() => {
    setSigning(false)
    if (!example) location.hash = hrefOf(START, example)
  }, [example])
  if (!h) return null
  const list = scores.data ?? []
  if (!h.signedIn || list.length === 0) {
    return (
      <div className="hs-page">
        {h.going && <Going run={h.going} example={example} />}
        {!h.going && h.available && (
          <section className="hs-cta" aria-label="Your page">
            <p>Test your agent against a standard one, on tasks nobody has seen.</p>
            {h.signedIn ? (
              <Btn kind="primary" size="large" href={hrefOf(START, example)}>Get a verified score</Btn>
            ) : (
              <Btn kind="primary" size="large" onClick={() => setSigning(true)}>Get a verified score</Btn>
            )}
          </section>
        )}
        {signing && <SignInSheet onClose={() => setSigning(false)} onDone={onSignedIn} />}
      </div>
    )
  }
  return (
    <div className="hs-page">
      {h.going && <Going run={h.going} example={example} />}
      <Live h={h} scores={list} example={example} reload={() => { hosted.reload(); scores.reload(); onChange?.() }} say={say} />
      {toast}
    </div>
  )
}

/** A run still going, with a way back to it, however the page stands. */
function Going({ run, example }: { run: string; example?: boolean }) {
  return (
    <section className="hs-cta" aria-label="Your run">
      <p>Your agent is doing a verified run.</p>
      <Btn href={hrefOf(`agent/score/${encodeURIComponent(run)}`, example)}>See how it’s going</Btn>
    </section>
  )
}

function Live({ h, scores, example, reload, say }: { h: HostedView; scores: ScoreView[]; example?: boolean; reload: () => void; say: (t: string) => void }) {
  const [ask, setAsk] = useState(false)
  const [said, setSaid] = useState<string>()
  const list = [...scores].sort((a, b) => b.at.localeCompare(a.at))
  const shared = list.filter((s) => s.shown)
  const toggle = async (s: ScoreView) => {
    try {
      // Sharing a score shares the page too, when it has an address.
      if (!s.shown && h.handle && !h.public) await send<HostedView>('/api/hosted/page', { public: true })
      await send<ScoreView>(`/api/hosted/scores/${encodeURIComponent(s.id)}`, { shown: !s.shown })
      setSaid(undefined)
      reload()
      say(s.shown ? 'Taken down. Its link and badge go within a few minutes.' : h.page ? 'Shared at ' + h.page.replace(/^https?:\/\//, '') + '.' : 'Shared at its own link.')
    } catch (e) {
      setSaid((e as Error).message)
    }
  }
  const everything = async () => {
    try {
      for (const s of shared) await send<ScoreView>(`/api/hosted/scores/${encodeURIComponent(s.id)}`, { shown: false })
      if (h.public) await send<HostedView>('/api/hosted/page', { public: false })
      setAsk(false)
      setSaid(undefined)
      reload()
      say('Everything’s down. You keep the scores.')
    } catch (e) {
      setSaid((e as Error).message)
    }
  }
  return (
    <>
      {said && <p className="hs-alert" role="alert">{said}</p>}
      <section className="hs-scores" aria-labelledby="hs-scores-h">
        <header>
          <h2 id="hs-scores-h">Every score</h2>
          <Btn kind="quiet" size="small" href={hrefOf(START, example)}>Get another score</Btn>
        </header>
        {list.map((s) => (
          <div className="hs-srow" key={s.id}>
            <a className="k" href={hrefOf(`agent/score/${encodeURIComponent(s.run)}`, example)}>{s.kindName}</a>
            <span className="line">{scoreLine(s)}. {s.modelName}, {monthOf(s.at)}.</span>
            <span className="sh">
              {s.shown ? 'Shared' : 'Private'}
              <button type="button" className="sw" role="switch" aria-checked={s.shown} aria-label={`${s.kindName} on ${s.modelName}, shared`} onClick={() => void toggle(s)} />
            </span>
          </div>
        ))}
      </section>
      {(h.public || shared.length > 0) && (
        <section className="hs-down" aria-label="Take everything down">
          {ask ? (
            <>
              <span>Your page, every score’s link and every badge go within a few minutes. You keep the scores, and can share them again.</span>
              <Btn size="small" kind="quiet" onClick={() => setAsk(false)}>Keep them up</Btn>
              <Btn size="small" onClick={() => void everything()}><span className="hs-danger">Take everything down</span></Btn>
            </>
          ) : (
            <Btn size="small" kind="quiet" onClick={() => setAsk(true)}>Take everything down</Btn>
          )}
        </section>
      )}
    </>
  )
}
