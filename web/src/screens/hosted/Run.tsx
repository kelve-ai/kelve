// A verified run (boards RunProgress and RunResult): while it goes, a square
// for each task as it comes out, the robot working, and a way to cancel; once
// it's done, how many tasks came out better, the gain and how sure it is, and
// whether it's shared at its own link or kept private, and whether a shared
// score shows on your page.

import { useEffect, useState } from 'react'
import { del } from '../../api/client'
import type { RunView, ScoreView } from '../../api/types'
import { hrefOf } from '../../routes'
import { Character } from '../../ui/Character'
import { Btn, useToast } from '../../ui/kit'
import { useLoad } from '../../useLoad'
import { Squares, count, saidOf, send, shortLink, tally, useHosted } from './common'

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

/**
 * How often one run of the person's agent beat one run of the standard
 * agent, as people say it: "about 3 times in 4". Half is no difference.
 */
export function timesIn(superiority: number): string {
  if (superiority >= 0.9) return 'about 9 times in 10'
  if (superiority >= 0.8) return 'about 4 times in 5'
  if (superiority >= 0.7) return 'about 3 times in 4'
  if (superiority >= 0.6) return 'about 2 times in 3'
  if (superiority >= 0.55) return 'a little more often than not'
  return 'about as often as not'
}

/** What the person's runs cost against the standard agent's, in words. */
function costOf(ratio: number | null): string {
  if (ratio == null) return ''
  if (ratio < 0.95) return ' It used fewer tokens.'
  if (ratio < 1.05) return ' It used about the same tokens.'
  if (ratio < 1.15) return ' It used about a tenth more tokens.'
  if (ratio < 1.3) return ' It used about a fifth more tokens.'
  if (ratio < 1.6) return ' It used about half as many tokens again.'
  return ' It used about twice the tokens.'
}

/** "Better on 5 tasks, the same on 6, worse on 1." */
function countsOf(s: ScoreView): string {
  const same = s.of - s.better - s.worse
  const tasks = (k: number) => `${k} ${k === 1 ? 'task' : 'tasks'}`
  return `Better on ${tasks(s.better)}, the same on ${same}, worse on ${s.worse}.`
}

/**
 * What the score says under its headline: the gain and how sure it is,
 * then the tasks it was better and worse on, and what it cost. Four
 * results: verified; verified, but no further than a placebo skill would
 * have gone; no clear difference; the judge didn't count.
 */
function gainOf(s: ScoreView) {
  const n = (x: number) => Math.round(x)
  const counts = `${countsOf(s)}${costOf(s.costRatio)}`
  if (s.verified) {
    const gain = <>It passed about {n(s.gain)} more of every 100 expert points, between {n(s.gainLow)} and {n(s.gainHigh)}.</>
    if (s.clearsPlacebo === false && s.placeboGain != null) {
      return <><b>Verified.</b> {gain} Most of that comes from having a skill at all: on these tasks a plain placebo skill gains about {n(s.placeboGain)} points, and yours gained {n(s.gain)}. Teach it the things it still gets wrong, and the gap grows. {counts}</>
    }
    return <><b>Verified.</b> {gain} {counts}</>
  }
  if (!s.judgeCounted) {
    return <><b>Not verified.</b> The judge that scores what tests can’t got too many known answers wrong in this run, so it can’t be verified. That isn’t about your skills. Try another run, or share this one, and its page says so.</>
  }
  // Better on more tasks than worse, but too few, or by too little, to be sure.
  if (s.better > s.worse) {
    return <><b>No clear difference</b> from a standard agent: it did better, but not by enough to be sure, so it isn’t verified. {counts} You can still share it, and its page says so.</>
  }
  return <><b>No clear difference</b> from a standard agent, on these tasks. They test what any expert would agree on, not your own way of working, so your skills can fit you and still not show here. Keep teaching, and try again when a new model comes out or you’ve taught more. {counts} You can still share it, and its page says so.</>
}

function Result({ score: start, example }: { score: ScoreView; example?: boolean }) {
  const hosted = useHosted()
  const [score, setScore] = useState(start)
  // The run as it was kept shows first, then as kelve.ai has it now: whether
  // it's shared follows.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => setScore(start), [start.id, start.shown])
  const [kept, setKept] = useState(false)
  const [down, setDown] = useState(false)
  const [said, setSaid] = useState<string>()
  const [toast, say] = useToast()
  const share = (shown: boolean) =>
    send<ScoreView>(`/api/hosted/scores/${encodeURIComponent(score.id)}`, { shown }).then(
      (s) => {
        setScore(s)
        setKept(false)
        setDown(!s.shown)
        setSaid(undefined)
        hosted.reload()
      },
      (e: Error) => setSaid(e.message),
    )
  const copy = () => void navigator.clipboard?.writeText(score.link).then(() => say('Link copied'), () => {})
  // A shared score shows on your page too, while it's published.
  const h = hosted.data
  const page = h?.public ? h.page : null
  return (
    <div className="hs-screen wide">
      <section className="hs-score" aria-label="Your score">
        <Character size={200} move="happy" />
        <div>
          {score.verified ? (
            <h1 className="hs-result">
              <span className="hs-headline">Better than a standard agent on {score.kindName}</span>
              <span className="hs-big hs-times">
                <b>{timesIn(score.superiority)}</b>
                <span>on any of these tasks, yours does better</span>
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
          <p className="hs-gain">{gainOf(score)}</p>
        </div>
      </section>
      <Squares squares={score.squares} result label={saidOf(score.squares)} />
      <section className="hs-sec" aria-label="Sharing this score">
        {said && <p className="hs-alert" role="alert">{said}</p>}
        {score.shown ? (
          <div className="hs-done" role="status">
            {page ? (
              <span>It’s shared, at its own link and on <a className="go" href={page} target="_blank" rel="noreferrer">your page</a>.</span>
            ) : (
              <span>It’s shared. Anyone with its link can see the score.{h?.handle ? ' Your page isn’t published, so it doesn’t show there.' : ''}</span>
            )}
            <Btn onClick={copy}>Copy link</Btn>
            <a className="btn btn-s" href={score.link} target="_blank" rel="noreferrer">Open {shortLink(score.link)}</a>
            <Btn kind="quiet" onClick={() => void share(false)}>Take it down</Btn>
          </div>
        ) : kept ? (
          <div className="hs-done" role="status">
            <span>Kept private. Only you can see it.</span>
            <Btn href={hrefOf('agent', example)}>Back to your agent</Btn>
            <Btn kind="quiet" onClick={() => setKept(false)}>Change your mind</Btn>
          </div>
        ) : (
          <>
            <p className="hs-quiet" role={down ? 'status' : undefined}>
              {down ? 'Taken down. Its link finds nothing now. ' : ''}
              Sharing opens the score at its own link, for anyone who has it.{' '}
              {page ? 'It shows on your page too, with your agent. Never your skills or your work.' : 'Only the score shows, never your skills, your work or your agent.'}
            </p>
            <div className="hs-acts">
              <Btn kind="primary" size="large" onClick={() => void share(true)}>Share this score</Btn>
              <Btn kind="quiet" size="large" onClick={() => setKept(true)}>Keep it private</Btn>
            </div>
          </>
        )}
      </section>
      {toast}
    </div>
  )
}
