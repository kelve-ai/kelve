// Home (board LoopHome): where you see your progress. Your agent, with the
// jobs session's one line under its name (board JobsSessionLine) and nothing
// else beside it; the skills closest to a verified score as tracks, up to
// three, each opening its skill's questions, by a click or its key, 1, 2 or
// 3, or the skill when nothing waits to be asked in it; the rest on one
// quiet line that opens Your agent; the top line, which only
// tells and opens, ending with what ↵ does; then what happened, a day at a
// time, each line with its pixel icon. Nothing is edited or done here.

import { Fragment, type ReactNode, useEffect, useState } from 'react'
import type { HomeNext, HomeView, ScoreSquare, SkillTrack, TimelineAct, TimelineItem } from '../api/types'
import { post } from '../api/client'
import { exampleHome, exampleJobs } from '../example/home'
import { hrefOf } from '../routes'
import { useLoad } from '../useLoad'
import { Character } from '../ui/Character'
import { JobsLine, useAgentKind, useJobsSession } from '../ui/JobsSession'
import { Key } from '../ui/keys'
import { type Pixel, PixelIcon } from '../ui/PixelIcon'
import { and } from '../words'
import { firstRunLeft } from './FirstRun'
import { useLoopOn } from '../loop'
import { LoopHome } from './loop/LoopHome'

const ACT: Record<TimelineAct, string> = { undo: 'Undo', open: 'Open', tryItOn: 'Try it on', seeIt: 'See it' }

/** Each kind of line's pixel icon: results and scores in the check's purple. */
const ICON: Partial<Record<TimelineItem['kind'], Pixel>> = { score: 'check', held: 'check' }

/** Top lines that are news: opened, they've been seen, and the next shows. */
const NEWS: HomeNext['kind'][] = ['held', 'flat', 'score']

const asOf = () => new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')

const time = (at: string) => new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })

/** Text with `code` in it, as a line shows it. */
function Words({ text }: { text: string }) {
  const bits = text.split('`')
  return <>{bits.map((b, i) => (i % 2 ? <code key={i}>{b}</code> : <Fragment key={i}>{b}</Fragment>))}</>
}

/**
 * Home: while kelve's own model has a key, the loop's (board Ways): the work
 * handed over last and its decision log. Until then, as it was, saying once,
 * quietly, that kelve needs a model of its own.
 */
export function Home({ example }: { example?: boolean }) {
  const loop = useLoopOn(example)
  return loop ? <LoopHome example={example} /> : <SkillsHome example={example} />
}

/** That kelve needs a model of its own: said on home once, the first time it's seen here. */
let modelSaid: boolean | null = null
function useModelSaid(example?: boolean): boolean {
  const [said] = useState(() => {
    if (example) return asOf() === 'needs-model'
    if (modelSaid !== null) return modelSaid
    let before = false
    try {
      before = localStorage.getItem('kelve.model-said') === 'yes'
      localStorage.setItem('kelve.model-said', 'yes')
    } catch {
      // Said each visit instead.
    }
    modelSaid = !before
    return modelSaid
  })
  return said
}

function SkillsHome({ example }: { example?: boolean }) {
  const needsModel = useModelSaid(example)
  const loaded = useLoad<HomeView>(example ? null : '/api/home', ['debriefs', 'asks', 'agent', 'settings', 'skills'])
  const as = example ? asOf() : null
  const home = example ? exampleHome(as) : loaded.data
  const session = useJobsSession(example ? exampleJobs(as) : undefined)
  const agent = useAgentKind(example)

  // Someone new goes to their first question, until they leave it this visit.
  const first = !example && !!home?.firstRun && !firstRunLeft.now
  useEffect(() => {
    if (first) location.replace(hrefOf('first-run'))
  }, [first])

  if (!home || first) {
    if (loaded.error) return <p className="hm-error" role="alert">{loaded.error}</p>
    return <div className="hm" aria-busy="true" />
  }

  /** Opens the top line: news is seen once it's opened. */
  const open = (n: HomeNext) => {
    if (!example && NEWS.includes(n.kind)) void post('/api/home/later', { ask: n.id }).catch(() => {})
    if (n.to) location.hash = hrefOf(n.to, example)
  }

  return (
    <div className="hm">
      <section className="hm-who" aria-label="Your agent">
        <a className="hm-char" href={hrefOf('agent', example)} aria-label={`${home.name}: Your agent`}>
          <Character size={56} lively move={home.moving === 'still' ? 'idle' : home.moving} label={home.name} />
        </a>
        <div className="hm-nmw">
          <h1>{home.name}</h1>
          <JobsLine session={session} agent={agent} />
        </div>
      </section>
      {needsModel && (
        <p className="hm-model">kelve can now show you what your agent decided, with a model of its own. <a href={hrefOf('settings/model', example)}>Give it a key in Settings</a></p>
      )}

      {(home.tracks.length > 0 || home.also.length > 0) && (
        <section className="hm-tracks" aria-label="Your skills">
          {home.tracks.map((t, i) => <Track key={t.skill} t={t} n={i + 1} to={hrefOf(home.trackTo[i] ?? `skills/${t.skill}`, example)} />)}
          {home.also.length > 0 && (
            <p className="hm-trk also"><a href={hrefOf('agent', example)}>Also {and(home.also)}</a></p>
          )}
        </section>
      )}

      {home.next ? <Top next={home.next} open={open} /> : <div className="hm-gap" />}

      <section className="hm-tl" aria-label="What happened">
        {home.days.length === 0 && (
          <div className="hm-empty"><span className="hm-ghost" aria-hidden="true" />What your agent does shows up here.</div>
        )}
        {/* Each line comes in quickly: only the first few are staggered, so the timeline is readable at once. */}
        {home.days.map((d) => (
          <div className="hm-grp" key={d.label}>
            <h2 className="hm-day">{d.label}</h2>
            <ul className="hm-rows">
              {d.items.map((e, i) => (
                <li className="hm-row" key={e.id} style={{ animationDelay: `${0.03 * Math.min(i, 5)}s` }}>
                  <PixelIcon kind={ICON[e.kind] ?? (e.kind as Pixel)} />
                  <span className="hm-t">
                    <Words text={e.title} />
                    {e.squares.length > 0 && <Squares squares={e.squares} />}
                  </span>
                  {e.act && e.act !== 'undo' && e.to && <a className="hm-act" href={hrefOf(e.to, example)}>{ACT[e.act]}</a>}
                  <time className="hm-when" dateTime={e.at}>{time(e.at)}</time>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </section>
    </div>
  )
}

/** A skill's way to a verified score: its parts that hold, of the three a score needs. It opens the skill's questions, or the skill when none waits, by a click or its key, said quietly beside it. */
function Track({ t, n, to }: { t: SkillTrack; n: number; to: string }) {
  const scored = t.score != null
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.key !== String(n) || !homeKey(e)) return
      e.preventDefault()
      location.hash = to
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [n, to])
  return (
    <a className="hm-trk" href={to} aria-keyshortcuts={String(n)}>
      <span className="hm-tn">
        <b>{t.title}</b>
        <span className="hm-bar" role="img" aria-label={scored ? `Verified, ${t.score}` : `${Math.min(t.holds, t.needs)} of ${t.needs} parts hold`}>
          {Array.from({ length: t.needs }, (_, i) => <i key={i} className={scored || i < t.holds ? 'h' : ''} style={{ animationDelay: `${0.3 + 0.14 * i}s` }} />)}
        </span>
        <Key k={String(n)} />
      </span>
      <span className="hm-tw">{scored ? `Verified: ${t.score}.` : t.line}</span>
    </a>
  )
}

/** A check's past tasks, a square each: what the agent did changed with the part, or not. */
function Squares({ squares, big }: { squares: ScoreSquare[]; big?: boolean }) {
  const changed = squares.filter((q) => q === 'better').length
  return (
    <span className={big ? 'hm-rsq' : 'hm-sq'} role="img" aria-label={`Changes what your agent does on ${changed} of ${squares.length} past ${squares.length === 1 ? 'task' : 'tasks'}`}>
      {squares.map((q, j) => <i key={j} className={q} style={big ? { animationDelay: `${0.25 + 0.09 * j}s` } : undefined} />)}
    </span>
  )
}

/** Whether what has focus got it from a click or a tap, not the keyboard:
 *  kept from the start, as the click may be on another page, such as the
 *  Home tab from Skills. */
let focusByPointer = true
if (typeof window !== 'undefined') {
  window.addEventListener('pointerdown', () => { focusByPointer = true }, true)
  window.addEventListener('keydown', (e) => { if (e.key === 'Tab') focusByPointer = false }, true)
}

/** Whether a key pressed on home is home's: not one with a modifier, or
 *  typed in a field. A link or button reached by keyboard does what it
 *  says; one that only has focus because it was clicked, such as the Home
 *  tab, doesn't hold the keys. */
function homeKey(e: KeyboardEvent): boolean {
  if (e.metaKey || e.ctrlKey || e.altKey || e.defaultPrevented || e.repeat) return false
  const t = e.target instanceof Element ? e.target : null
  if (t?.closest('input, textarea, select, [contenteditable="true"]')) return false
  return !(t?.closest('button, a') && !focusByPointer)
}

/** The top line: what happened, in a heading and a sentence, and what ↵ opens. */
function Top({ next, open }: { next: HomeNext; open: (n: HomeNext) => void }) {
  useEffect(() => {
    if (!next.to) return
    const on = (e: KeyboardEvent) => {
      if (e.key !== 'Enter' || !homeKey(e)) return
      e.preventDefault()
      open(next)
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [next, open])
  const news = NEWS.includes(next.kind)
  let go: ReactNode = null
  if (next.go && next.to) {
    go = (
      <a className="hm-go" href={`#/${next.to}`} onClick={(e) => { e.preventDefault(); open(next) }}>
        <b>{next.go}</b><Key k="↵" />
      </a>
    )
  }
  return (
    <section className={`hm-next${news ? ' news' : ''}`} aria-label="What’s new" key={next.id}>
      <h2 className="hm-hn"><span className="hm-hn-t"><Words text={next.title} /></span>{next.squares.length > 0 && <Squares squares={next.squares} big />}</h2>
      <p className="hm-hs"><Words text={next.sub} /></p>
      {go && <p className="hm-go-p">{go}</p>}
    </section>
  )
}
