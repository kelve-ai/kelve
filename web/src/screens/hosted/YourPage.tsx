// Your agent's page and its verified scores, on Your agent (boards YourAgent
// and YourAgentLive): a way back to a run still going, whichever else it
// shows; without a score, a way to get one, signing in first; with some, the
// page, a way to choose its address, or the address to copy, whether it's
// published and a way to publish it or take it down; then every score,
// whether it's shared and whether that puts it on the page, and a way to get
// another. Each score is shared or taken down from its own screen (Run.tsx):
// a shared score shows on the page while the page is published. Your agent's
// screen puts this under its character and what it knows.

import { useCallback, useState } from 'react'
import type { HostedView, ScoreView } from '../../api/types'
import { hrefOf } from '../../routes'
import { Btn, useToast } from '../../ui/kit'
import { useLoad } from '../../useLoad'
import { SignInSheet, Squares, saidOf, send, shortLink, START, useHosted } from './common'

const LINK = (
  <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="M10 13a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7l-1.7 1.7M14 11a5 5 0 0 0-7.5-.5l-3 3a5 5 0 0 0 7 7l1.7-1.7" />
  </svg>
)

export function YourPage({ example }: { example?: boolean }) {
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
            <p>A verified score gives your agent a page to share.</p>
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
      <Live h={h} scores={list} example={example} reload={() => { hosted.reload(); scores.reload() }} say={say} />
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

/** Where a score is: on the page, shared at its own link alone, or kept private. */
function whereOf(s: ScoreView, h: HostedView) {
  if (!s.shown) return 'Private'
  return h.public ? 'Shared, on your page' : 'Shared'
}

function Live({ h, scores, example, reload, say }: { h: HostedView; scores: ScoreView[]; example?: boolean; reload: () => void; say: (t: string) => void }) {
  const [ask, setAsk] = useState(false)
  const [said, setSaid] = useState<string>()
  const page = h.page ?? ''
  const shared = scores.filter((s) => s.shown).length
  const status = !h.public
    ? 'Not published. No one sees it.'
    : shared === 0
      ? 'Published. No scores shared yet: your page has only your agent.'
      : `Published, with ${shared} shared ${shared === 1 ? 'score' : 'scores'}.`
  const publish = (on: boolean) =>
    send<HostedView>('/api/hosted/page', { public: on }).then(
      () => {
        setAsk(false)
        setSaid(undefined)
        reload()
        say(on ? 'Your page is published.' : 'Your page is taken down.')
      },
      (e: Error) => setSaid(e.message),
    )
  const copy = () => void navigator.clipboard?.writeText(page).then(() => say('Link copied'), () => {})
  return (
    <>
      {h.handle && h.page ? (
        <section className="hs-link" aria-label="Your page">
          <div>
            <a className="addr" href={page} target="_blank" rel="noreferrer">{shortLink(page)}</a>
            <Btn size="small" onClick={copy}>{LINK}Copy link</Btn>
          </div>
          <span className={`hs-on${h.public ? ' up' : ''}`} role="status"><i aria-hidden="true" />{status}</span>
        </section>
      ) : (
        <section className="hs-cta" aria-label="Your page">
          <p>Give your agent a page, with its character, its name and the scores you share.</p>
          <Btn href={hrefOf('agent/address', example)}>Choose an address</Btn>
        </section>
      )}
      {said && <p className="hs-alert" role="alert">{said}</p>}
      <section className="hs-scores" aria-labelledby="hs-scores-h">
        <header>
          <h2 id="hs-scores-h">Verified scores</h2>
          <Btn kind="primary" href={hrefOf(START, example)}>Get another score</Btn>
        </header>
        {scores.map((s) => (
          <div className="hs-srow" key={s.id}>
            <div className="k">
              <a href={hrefOf(`agent/score/${encodeURIComponent(s.run)}`, example)}>{s.kindName}</a>
              <span>{s.modelName}{s.verified ? '' : s.judgeCounted ? ', no clear difference' : ', not verified'}{s.superseded ? ', no meaningful change since the one before' : ''}</span>
            </div>
            <div className="sq-at">
              <Squares squares={s.squares} small dim={!s.shown} label={saidOf(s.squares)} />
            </div>
            <div className="won"><b>{s.better}</b><span>of {s.of}</span></div>
            <div className="sh">{whereOf(s, h)}</div>
          </div>
        ))}
        <p className="hs-quiet hs-how">Share a score, or take it down, from its own screen. A shared score shows on your page while it’s published.</p>
      </section>
      {h.handle && (
        <section className="hs-down" aria-label={h.public ? 'Take your page down' : 'Publish your page'}>
          {h.public ? (
            ask ? (
              <>
                <span>Take your page down? Your shared scores stay at their own links.</span>
                <Btn size="small" kind="quiet" onClick={() => setAsk(false)}>Keep it up</Btn>
                <Btn size="small" onClick={() => void publish(false)}><span className="hs-danger">Take it down</span></Btn>
              </>
            ) : (
              <Btn size="small" kind="quiet" onClick={() => setAsk(true)}>Take your page down</Btn>
            )
          ) : (
            <>
              <span>Publishing shows your agent’s character, its name and the scores you share.</span>
              <Btn size="small" kind="primary" onClick={() => void publish(true)}>Publish your page</Btn>
            </>
          )}
        </section>
      )}
    </>
  )
}
