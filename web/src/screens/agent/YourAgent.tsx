// Your agent (board LoopYourAgent): who the agent is and its proof. Its
// character, which is the way in to changing its look (click it, or L), and
// its name, typed in place as a heading (board AgentEditorWardrobe); every
// skill as a row with its track of parts that hold, out of 3; under them,
// what kelve can score, an area a line; and one thing at a time:
// how a score is earned, a skill ready for one, the verified run's step
// (what pays, then the model, the agent following quietly, then what it
// costs and what goes), the run going, with Cancel, a run that stopped, and
// a score arriving, with only "Give your agent a page" or "Not now". After
// "Not now", "Give your agent a page" stays under its name until it has
// one. Each score is a row of its own, a model a row, with "Score
// Rust on another model" under them; once the page is live, each row has
// Copy image, Save image and On your page.

import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { ApiError, changed, del, post } from '../../api/client'
import type { CharacterView, HandleView, HostedView, KindChoice, ModelPick, OfferView, Payer, PayerChoice, QuoteView, RunView, ScoredArea, ScoreView, SkillTrack, YourAgentView } from '../../api/types'
import { exampleAgent } from '../../example/agent'
import { Loading } from '../../Loader'
import { hrefOf } from '../../routes'
import { Character } from '../../ui/Character'
import { NOT_A_LOGIN, useToast } from '../../ui/kit'
import { madeOf } from '../../ui/pixels'
import { useLoad } from '../../useLoad'
import { AddressInPlace, KeyField, SignInSheet, addressOf, monthOf, pctOf, send, shortLink, useHosted } from '../hosted/common'
import { useAgentLoad } from './looks'

/** The example's state, from `?as=` in its address. */
const exampleAs = (example?: boolean) => (example ? new URLSearchParams(location.hash.split('?')[1] ?? '').get('as') : null)

/** Kept in this browser only: a convenience, never anything that must last. */
function remembered(key: string): boolean {
  try {
    return localStorage.getItem(key) === '1'
  } catch {
    return false
  }
}
function remember(key: string) {
  try {
    localStorage.setItem(key, '1')
  } catch {
    // Nothing kept: it's asked again next time.
  }
}

/** "3 parts hold". */
const holdWords = (n: number) => (n === 0 ? 'None hold yet' : n === 1 ? '1 part holds' : `${n} parts hold`)

/** A skill's scores, one a model: the latest on each agent and model, verified ones first, the biggest gain first. */
function scoresOf(all: ScoreView[], work: string | null): ScoreView[] {
  if (!work) return []
  const latest = new Map<string, ScoreView>()
  for (const s of [...all].sort((a, b) => b.at.localeCompare(a.at))) {
    if (s.kind !== work) continue
    const k = `${s.agent}/${s.model}`
    if (!latest.has(k)) latest.set(k, s)
  }
  return [...latest.values()].sort((a, b) => Number(b.verified) - Number(a.verified) || b.percent - a.percent)
}

/** What a score's image is saved as: `kelve-rust-opus-5-5.png`. */
const fileOf = (s: ScoreView) => `kelve-${addressOf(s.kindName)}-${addressOf(s.modelName)}.png`

/** Whether the person asked for less motion. */
const still = () => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches

/** A gain that counts up to itself the first time it's shown: the score arriving, quietly. */
function Rising({ to, run }: { to: number; run: boolean }) {
  const [n, setN] = useState(run && !still() ? 0 : to)
  useEffect(() => {
    if (!run || still()) {
      setN(to)
      return
    }
    let frame = 0
    const start = performance.now()
    const tick = (t: number) => {
      const k = Math.min(1, (t - start) / 900)
      setN(Math.round(to * (1 - (1 - k) ** 3)))
      if (k < 1) frame = requestAnimationFrame(tick)
    }
    frame = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(frame)
  }, [to, run])
  return <>{pctOf(n)}</>
}

/** Whether a key press belongs to something focused, which handles its own keys. */
const own = (e: KeyboardEvent) => !!(e.target as HTMLElement).closest('input, textarea, select, [contenteditable], button, a, .scrim')

export function YourAgent({ example, start }: { example?: boolean; start?: boolean }) {
  const as = exampleAs(example)
  const page = useAgentLoad<YourAgentView>('/api/your-agent', example ? exampleAgent(as) : undefined, ['settings', 'skills', 'asks'])
  const hosted = useHosted()
  const h = hosted.data
  const scores = useLoad<ScoreView[]>(h?.signedIn ? '/api/hosted/scores' : null, ['settings'])
  const [toast, say] = useToast()
  // The verified run's step, open for a kind of work.
  const [step, setStep] = useState<string | null>(null)
  const [signing, setSigning] = useState<string | null>(as === 'sign-in' ? 'rust' : null)
  // Scores whose page offer was put off; in the example, the one it shows put off.
  const [offerGone, setOfferGone] = useState<string[]>(as === 'not-now' ? ['s1'] : [])
  // The page offered again, from "Give your agent a page" beside its look.
  const [offering, setOffering] = useState<string | null>(null)
  const [justLive, setJustLive] = useState(false)
  const p = page.data
  const list = useMemo(() => scores.data ?? [], [scores.data])
  const tracks = useMemo(() => p?.tracks ?? [], [p?.tracks])
  const live = !!(h?.public && h.handle)

  // Opening the step: signed in to kelve.ai first.
  const open = useCallback(
    (work: string) => {
      if (h && !h.signedIn && !example) setSigning(work)
      else setStep(work)
    },
    [h, example],
  )
  // From home's ↵, or the example: the step open from the start.
  const opened = useRef(false)
  useEffect(() => {
    if (opened.current || !p) return
    const first = tracks.find((t) => t.ready)?.work ?? tracks.find((t) => t.work)?.work
    if (as?.startsWith('pays') || as === 'filtering') {
      opened.current = true
      setStep(first ?? 'rust')
    } else if (start && first && h) {
      opened.current = true
      open(first)
    }
  }, [p, h, as, start, tracks, open])

  if (!p) return <Loading error={page.error} />
  const c = p.character
  // While there's no page: the newest verified score, and that one if it's not yet been offered a page.
  const newest = live ? undefined : [...list].sort((a, b) => b.at.localeCompare(a.at)).find((s) => s.verified)
  const offered = offering ? list.find((s) => s.id === offering) : undefined
  const hero = offered ?? (newest && !offerGone.includes(newest.id) && (example || !remembered(`kelve:page-offer:${newest.id}`)) ? newest : undefined)
  const going = h?.going ?? null
  const stopped = h?.stopped && !offerGone.includes(`run:${h.stopped}`) && (example || !remembered(`kelve:run-stopped:${h.stopped}`)) ? h.stopped : null
  const ready = tracks.find((t) => t.ready && !scoresOf(list, t.work).some((s) => s.verified))

  const notNow = (s: ScoreView) => {
    if (!example) remember(`kelve:page-offer:${s.id}`)
    setOfferGone((g) => [...g, s.id])
    setOffering(null)
  }
  const cancel = (id: string) =>
    void del<RunView>(`/api/hosted/runs/${encodeURIComponent(id)}`).then(
      () => {
        hosted.reload()
        say('The run is cancelled. kelve.ai deleted your parts.')
      },
      (e: Error) => say(e.message),
    )
  const takeDown = () =>
    void send<HostedView>('/api/hosted/page', { public: false }).then(
      () => {
        hosted.reload()
        say('Your page is down. Its address stays yours.')
      },
      (e: Error) => say(e.message),
    )

  let moment: ReactNode = null
  if (step) {
    moment = (
      <RunStep
        key={step}
        work={step}
        holds={tracks.find((t) => t.work === step)?.holds ?? 0}
        as={as}
        onClose={() => setStep(null)}
        onStarted={() => {
          setStep(null)
          hosted.reload()
        }}
      />
    )
  } else if (going && !offered) {
    moment = <Running id={going} example={example} holds={(r) => tracks.find((t) => t.work === r.kind)?.holds ?? 0} onCancel={() => cancel(going)} />
  } else if (stopped && !offered) {
    moment = (
      <Stopped
        id={stopped}
        onAgain={(work) => open(work ?? ready?.work ?? tracks.find((t) => t.ready)?.work ?? 'rust')}
        onNotNow={() => {
          if (!example) remember(`kelve:run-stopped:${stopped}`)
          setOfferGone((g) => [...g, `run:${stopped}`])
        }}
      />
    )
  } else if (hero) {
    moment = (
      <PageOffer
        key={hero.id}
        score={hero}
        h={h}
        person={p.person}
        example={example}
        taken={as === 'taken'}
        onNotNow={() => notNow(hero)}
        onLive={(address) => {
          remember(`kelve:page-offer:${hero.id}`)
          setOffering(null)
          setJustLive(true)
          hosted.reload()
          scores.reload()
          say(`Your agent’s page is live at ${address}`)
        }}
      />
    )
  } else if (ready) {
    moment = <Ready track={ready} flat={scoresOf(list, ready.work)[0]} onGo={() => ready.work && open(ready.work)} />
  } else if (tracks.length === 0) {
    moment = <p className="ya-none">Three parts that hold in one skill earn a verified score.</p>
  }

  return (
    <div className="ya">
      <section className="ya-top" aria-label="Your agent">
        <LookLink example={example}>
          <Character size={120} look={c.look} made={madeOf(c.made)} label={c.name} />
        </LookLink>
        <div>
          <Name character={c} example={example} onKept={page.reload} />
          <div className="ya-sub">
            {live && h?.page && (
              <a className={`live${justLive ? ' ya-arrive' : ''}`} href={h.page} target="_blank" rel="noreferrer">
                <i className="sd holds" aria-hidden="true" />
                <span className="addr">{shortLink(h.page)}</span>
              </a>
            )}
            {newest && !hero && (
              <button
                type="button"
                onClick={() => {
                  setStep(null)
                  setOffering(newest.id)
                }}
              >
                Give your agent a page
              </button>
            )}
            {live && (
              <button type="button" onClick={takeDown}>
                Take the page down
              </button>
            )}
          </div>
        </div>
      </section>

      <Tracks tracks={tracks} scores={list} live={live} another={!step && !going && !hero} example={example} say={say} onAnother={open} onShown={scores.reload} />

      {moment && <div className="ya-sc">{moment}</div>}
      {!step && <Areas areas={p.areas} example={example} say={say} onStarted={page.reload} />}
      {signing && (
        <SignInSheet
          onClose={() => setSigning(null)}
          onDone={() => {
            setStep(signing)
            setSigning(null)
          }}
        />
      )}
      {toast}
    </div>
  )
}

/**
 * The way in to changing its look: the character itself. It lifts as it's
 * pointed at and says what a click does; L does the same from anywhere on
 * the page that isn't being typed in.
 */
function LookLink({ example, children }: { example?: boolean; children: ReactNode }) {
  const to = hrefOf('agent/look', example)
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() !== 'l' || e.metaKey || e.ctrlKey || e.altKey || e.defaultPrevented) return
      // Not while something's being typed, or a sheet is over the page.
      if ((e.target as HTMLElement).closest('input, textarea, select, [contenteditable], .scrim')) return
      e.preventDefault()
      location.hash = to
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [to])
  return (
    <a className="ya-look" href={to} aria-label="Change its look" aria-keyshortcuts="L">
      {children}
      <span className="tip" aria-hidden="true">
        <b>Change its look</b>
        <kbd>L</kbd>
      </span>
    </a>
  )
}

/** The longest a name is, as kelve keeps it. */
const MOST_NAME = 24

/**
 * Its name, written in place: a heading you click and type into, kept as
 * you type. Never a field, so nothing takes it for a login. Emptied, it's
 * "Sam’s agent" again. A name kelve won't keep says why under it.
 */
function Name({ character, example, onKept }: { character: CharacterView; example?: boolean; onKept: () => void }) {
  const at = useRef<HTMLSpanElement>(null)
  const [said, setSaid] = useState<string>()
  const kept = character.named ? character.name : ''
  const typed = useRef(kept)
  const timer = useRef(0)
  // Whether nothing's written: then it says what it's called until it's given a name.
  const [empty, setEmpty] = useState(kept === '')
  // What's kept is what it shows, unless it's being typed in.
  useEffect(() => {
    const el = at.current
    if (!el || document.activeElement === el) return
    el.textContent = kept
    typed.current = kept
    setEmpty(kept === '')
  }, [kept])
  useEffect(() => () => window.clearTimeout(timer.current), [])
  const keep = (name: string) => {
    if (example) return
    post<CharacterView>('/api/character', { name }).then(
      () => {
        setSaid(undefined)
        changed('settings')
        onKept()
      },
      (e: Error) => setSaid(e.message),
    )
  }
  const onInput = () => {
    const el = at.current
    if (!el) return
    // Plain words on one line, no longer than kelve keeps.
    const plain = (el.textContent ?? '').replace(/\s+/g, ' ')
    const text = Array.from(plain).slice(0, MOST_NAME).join('')
    if (text !== el.textContent) {
      el.textContent = text
      const end = document.createRange()
      end.selectNodeContents(el)
      end.collapse(false)
      const sel = window.getSelection()
      sel?.removeAllRanges()
      sel?.addRange(end)
    }
    typed.current = text
    setEmpty(text === '')
    window.clearTimeout(timer.current)
    timer.current = window.setTimeout(() => keep(text.trim()), 450)
  }
  const done = () => {
    window.clearTimeout(timer.current)
    const el = at.current
    const text = typed.current.trim()
    if (el) el.textContent = text
    setEmpty(text === '')
    if (text !== kept) keep(text)
  }
  return (
    <>
      {/* Anywhere on the heading puts the caret in it. */}
      <h1 onClick={(e) => e.target === e.currentTarget || (e.target as HTMLElement).classList.contains('ya-name-ph') ? at.current?.focus() : undefined}>
        <span
          {...NOT_A_LOGIN}
          ref={at}
          className="ya-name"
          role="textbox"
          tabIndex={0}
          contentEditable
          suppressContentEditableWarning
          spellCheck={false}
          aria-label="What it’s called"
          aria-describedby={said ? 'ya-name-said' : undefined}
          onInput={onInput}
          onBlur={done}
          onPaste={(e) => {
            e.preventDefault()
            document.execCommand('insertText', false, e.clipboardData.getData('text/plain'))
          }}
          onKeyDown={(e) => {
            if (e.key === 'Enter' || e.key === 'Escape') {
              e.preventDefault()
              e.currentTarget.blur()
            }
          }}
        />
        {empty && <span className="ya-name-ph">{character.named ? 'Your agent' : character.name}</span>}
      </h1>
      {said && <p className="ya-name-said" id="ya-name-said" role="alert">{said}</p>}
    </>
  )
}

/**
 * What kelve can score: every kind of work with a verified benchmark, a
 * line each. One the person has is theirs; one they haven't starts a skill
 * for it, which gives it a track; one whose tasks are still coming says so.
 */
function Areas({ areas, example, say, onStarted }: { areas: ScoredArea[]; example?: boolean; say: (text: string) => void; onStarted: () => void }) {
  const [starting, setStarting] = useState<string | null>(null)
  if (areas.length === 0) return null
  const start = (a: ScoredArea) => {
    if (example) return say('The example can’t be changed. Start one in your own kelve.')
    setStarting(a.work)
    post<YourAgentView>('/api/your-agent/areas', { work: a.work })
      .then(
        () => {
          changed('skills')
          onStarted()
        },
        (e: Error) => say(e.message),
      )
      .finally(() => setStarting(null))
  }
  return (
    <section className="ya-areas" aria-label="What kelve can score">
      <h2>What kelve can score</h2>
      <ul>
        {areas.map((a) => (
          <li key={a.work}>
            <b>{a.label}</b>
            {a.yours ? (
              <span className="yours"><i className="sd holds" aria-hidden="true" />Yours</span>
            ) : a.coming ? (
              <span>Coming</span>
            ) : (
              <button type="button" disabled={starting === a.work} onClick={() => start(a)}>
                Start a {a.label} skill
              </button>
            )}
          </li>
        ))}
      </ul>
    </section>
  )
}

/** Every skill a row with its track; a skill with scores, a row for each model under it. */
function Tracks({ tracks, scores, live, another, example, say, onAnother, onShown }: {
  tracks: SkillTrack[]
  scores: ScoreView[]
  live: boolean
  /** Whether another model can be scored now: not while a run goes or its step is open, nor while a score offers a page, which has only its two choices. */
  another: boolean
  example?: boolean
  say: (text: string) => void
  onAnother: (work: string) => void
  onShown: () => void
}) {
  if (tracks.length === 0) return null
  return (
    <ul className="ya-rows">
      {tracks.flatMap((t) => {
        const ss = scoresOf(scores, t.work)
        const bar = (
          <span className="bar" aria-hidden="true">
            {t.work && [0, 1, 2].map((i) => <i key={i} className={i < Math.min(t.holds, t.needs) ? 'h' : undefined} />)}
          </span>
        )
        if (ss.length === 0) {
          return [
            <li key={t.skill}>
              <b>{t.title}</b>
              {bar}
              <span>{t.line}</span>
              <span className="ac" />
            </li>,
          ]
        }
        const more = another && t.work
        return [
          <li key={t.skill} className="head">
            <b>{t.title}</b>
            {bar}
            <span>{holdWords(t.holds)}</span>
            <span className="ac" />
          </li>,
          ...ss.map((s, i) => <ScoreRow key={s.id} s={s} last={!more && i === ss.length - 1} live={live} example={example} say={say} onShown={onShown} />),
          ...(more
            ? [
                <li key={`${t.skill}:more`} className="sc more last">
                  <span>
                    <button type="button" onClick={() => t.work && onAnother(t.work)}>
                      Score {t.title} on another model
                    </button>
                  </span>
                </li>,
              ]
            : []),
        ]
      })}
    </ul>
  )
}

/** A score, as a row under its skill: the gain, the agent and model, the month, and once the page is live what to do with it. */
function ScoreRow({ s, last, live, example, say, onShown }: { s: ScoreView; last: boolean; live: boolean; example?: boolean; say: (text: string) => void; onShown: () => void }) {
  const [shown, setShown] = useState(s.shown)
  useEffect(() => setShown(s.shown), [s.shown])
  // New since this browser last showed it: it arrives, once.
  const [fresh] = useState(() => !example && !remembered(`kelve:score-seen:${s.id}`))
  useEffect(() => remember(`kelve:score-seen:${s.id}`), [s.id])
  const image = `/api/hosted/scores/${encodeURIComponent(s.id)}/image`
  const copy = () => {
    if (example) return say('The example has no images to copy.')
    if (!navigator.clipboard?.write || typeof ClipboardItem === 'undefined') return say('This browser can’t copy images. Save it instead.')
    // Asked for in the click, so the browser lets it be copied once it comes.
    const png = fetch(image, { credentials: 'same-origin' }).then((r) => {
      if (!r.ok) throw new Error('kelve.ai didn’t give the image. Try again in a minute.')
      return r.blob()
    })
    navigator.clipboard.write([new ClipboardItem({ 'image/png': png })]).then(
      () => say('Image copied'),
      () => say('The image couldn’t be copied. Save it instead.'),
    )
  }
  const toggle = () => {
    const on = !shown
    setShown(on)
    send<ScoreView>(`/api/hosted/scores/${encodeURIComponent(s.id)}`, { shown: on }).then(
      () => {
        onShown()
        say(on ? 'On your page' : 'Off your page')
      },
      (e: Error) => {
        setShown(!on)
        say(e.message)
      },
    )
  }
  return (
    <li className={['sc', last && 'last', fresh && 'ya-arrive'].filter(Boolean).join(' ')}>
      <span className={s.verified ? 'pct' : 'pct flat'}>{pctOf(s.percent)}</span>
      <span className="m">
        {s.agentName} on {s.modelName}
        {!s.verified && <small>{s.judgeCounted ? 'No clear difference' : 'Not verified'}</small>}
      </span>
      <span className="d">{monthOf(s.at)}</span>
      <span className="ac">
        {live && (
          <>
            <button type="button" className="b" onClick={copy}>
              Copy image
            </button>
            <a href={example ? undefined : image} download={fileOf(s)} onClick={example ? () => say('The example has no images to save.') : undefined}>
              Save image
            </a>
            <button type="button" className={shown ? 'on' : undefined} aria-pressed={shown} onClick={toggle}>
              {shown ? (
                <>
                  <i className="sd holds" aria-hidden="true" />
                  On your page
                </>
              ) : (
                'Not on your page'
              )}
            </button>
          </>
        )}
      </span>
    </li>
  )
}

/** A skill ready for a verified score, or one whose run found no clear difference: one way on. */
function Ready({ track, flat, onGo }: { track: SkillTrack; flat?: ScoreView; onGo: () => void }) {
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.key !== 'Enter' || e.defaultPrevented || own(e)) return
      e.preventDefault()
      onGo()
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [onGo])
  return (
    <div className="ya-run">
      <p className="hn">{flat ? `No clear difference on ${track.title} yet` : `${track.title} is ready for a verified score`}</p>
      <p className="hs">
        {flat
          ? `With your skills, ${flat.agentName} on ${flat.modelName} did about as well as without them. Teach it more, then score it again.`
          : `Your agent and the same agent and model without your skills do the same secret ${track.title} tasks. Hidden tests check both.`}
      </p>
      <p className="hgo">
        <button type="button" onClick={onGo}>
          <b>{flat ? 'Score it again' : 'Get a verified score'}</b>
          <kbd aria-hidden="true">↵</kbd>
        </button>
      </p>
    </div>
  )
}

/** How often the run is asked how it stands, while it goes. */
const EVERY = 2_000

/** The run going: real progress, what it runs as, and a way to stop it. */
function Running({ id, example, holds, onCancel }: { id: string; example?: boolean; holds: (r: RunView) => number; onCancel: () => void }) {
  const run = useLoad<RunView>(`/api/hosted/runs/${encodeURIComponent(id)}`, ['settings'])
  const r = run.data
  const { reload } = run
  const going = r?.state === 'queued' || r?.state === 'running'
  useEffect(() => {
    if (!going || example) return
    const t = window.setInterval(reload, EVERY)
    return () => window.clearInterval(t)
  }, [going, example, reload])
  if (!r) {
    return run.error ? (
      <p className="ya-none">{run.error}</p>
    ) : (
      <p className="run">
        <i className="sd checking" aria-hidden="true" />
        Starting the verified run…
      </p>
    )
  }
  const done = r.squares.filter((s) => s !== 'waiting' && s !== 'running').length
  const n = holds(r)
  const what = `verified ${r.kindName} tasks with ${r.agentName} on ${r.modelName}`
  const paused = r.pausedUntil ? new Date(r.pausedUntil).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }) : null
  const line =
    r.state === 'queued'
      ? `Waiting for room to run ${what}. You can leave this page.`
      : paused
        ? `Paused: your Claude plan reached its limit. The ${what} go on by themselves at ${paused}.`
        : `Running ${what}: ${done} of ${r.squares.length}, with your ${n === 1 ? 'part' : `${n} parts`} and without them.`
  return (
    <p className="run">
      <i className="sd checking" aria-hidden="true" />
      <span role="status" aria-live="polite">
        {line}
      </span>
      <button type="button" onClick={onCancel}>
        Cancel the run
      </button>
    </p>
  )
}

/** A run that stopped without a score: what happened, and trying again. */
function Stopped({ id, onAgain, onNotNow }: { id: string; onAgain: (work: string | null) => void; onNotNow: () => void }) {
  const run = useLoad<RunView>(`/api/hosted/runs/${encodeURIComponent(id)}`, ['settings'])
  const r = run.data
  const again = useCallback(() => onAgain(r?.kind ?? null), [onAgain, r?.kind])
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.defaultPrevented || own(e)) return
      if (e.key === 'Enter') {
        e.preventDefault()
        again()
      } else if (e.key === 'Escape' && !(e.target as HTMLElement).closest('.scrim')) {
        e.preventDefault()
        onNotNow()
      }
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [again, onNotNow])
  if (!r && !run.error) return null
  return (
    <div className="ya-run" role="region" aria-label="The run stopped">
      <p className="hn">{r ? `The verified ${r.kindName} run stopped` : 'The verified run stopped'}</p>
      <p className="hs">
        {r ? `With ${r.agentName} on ${r.modelName}. ` : ''}
        {r?.why ?? 'kelve.ai couldn’t finish it.'} Nothing was scored, and kelve.ai deleted your parts.
      </p>
      <p className="acts">
        <button type="button" onClick={again}>
          <b>Try again</b>
          <kbd aria-hidden="true">↵</kbd>
        </button>
        <button type="button" onClick={onNotNow}>
          Not now
        </button>
      </p>
    </div>
  )
}

/** A score arrived: what it is, and a page offered, or not now. Giving one chooses its address, in place: the person's name. */
function PageOffer({ score: s, h, person, example, taken, onNotNow, onLive }: {
  score: ScoreView
  h?: HostedView
  person: string | null
  example?: boolean
  /** The example's address someone has, typed in. */
  taken?: boolean
  onNotNow: () => void
  onLive: (address: string) => void
}) {
  const [choosing, setChoosing] = useState(!!taken)
  const [typed, setTyped] = useState<string | null>(taken ? 'alex' : null)
  const [check, setCheck] = useState<HandleView | null>(null)
  const [said, setSaid] = useState<string>()
  const [busy, setBusy] = useState(false)
  // The first time it's shown, the gain rises to itself.
  const [fresh] = useState(() => !example && !remembered(`kelve:score-risen:${s.id}`))
  useEffect(() => remember(`kelve:score-risen:${s.id}`), [s.id])
  const value = typed ?? addressOf(person ?? h?.handle ?? '')
  useEffect(() => {
    if (!choosing || !value.trim()) return
    let gone = false
    const t = window.setTimeout(() => {
      send<HandleView>('/api/hosted/handle/check', { handle: value }).then(
        (c) => !gone && setCheck(c),
        (e: Error) => !gone && setSaid(e.message),
      )
    }, 250)
    return () => {
      gone = true
      window.clearTimeout(t)
    }
  }, [choosing, value])
  const give = useCallback(async () => {
    if (busy) return
    setBusy(true)
    try {
      if (!h?.handle) await send<HostedView>('/api/hosted/handle', { handle: value })
      const up = await send<HostedView>('/api/hosted/page', { public: true })
      await send<ScoreView>(`/api/hosted/scores/${encodeURIComponent(s.id)}`, { shown: true })
      onLive(shortLink(up.page ?? `kelve.ai/@${value}`))
    } catch (e) {
      setSaid((e as Error).message)
      setBusy(false)
    }
  }, [busy, h?.handle, value, s.id, onLive])
  // An address kept from before the page was taken down: one step.
  const go = useCallback(() => (h?.handle ? void give() : setChoosing(true)), [h?.handle, give])
  const ok = !!check && check.handle === value.trim().replace(/^@/, '').toLowerCase() && check.available
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return
      if (e.key === 'Enter' && !own(e)) {
        e.preventDefault()
        if (!choosing) go()
        else if (ok) void give()
      } else if (e.key === 'Escape' && !(e.target as HTMLElement).closest('.scrim')) {
        e.preventDefault()
        if (choosing) setChoosing(false)
        else onNotNow()
      }
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [choosing, ok, go, give, onNotNow])
  return (
    <div className={fresh ? 'ya-won' : undefined}>
      <p className="ya-score">
        <em>
          <Rising to={s.percent} run={fresh} />
        </em>{' '}
        on verified {s.kindName} tasks
      </p>
      <p className="ver">
        With {s.agentName} on {s.modelName}, against the same agent and model without your {s.kindName} skill. {s.bankSaid || `kelve ${s.kindName} tasks`}, {monthOf(s.at)}.
      </p>
      {choosing && (
        <>
          <p className="ya-addr">
            <AddressInPlace value={value} onChange={setTyped} onDone={() => void give()} check={check} />
          </p>
          <p className="hint">Your page shows your agent, its name and the scores you put on it. Nothing of your work.</p>
        </>
      )}
      {said && (
        <p className="hs-alert" role="alert">
          {said}
        </p>
      )}
      {choosing ? (
        <p className="acts">
          <button type="button" disabled={!ok || busy} onClick={() => void give()}>
            <b>Give it this page</b>
            <kbd aria-hidden="true">↵</kbd>
          </button>
          <button type="button" onClick={() => setChoosing(false)}>
            Not now
          </button>
        </p>
      ) : (
        <p className="acts">
          <button type="button" disabled={busy} onClick={go}>
            <b>Give your agent a page</b>
            <kbd aria-hidden="true">↵</kbd>
          </button>
          <button type="button" onClick={onNotNow}>
            Not now
          </button>
        </p>
      )}
    </div>
  )
}

/** How each way to pay is offered, what its key is called, and how a kept one starts. */
const PAYS: Record<Payer, { label: string; small: string; field: string; kept: string; your: string }> = {
  subscription: { label: 'Your Claude subscription', small: 'from claude setup-token', field: 'The token claude setup-token gave you', kept: 'sk-ant-oat01-', your: 'your Claude subscription' },
  anthropic: { label: 'An Anthropic key', small: '', field: 'Your Anthropic API key', kept: 'sk-ant-api03-', your: 'an Anthropic key' },
  openAi: { label: 'An OpenAI key', small: '', field: 'Your OpenAI API key', kept: 'sk-', your: 'an OpenAI key' },
  google: { label: 'A Google key', small: '', field: 'Your Google API key', kept: 'AIza', your: 'a Google key' },
  openRouter: { label: 'An OpenRouter key', small: 'Claude and GPT models', field: 'Your OpenRouter API key', kept: 'sk-or-', your: 'an OpenRouter key' },
}

/** More models than this, and they're filtered, by family, in two columns. */
const LONG = 8

/** The example's way to pay, for each of its states. */
const EXAMPLE_PAYS: Record<string, Payer> = { 'pays-subscription': 'subscription', 'pays-openai': 'openAi', 'pays-openrouter': 'openRouter', filtering: 'openRouter' }

/**
 * The verified run's step: what pays first, then the model, a plain
 * choice, the person's own agent's model first; the agent it runs in
 * follows, quietly, changeable; then what it costs, what goes, and Start.
 */
function RunStep({ work, holds, as, onClose, onStarted }: { work: string; holds: number; as: string | null; onClose: () => void; onStarted: (r: RunView) => void }) {
  const hosted = useHosted()
  const offer = useLoad<OfferView>(hosted.data?.signedIn ? '/api/hosted/offer' : null, ['settings'])
  const o = offer.data
  const kind = o?.kinds.find((k) => k.kind === work)
  const [payer, setPayer] = useState<Payer | null>(as ? (EXAMPLE_PAYS[as] ?? null) : null)
  const [model, setModel] = useState<string | null>(null)
  const [agentAt, setAgentAt] = useState(0)
  const [key, setKey] = useState(as === 'filtering' ? 'sk-or-v1-0000000000' : '')
  const [filter, setFilter] = useState(as === 'filtering' ? 'mini' : '')
  const [quote, setQuote] = useState<QuoteView | null>(null)
  const [quoteSaid, setQuoteSaid] = useState<string>()
  const [seeing, setSeeing] = useState(false)
  const [busy, setBusy] = useState(false)
  const [said, setSaid] = useState<string>()
  const keyIn = useRef<HTMLInputElement>(null)
  // What pays first: the one chosen, else one kelve keeps, else the first that pays for anything.
  const choice: PayerChoice | undefined = o
    ? (o.payers.find((p) => p.payer === payer) ?? o.payers.find((p) => p.kept && p.models.length > 0) ?? o.payers.find((p) => p.models.length > 0) ?? o.payers[0])
    : undefined
  const models = useMemo(() => choice?.models ?? [], [choice])
  const long = models.length > LONG
  const needle = filter.trim().toLowerCase()
  // A long list by family, the family of the agent's own model first, it at its top.
  const grouped = long ? [...new Set(models.map((m) => m.family))].flatMap((f) => models.filter((m) => m.family === f)) : models
  const shown = long && needle ? grouped.filter((m) => `${m.name} ${m.family} ${m.model}`.toLowerCase().includes(needle)) : grouped
  const pick: ModelPick | undefined = shown.find((m) => m.model === model) ?? shown[0]
  const agent = pick ? pick.agents[agentAt % pick.agents.length] : undefined
  const left = o?.runs.left ?? 0
  const payerNow = choice?.payer
  const modelNow = pick?.model
  const agentNow = agent?.agent

  // What it costs, worked out as soon as what pays and the model are chosen: nothing of yours goes for it.
  useEffect(() => {
    if (!payerNow || !modelNow || !agentNow) {
      setQuote(null)
      return
    }
    let gone = false
    setQuoteSaid(undefined)
    const t = window.setTimeout(() => {
      send<QuoteView>('/api/hosted/runs/quote', { kind: work, agent: agentNow, model: modelNow, payer: payerNow }).then(
        (q) => !gone && setQuote(q),
        (e: Error) => {
          if (gone) return
          setQuote(null)
          setQuoteSaid(e.message)
        },
      )
    }, 150)
    return () => {
      gone = true
      window.clearTimeout(t)
    }
  }, [work, payerNow, modelNow, agentNow])

  const startRun = useCallback(() => {
    if (!choice || !pick || !agent || !kind || busy || left === 0 || !quote) return
    if (!choice.kept && !key.trim()) {
      setSaid(choice.payer === 'subscription' ? 'Paste the token claude setup-token gave you first.' : `Paste ${PAYS[choice.payer].your.replace(/^an? /, 'your ')} first.`)
      keyIn.current?.focus()
      return
    }
    setBusy(true)
    setSaid(undefined)
    send<RunView>('/api/hosted/runs/start', { kind: work, agent: agent.agent, model: pick.model, payer: choice.payer, key: key.trim() || undefined, digest: kind.digest }).then(
      (r) => onStarted(r),
      (e: Error) => {
        setSaid(e.message)
        setBusy(false)
        if (e instanceof ApiError && e.status === 400 && /key|token/i.test(e.message)) keyIn.current?.focus()
        offer.reload()
      },
    )
  }, [choice, pick, agent, kind, busy, left, quote, key, work, onStarted, offer])

  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return
      const t = e.target as HTMLElement
      if (t.closest('textarea, [contenteditable], .scrim')) return
      if (e.key === 'Escape') {
        e.preventDefault()
        onClose()
      } else if (e.key === 'Enter' && !t.closest('button, a, .filt')) {
        e.preventDefault()
        startRun()
      }
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [onClose, startRun])

  const kindName = kind?.name ?? work
  if (!o) {
    return (
      <div className="key">
        <h2>Get a verified score for {kindName}</h2>
        {offer.error ? (
          <>
            <p className="hs-alert" role="alert">
              {offer.error}
            </p>
            <p className="acts">
              <button type="button" onClick={offer.reload}>
                <b>Try again</b>
              </button>
              <button type="button" onClick={onClose}>
                Not now
              </button>
            </p>
          </>
        ) : (
          <p className="lede2">Asking kelve.ai what it can run…</p>
        )}
      </div>
    )
  }
  const parts = kind?.parts ?? holds
  return (
    <div className="key ya-step-in" role="region" aria-labelledby="ya-key-h">
      <h2 id="ya-key-h">Get a verified score for {kindName}</h2>
      <p className="lede2">Your agent with your skills, against the same agent and model without them, on secret tasks. Hidden tests check both.</p>

      <p className="lab" id="ya-pays">
        What pays?
      </p>
      <ul className="opts" role="radiogroup" aria-labelledby="ya-pays">
        {o.payers.map((p) => (
          <li key={p.payer} role="none" className={p.payer === choice?.payer ? 'on' : undefined}>
            <button
              type="button"
              role="radio"
              aria-checked={p.payer === choice?.payer}
              onClick={() => {
                setPayer(p.payer)
                setModel(null)
                setAgentAt(0)
                setKey('')
                setFilter('')
                setSaid(undefined)
              }}
            >
              <span>{PAYS[p.payer].label}</span>
              <small>{PAYS[p.payer].small}</small>
            </button>
          </li>
        ))}
      </ul>
      {choice && (
        <>
          <KeyField
            inputRef={keyIn}
            className={`keyin${key ? ' mine' : choice.kept ? ' kept' : ''}`}
            value={key}
            onChange={setKey}
            placeholder={choice.kept ? `${PAYS[choice.payer].kept}••••••••••••••••` : PAYS[choice.payer].field}
            label={choice.kept ? `${PAYS[choice.payer].field}. kelve keeps one: paste another to use it instead.` : PAYS[choice.payer].field}
          />
          <p className="hint">kelve keeps it sealed, and sends it only with a run you start. Forget it any time in Settings, Account.</p>
        </>
      )}

      <p className="lab" id="ya-models">
        Which model?
      </p>
      {models.length === 0 ? (
        <p className="ya-none">kelve.ai can’t run a model for you yet. Try again later.</p>
      ) : (
        <>
          {long && (
            <input
              {...NOT_A_LOGIN}
              className={`filt${filter ? ' mine' : ''}`}
              value={filter}
              onChange={(e) => {
                setFilter(e.target.value)
                setModel(null)
                setAgentAt(0)
              }}
              placeholder="Filter models"
              aria-label="Filter models"
              spellCheck={false}
            />
          )}
          <ul className={long && !needle ? 'opts cols' : 'opts'} role="radiogroup" aria-labelledby="ya-models">
            {shown.flatMap((m, i) => {
              const head = long && !needle && (i === 0 || shown[i - 1].family !== m.family)
              return [
                ...(head
                  ? [
                      <li key={`g:${m.family}`} className="grp" role="presentation">
                        {m.family}
                      </li>,
                    ]
                  : []),
                <li key={m.model} role="none" className={m.model === pick?.model ? 'on' : undefined}>
                  <button
                    type="button"
                    role="radio"
                    aria-checked={m.model === pick?.model}
                    onClick={() => {
                      setModel(m.model)
                      setAgentAt(0)
                    }}
                  >
                    <span>{m.name}</span>
                    <small>{m.yours ? 'your agent’s model' : ''}</small>
                  </button>
                </li>,
              ]
            })}
            {shown.length === 0 && (
              <li className="grp" role="presentation">
                No model has that in its name.
              </li>
            )}
          </ul>
          {agent && pick && (
            <p className="runsin">
              Runs in {agent.name}.
              {pick.agents.length > 1 && (
                <button type="button" onClick={() => setAgentAt((n) => n + 1)}>
                  Another agent
                </button>
              )}
            </p>
          )}
          <p className={`cost${quote ? '' : ' waiting'}`} aria-live="polite">
            {quoteSaid
              ? quoteSaid
              : !quote
                ? 'Working out what it costs…'
                : quote.payer === 'subscription'
                  ? `About ${quote.agentRuns} runs of your agent on your Claude plan`
                  : `${quote.dollars < 1 ? 'Under $1' : `About $${Math.round(quote.dollars)}`} on your ${quote.providerName} key`}
          </p>
          {quote && (
            <p className="tasks">
              {quote.tasks} {quote.kindName} tasks, each run {quote.runsPerTask} times with your parts and without them. It takes about {quote.minutes} minutes.
            </p>
          )}
          <Goes kind={kind} parts={parts} kindName={kindName} seeing={seeing} onSee={() => setSeeing(!seeing)} />
        </>
      )}
      {said && (
        <p className="hs-alert" role="alert">
          {said}
        </p>
      )}
      <p className="acts">
        {models.length > 0 && (
          <button type="button" disabled={busy || left === 0 || !quote || parts === 0} onClick={startRun}>
            <b>{busy ? 'Starting the run…' : 'Start the run'}</b>
            <kbd aria-hidden="true">↵</kbd>
          </button>
        )}
        <button type="button" onClick={onClose}>
          Not now
        </button>
        {models.length > 0 && <span>{left === 0 ? 'No runs left today. More come at midnight UTC.' : `${left} ${left === 1 ? 'run' : 'runs'} left today`}</span>}
      </p>
    </div>
  )
}

/** What goes, said in a line, and shown exactly on asking. */
function Goes({ kind, parts, kindName, seeing, onSee }: { kind?: KindChoice; parts: number; kindName: string; seeing: boolean; onSee: () => void }) {
  if (parts === 0) return <p className="goes">None of your {kindName} parts hold yet, so nothing would go. Teach your agent, and come back when three hold.</p>
  return (
    <>
      <p className="goes">
        Only your {parts} {kindName} {parts === 1 ? 'part that holds goes' : 'parts that hold go'}, with secrets and paths taken out, and kelve.ai deletes them after the run.{' '}
        <button type="button" aria-expanded={seeing} onClick={onSee}>
          {seeing ? 'Hide what goes' : 'See exactly what goes'}
        </button>
      </p>
      {seeing && kind && (
        <pre className="ya-goes" aria-label={`Exactly what goes: ${kind.skills.map((f) => f.path).join(', ')}`}>
          {kind.preview}
        </pre>
      )}
    </>
  )
}
