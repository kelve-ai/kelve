// A verified run (boards RunProgress and GrowShareInPlace): while it goes, a
// square for each task as it comes out, the robot working, and a way to
// cancel; once it's done, the result in one sentence, the gain and how sure it
// is, and sharing it, written in the page: "Share it at kelve.ai/@sams-agent",
// the address filled in from the agent's name and changed in place the first
// time. Shared puts it on the agent's page, opens its own link, and offers a
// line to post. Then one way back into teaching.

import { useEffect, useState } from 'react'
import { del } from '../../api/client'
import type { HandleView, HostedView, RunView, ScoreView, YourAgentView } from '../../api/types'
import { EXAMPLE_AGENT } from '../../example/agent'
import { hrefOf } from '../../routes'
import { Character } from '../../ui/Character'
import { Btn, useToast } from '../../ui/kit'
import { useLoad } from '../../useLoad'
import { useAgentLoad } from '../agent/looks'
import { Squares, count, saidOf, send, shortLink, tally, timesIn, useHosted } from './common'

export { timesIn }

/** How often a run's page asks how it stands. */
const EVERY = 2_000

export function Run({ id, example }: { id: string; example?: boolean }) {
  const run = useLoad<RunView>(`/api/hosted/runs/${encodeURIComponent(id)}`, ['settings'])
  const r = run.data
  const going = r?.state === 'queued' || r?.state === 'running'
  const { reload } = run
  useEffect(() => {
    if (!going || example) return
    const t = window.setInterval(reload, EVERY)
    return () => window.clearInterval(t)
  }, [going, example, reload])
  if (!r) {
    return run.error ? (
      <div className="hs-screen mid">
        <p className="hs-alert" role="alert">{run.error}</p>
        <div className="hs-acts"><Btn href={hrefOf('agent', example)}>Back to your agent</Btn></div>
      </div>
    ) : null
  }
  if (r.state === 'finished' && r.score) return <Result score={r.score} example={example} />
  return <Progress run={r} example={example} onCancelled={reload} />
}

function Progress({ run: r, example, onCancelled }: { run: RunView; example?: boolean; onCancelled: () => void }) {
  const [said, setSaid] = useState<string>()
  const t = tally(r.squares)
  const done = t.better + t.same + t.worse
  const stopped = r.state === 'cancelled' || r.state === 'failed' || r.state === 'estimated'
  const cancel = () => void del<RunView>(`/api/hosted/runs/${encodeURIComponent(r.run)}`).then(onCancelled, (e: Error) => setSaid(e.message))
  const paused = r.pausedUntil ? new Date(r.pausedUntil) : null
  return (
    <div className="hs-center">
      <div className="hs-title">
        <h1>{stopped ? (r.state === 'failed' ? 'The run stopped' : r.state === 'estimated' ? 'This run didn’t start' : 'The run is cancelled') : `Your agent is doing ${r.kindName} tasks`}</h1>
        <p className="sub">
          {r.state === 'cancelled' ? 'kelve.ai deleted your skills.' : r.state === 'failed' ? (r.why ?? 'kelve.ai couldn’t finish it. Your skills are deleted.') : r.state === 'estimated' ? 'Nothing ran. Start another from Your agent.' : `Against a standard agent, on ${r.modelName}.`}
        </p>
      </div>
      <section aria-label="Tasks">
        <Squares squares={r.squares} />
        <p className="hs-tally">
          {done} of {r.squares.length} done:
          <span className="hs-dot better" aria-hidden="true" />{t.better} better,
          <span className="hs-dot same" aria-hidden="true" />{t.same} the same,
          <span className="hs-dot worse" aria-hidden="true" />{t.worse} worse.
        </p>
      </section>
      {said && <p className="hs-alert" role="alert">{said}</p>}
      <div className="hs-foot">
        {stopped ? (
          <>
            <p />
            <Btn href={hrefOf('agent', example)}>Back to your agent</Btn>
          </>
        ) : (
          <>
            <p>
              {paused
                ? `Paused: your Claude plan reached its limit. It goes on by itself at ${at(paused)}.`
                : r.state === 'queued'
                  ? 'Waiting for room to start. You can leave this page.'
                  : `About ${count(r.minutesLeft ?? 1, 'minute')} left. You can leave this page.`}
            </p>
            <Btn onClick={cancel}>Cancel the run</Btn>
          </>
        )}
      </div>
    </div>
  )
}

/** When a paused run goes on, in the person's time: "4:00 pm", or "1:30 am tomorrow". */
function at(when: Date) {
  const time = when.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })
  const tomorrow = new Date()
  tomorrow.setDate(tomorrow.getDate() + 1)
  return when.toDateString() === tomorrow.toDateString() ? `${time} tomorrow` : time
}


/** What the person's runs cost against the standard agent's, in words. */
function costOf(ratio: number | null): string {
  if (ratio == null) return ''
  if (ratio < 0.95) return ' Fewer tokens.'
  if (ratio < 1.05) return ' About the same tokens.'
  if (ratio < 1.15) return ' About a tenth more tokens.'
  if (ratio < 1.3) return ' About a fifth more tokens.'
  if (ratio < 1.6) return ' About half as many tokens again.'
  return ' About twice the tokens.'
}

/** "Better on 5 tasks, the same on 6, worse on 1." */
function countsOf(s: ScoreView): string {
  const same = s.of - s.better - s.worse
  const tasks = (k: number) => `${k} ${k === 1 ? 'task' : 'tasks'}`
  return `Better on ${tasks(s.better)}, the same on ${same}, worse on ${s.worse}.`
}

/** "November 2026". */
const monthOf = (at: string) => new Date(at).toLocaleDateString('en-GB', { month: 'long', year: 'numeric' })

/**
 * What the score says under its headline, short: what it ran on and when,
 * the gain and how sure it is, and what a placebo skill would have gained.
 * With no clear difference, why that isn't the verdict on the person's way of
 * working, with their own picks when there are any.
 */
function gainOf(s: ScoreView, fits: YourAgentView['fits']) {
  const n = (x: number) => Math.round(x)
  const when = `${s.modelName}, ${monthOf(s.at)}.`
  if (s.verified) {
    const gain = <>It passed {n(s.gain)} more of every 100 expert points, between {n(s.gainLow)} and {n(s.gainHigh)}.</>
    if (s.clearsPlacebo === false && s.placeboGain != null) {
      const most = s.placeboGain * 2 >= s.gain
      return <><b>Verified on {when}</b> {gain} A placebo skill gains {n(s.placeboGain)} here, so {most ? 'most' : 'some'} of that may come from having any skill at all.</>
    }
    return <><b>Verified on {when}</b> {gain}</>
  }
  if (!s.judgeCounted) {
    return <><b>Not verified.</b> The judge that scores what tests can’t got too many known answers wrong in this run. That isn’t about your skills. Try another run.</>
  }
  const yours = fits && fits.of > 0 ? <> And your way is working: you picked your agent in {fits.picked} of {fits.of} blind tests.</> : null
  return <><b>Run on {when}</b> These tasks test what any expert agrees on, not your way of working.{yours} Teach it more, and try again on the next model.</>
}

/** An address as kelve.ai would take it, from the agent's name: "Sam’s agent" is `sams-agent`. */
export function addressOf(name: string) {
  return name
    .toLowerCase()
    .replace(/[’']/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 24)
    .replace(/-+$/g, '') || 'my-agent'
}

/** How long typing pauses before kelve.ai is asked about an address. */
const PAUSE = 250

/**
 * The address, written in the sentence and changed in place: no box. It's
 * checked as it's typed, and what kelve.ai says follows it.
 */
export function AddressInPlace({ value, onChange, onDone, check }: { value: string; onChange: (v: string) => void; onDone: () => void; check: HandleView | null }) {
  const fresh = check && check.handle === value.trim().replace(/^@/, '').toLowerCase()
  const tone = !value.trim() || !fresh ? 'none' : check.available ? 'ok' : 'no'
  return (
    <>
      <span className={`hs-inplace ${tone}`}>
        <span className="pre" aria-hidden="true">kelve.ai/@</span>
        <input
          value={value}
          size={Math.max(value.length, 4)}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && tone === 'ok') onDone()
          }}
          maxLength={30}
          autoComplete="off"
          spellCheck={false}
          aria-label="Your agent’s page’s address"
          aria-describedby="hs-inplace-status"
        />
      </span>{' '}
      <span id="hs-inplace-status" className={`hs-inplace-said ${tone}`} role="status" aria-live="polite">
        {tone === 'ok' && (check?.why ?? 'You can have that one.')}
        {tone === 'no' && (
          <>
            {check?.why ?? 'Someone has that one.'}
            {check && check.instead.length > 0 && (
              <>
                {' Try '}
                {check.instead.map((x, i) => (
                  <span key={x}>
                    {i > 0 && (i === check.instead.length - 1 ? ' or ' : ', ')}
                    <button type="button" className="hs-sug-in" onClick={() => onChange(x)}>{x}</button>
                  </span>
                ))}
                .
              </>
            )}
          </>
        )}
      </span>
    </>
  )
}

/** What a shared verified score offers to post: the person changes it and posts it, never kelve. */
function readyLine(s: ScoreView, page: string) {
  return `I taught my agent how I work. Now it’s better at ${s.kindName} than a standard agent, ${timesIn(s.superiority)}, on tasks it had never seen. ${shortLink(page)}`
}

function Result({ score: start, example }: { score: ScoreView; example?: boolean }) {
  const hosted = useHosted()
  const agent = useAgentLoad<YourAgentView>('/api/your-agent', example ? EXAMPLE_AGENT : undefined, ['settings'])
  const [score, setScore] = useState(start)
  // The run as it was kept shows first, then as kelve.ai has it now: whether
  // it's shared follows.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => setScore(start), [start.id, start.shown])
  const [kept, setKept] = useState(false)
  const [down, setDown] = useState(false)
  // No clear difference: sharing is asked for before the address shows.
  const [anyway, setAnyway] = useState(false)
  const [said, setSaid] = useState<string>()
  const [busy, setBusy] = useState(false)
  const [toast, say] = useToast()
  const h = hosted.data
  const name = agent.data?.character.name ?? 'Sam’s agent'
  const [typed, setTyped] = useState<string | null>(null)
  const address = typed ?? addressOf(name)
  const [check, setCheck] = useState<HandleView | null>(null)
  const needsAddress = !!h && !h.handle
  useEffect(() => {
    const v = address.trim()
    if (!needsAddress || !v) return
    let gone = false
    const t = window.setTimeout(() => {
      send<HandleView>('/api/hosted/handle/check', { handle: v }).then(
        (c) => !gone && setCheck(c),
        (e: Error) => !gone && setSaid(e.message),
      )
    }, PAUSE)
    return () => {
      gone = true
      window.clearTimeout(t)
    }
  }, [address, needsAddress])
  const fresh = check && check.handle === address.trim().replace(/^@/, '').toLowerCase()
  const free = !needsAddress || (fresh && check.available)
  const [post, setPost] = useState<string | null>(null)

  // Sharing is one step: the address if it's new, the page if it's down, the score.
  const share = async () => {
    if (!h || busy) return
    setBusy(true)
    try {
      if (!h.handle) await send<HostedView>('/api/hosted/handle', { handle: address })
      if (!h.public) await send<HostedView>('/api/hosted/page', { public: true })
      const s = await send<ScoreView>(`/api/hosted/scores/${encodeURIComponent(score.id)}`, { shown: true })
      setScore(s)
      setKept(false)
      setDown(false)
      setSaid(undefined)
      hosted.reload()
    } catch (e) {
      setSaid((e as Error).message)
    } finally {
      setBusy(false)
    }
  }
  const takeDown = () =>
    send<ScoreView>(`/api/hosted/scores/${encodeURIComponent(score.id)}`, { shown: false }).then(
      (s) => {
        setScore(s)
        setDown(true)
        say('Taken down. Its link and badge go within a few minutes.')
        hosted.reload()
      },
      (e: Error) => setSaid(e.message),
    )
  const page = h?.page ?? (h?.handle ? `https://kelve.ai/@${h.handle}` : `https://kelve.ai/@${address}`)
  const copy = () => void navigator.clipboard?.writeText(score.link).then(() => say('Link copied'), () => {})
  const line = post ?? readyLine(score, page)
  const onX = `https://x.com/intent/post?text=${encodeURIComponent(line)}`
  const onLinkedIn = `https://www.linkedin.com/sharing/share-offsite/?url=${encodeURIComponent(page)}`
  const decided = score.shown || kept || down
  const where = (
    <>
      Share it at{' '}
      {needsAddress ? (
        <AddressInPlace value={address} onChange={setTyped} onDone={() => void share()} check={check} />
      ) : (
        <span className="hs-inplace fixed"><span className="pre">kelve.ai/@</span>{h?.handle}</span>
      )}
    </>
  )
  return (
    <div className="hs-screen wide">
      <section className="hs-score" aria-label="Your score">
        <Character size={200} move={score.verified ? 'happy' : 'idle'} />
        <div>
          {score.verified ? (
            <h1 className="hs-result">
              <span className="hs-headline">Better at {score.kindName} than a standard agent</span>
              <span className="hs-big hs-times">
                <b>{timesIn(score.superiority)}</b>
                <span>on tasks neither had seen</span>
              </span>
            </h1>
          ) : (
            <h1 className="hs-result">
              <span className="hs-headline">{score.kindName}, against a standard agent</span>
              <span className="hs-big hs-times">
                <b>{score.judgeCounted ? 'No clear difference' : 'Not verified'}</b>
                <span>on these tasks, this time</span>
              </span>
            </h1>
          )}
          <p className="hs-gain">{gainOf(score, agent.data?.fits ?? null)}</p>
        </div>
      </section>
      <div className="hs-sqs-at">
        <Squares squares={score.squares} result label={saidOf(score.squares)} />
        <p className="hs-quiet">{countsOf(score)}{costOf(score.costRatio)}</p>
      </div>
      <section className="hs-share" aria-label="Sharing this score">
        {said && <p className="hs-alert" role="alert">{said}</p>}
        {score.shown ? (
          <>
            <p className="hs-share-s" role="status">Shared at {shortLink(page)}.</p>
            <div className="hs-acts">
              <Btn onClick={copy}>Copy link</Btn>
              <a className="btn btn-s" href={page} target="_blank" rel="noreferrer">Open your page</a>
              <span className="hs-grow" />
              <Btn kind="quiet" onClick={() => void takeDown()}>Take it down</Btn>
            </div>
            {score.verified && (
              <div className="hs-post">
                <textarea className="hs-post-t" value={line} onChange={(e) => setPost(e.target.value)} rows={2} aria-label="A line to post" spellCheck />
                <div className="hs-acts">
                  <a className="btn btn-g btn-sm" href={onX} target="_blank" rel="noreferrer">Post on X</a>
                  <a className="btn btn-g btn-sm" href={onLinkedIn} target="_blank" rel="noreferrer">Share on LinkedIn</a>
                </div>
                <p className="hs-quiet">Change it as you like. You post it, never kelve.</p>
              </div>
            )}
          </>
        ) : kept ? (
          <>
            <p className="hs-share-s" role="status">Kept private.</p>
            <div className="hs-acts"><Btn kind="quiet" onClick={() => setKept(false)}>Share it after all</Btn></div>
          </>
        ) : down ? (
          <>
            <p className="hs-share-s" role="status">Taken down.</p>
            <div className="hs-acts"><Btn kind="quiet" onClick={() => setDown(false)}>Share it again</Btn></div>
          </>
        ) : score.verified || anyway ? (
          <>
            <p className="hs-share-s">{where}</p>
            <p className="hs-quiet">{score.verified ? 'Only your agent and this score show there. Never your work or your skills.' : 'Its page will say there was no clear difference. Never your work or your skills.'}</p>
            <div className="hs-acts">
              <Btn kind="primary" size="large" disabled={!free || busy} onClick={() => void share()}>Share</Btn>
              <Btn kind="quiet" size="large" onClick={() => setKept(true)}>Keep it private</Btn>
            </div>
          </>
        ) : (
          <>
            <p className="hs-share-s">Keep it private, or share it as it is.</p>
            <p className="hs-quiet">Its page would say there was no clear difference.</p>
            <div className="hs-acts">
              <Btn kind="primary" size="large" onClick={() => setKept(true)}>Keep it private</Btn>
              <Btn kind="quiet" size="large" onClick={() => (needsAddress ? setAnyway(true) : void share())}>Share it anyway</Btn>
            </div>
          </>
        )}
      </section>
      {decided && (
        <nav className="hs-next" aria-label="Next">
          <a className="go" href={hrefOf('skills', example)}>{score.verified ? 'Teach it what it still gets wrong' : 'Teach it more'} →</a>
          <a className="hs-back" href={hrefOf('agent', example)}>Back to your agent</a>
        </nav>
      )}
      {toast}
    </div>
  )
}
