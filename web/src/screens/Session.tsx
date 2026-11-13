// A session in the log, in the frame a file has: the window to itself, the
// session as a file in a flow's form, read only, a line each with its
// number and the time, and each reminder kelve gave a marked line of its
// own, in its place. What came back is folded under a line. Beside it, at
// the head of the column, the picture of where it happened, with one
// control on it to play and pause, as a film has; under it, what was asked.
//
// Under any of the agent's own lines the person can write what it should
// have done instead: one line, kept by return, which kelve's model makes a
// line of (it needs the key, asked for there), shown under it once kept.
// The sandbox's editor, with its offers after a pause, takes the place of
// that one line when the two are merged.

import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { changed, post } from '../api/client'
import type { LineView, PersonaView, SessionLine, SessionView } from '../api/types'
import { Clock, mountWorkshop, player, workshopSpeed, type Player, type Step, type VerbName } from '../art'
import { hrefOf, type PageProps } from '../routes'
import { NOT_A_LOGIN } from '../ui/kit'
import { useScreenKeys } from '../ui/keys'
import { NeedsKey } from '../ui/NeedsKey'
import { dotLook } from '../ui/Sprite'
import { useLoad } from '../useLoad'
import { clock, count, day, originHref } from './rooms'
import '../styles/rooms.css'

/** The agent's own lines: what it should have done instead can be said under each. */
const ITS_OWN = ['read', 'search', 'edit', 'run', 'hand', 'ask', 'plan', 'think', 'say']

/** The lines shown with only the reminders: each, and what the agent did next. */
function remindersOnly(lines: SessionLine[]): number[] {
  const keep: number[] = []
  lines.forEach((l, j) => {
    if (l.kind !== 'kelve') return
    keep.push(j)
    for (let n = j + 1; n < lines.length && n <= j + 3 && lines[n].kind !== 'kelve'; n++) {
      keep.push(n)
      if (lines[n].kind !== 'think' && lines[n].kind !== 'you') break
    }
  })
  return keep
}

/** The session as the picture plays it: a step a line. */
function stepsOf(lines: SessionLine[]): Step[] {
  let shelf = 0
  let slot = 0
  return lines.map((l, j): Step => {
    switch (l.kind) {
      case 'kelve': {
        const next = lines.slice(j + 1).find((x) => ITS_OWN.includes(x.kind))
        return { do: 'kelve', ...(next ? { then: { next: next.kind as VerbName, way: 'careful' as const } } : {}) }
      }
      case 'read':
        return { do: 'read', i: 2 + (shelf++ % 5) }
      case 'edit':
        return { do: 'edit', slot: slot++ % 3 }
      case 'run':
        return { do: 'run', lamps: l.failed ? 'ggr' : 'ggg' }
      case 'say':
        return { do: 'say', n: l.text.length > 110 ? 3 : l.text.length > 45 ? 2 : 1 }
      default:
        return { do: l.kind as VerbName }
    }
  })
}

/** Which line the address asks for: `?line=7`. */
function lineAsked(): number | null {
  const n = Number(new URLSearchParams(location.hash.split('?')[1] ?? '').get('line'))
  return Number.isInteger(n) && n > 0 ? n : null
}

export function Session({ params, example }: PageProps) {
  const id = params.session
  const loaded = useLoad<SessionView>(`/api/sessions/${encodeURIComponent(id)}`, ['persona'])
  const persona = useLoad<PersonaView>('/api/persona', ['persona']).data
  const s = loaded.data
  // The log's page, as the room's own is: the session is in it.
  return (
    <section aria-label="Log">
      {s ? <Frame s={s} persona={persona} example={example} /> : <article className="ide ses" aria-label="A session" aria-busy="true" />}
    </section>
  )
}

function Frame({ s, persona, example }: { s: SessionView; persona?: PersonaView; example?: boolean }) {
  const lines = s.lines
  const name = persona?.name ?? 'Dot'
  const [open, setOpen] = useState<Set<number>>(() => new Set(lineAsked() ? [lineAsked()! - 1] : []))
  const [only, setOnly] = useState(false)
  const [at, setAt] = useState(() => (lineAsked() ?? 1) - 1)
  const [playing, setPlaying] = useState(false)
  const [held, setHeld] = useState(false)
  const [tap, setTap] = useState(false)
  const ended = useRef(false)
  const file = useRef<HTMLDivElement>(null)
  const frame = useRef<HTMLElement>(null)
  const canvas = useRef<HTMLCanvasElement>(null)
  const play = useRef<{ p: Player; clock: Clock } | null>(null)
  const shown = useMemo(() => (only ? remindersOnly(lines) : lines.map((_, j) => j)), [only, lines])
  const shownRef = useRef(shown)
  shownRef.current = shown
  const reminders = lines.filter((l) => l.kind === 'kelve').length
  const look = dotLook(persona?.look)
  const lookKey = JSON.stringify(persona?.look ?? null)

  // The picture: where it happened, played a step a line, on a clock of its own, so pausing holds it mid-step.
  const script = JSON.stringify(lines.map((l) => [l.kind, l.failed, l.text.length]))
  useEffect(() => {
    const cv = canvas.current
    if (!cv) return
    const own = new Clock()
    const hour = new Date(s.started).getHours()
    const ws = mountWorkshop(cv, { skin: 'desk', look, clock: own, late: hour >= 18 || hour < 7 })
    const p = player(ws, { steps: stepsOf(lines), init: { 'you.x': 143, cam: 139 } }, {
      step: (i) => {
        setAt(i)
        if (p.playing) file.current?.querySelector(`[data-n="${i + 1}"]`)?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
      },
      rest: (_i, done) => {
        if (done) ended.current = true
        setPlaying(false)
      },
      next: (i) => shownRef.current.find((j) => j > i) ?? lines.length,
    })
    play.current = { p, clock: own }
    p.show(Math.max(0, Math.min(lines.length - 1, at)))
    return () => {
      p.kill()
      ws.dispose()
      own.stop()
      play.current = null
    }
    // Made again only when the session or Dot's look changes.
  }, [script, lookKey])

  /** The one control: it plays, and it pauses, holding everything where it is. */
  const toggle = () => {
    const pl = play.current
    if (!pl || !lines.length) return
    if (pl.clock.still) {
      const next = shown.find((j) => j > at)
      pl.p.show(next == null ? shown[0] : next)
      return
    }
    if (playing && !held) {
      workshopSpeed(pl.clock, 0)
      setHeld(true)
    } else if (playing) {
      workshopSpeed(pl.clock, 1)
      setHeld(false)
    } else {
      workshopSpeed(pl.clock, 1)
      setHeld(false)
      setPlaying(true)
      pl.p.play(ended.current || !shown.includes(at) ? shown[0] : at)
      ended.current = false
    }
  }
  /** Plays on from a line. */
  const from = (j: number) => {
    const pl = play.current
    if (!pl) return
    workshopSpeed(pl.clock, 1)
    setHeld(false)
    ended.current = false
    if (pl.clock.still) pl.p.show(j)
    else {
      setPlaying(true)
      pl.p.play(j)
    }
  }
  const fold = (j: number, to: boolean) => {
    const next = new Set(open)
    if (to) next.add(j)
    else next.delete(j)
    setOpen(next)
  }
  const onPic = () => {
    toggle()
    setTap(true)
    window.setTimeout(() => setTap(false), 1400)
  }

  // The frame runs from where it starts to the foot of the window.
  useLayoutEffect(() => {
    const fit = () => {
      const top = frame.current ? frame.current.getBoundingClientRect().top + window.scrollY : 64
      frame.current?.style.setProperty('--ide-top', `${Math.round(top)}px`)
    }
    fit()
    window.addEventListener('resize', fit)
    return () => window.removeEventListener('resize', fit)
  }, [])

  // The line the address asked for, in view.
  useEffect(() => {
    const n = lineAsked()
    if (n) file.current?.querySelector(`[data-n="${n}"]`)?.scrollIntoView({ block: 'center' })
  }, [])

  useScreenKeys((k) => {
    const a = document.activeElement as HTMLElement | null
    if (k.writing) {
      if (k.key === 'esc') {
        a?.blur()
        return true
      }
      return false
    }
    const on = a?.dataset.n ? Number(a.dataset.n) - 1 : -1
    if (k.key === '↵' && on >= 0) return from(on), true
    if (k.key === '→' && on >= 0) return fold(on, true), true
    if (k.key === '←' && on >= 0) return fold(on, false), true
    if (k.event.key === ' ' && !(a && a.matches('button, a'))) return toggle(), true
    return false
  })

  const going = playing && !held
  let lastTime = ''
  let prev = -1
  return (
    <article className="ide ses" aria-label={s.title} ref={frame}>
      <div className="ibar">
        <span className="crumb">
          <a className="ar" href={hrefOf('log', example)}>
            Log
          </a>
          <i className="sl">/</i>
          <span>{day(s.started)}</span>
        </span>
        <span className="tabs">
          <span className="tab cur">{s.title}</span>
          <span className="tab note">
            {clock(s.started)}, {count(s.minutes, 'minute')}
            {reminders ? `, ${count(reminders, 'reminder')}` : ''}
          </span>
        </span>
        <span className="gap" />
        {reminders > 0 && (
          <button type="button" className="tgl" aria-pressed={only} onClick={() => setOnly(!only)}>
            Only the reminders
          </button>
        )}
      </div>
      <div className="ibody">
        <section className="fcol">
          <div className="edh">
            <div className={`fl${going ? ' playing' : ''}`} ref={file}>
              {shown.map((j) => {
                const l = lines[j]
                const t = l.at ? clock(l.at) : ''
                const time = t !== lastTime ? t : ''
                lastTime = t
                const gap = only && prev >= 0 && j !== prev + 1
                prev = j
                return (
                  <div key={l.n} className="ln-wrap">
                    {gap && (
                      <div className="gapr" aria-hidden="true">
                        ⋯
                      </div>
                    )}
                    <Line l={l} at={j === at} open={open.has(j)} time={time} onPlay={() => from(j)} onFold={() => fold(j, !open.has(j))} />
                    {open.has(j) && <Back l={l} sessionId={s.id} name={name} example={example} done={() => fold(j, false)} />}
                    {!open.has(j) &&
                      l.instead.map((x) => (
                        <Instead key={x.id} x={x} onOpen={() => fold(j, true)} />
                      ))}
                  </div>
                )
              })}
            </div>
          </div>
          <div className="wfoot">
            <span>{s.whole ? '' : 'Only what kelve saw of it.'}</span>
            <span className="gap" />
            <span>
              Ln {Math.min(at + 1, lines.length)} of {lines.length}
            </span>
          </div>
        </section>
        <aside className="side">
          <div className={`pslot${going ? ' going' : ''}${tap ? ' tap' : ''}`}>
            <div className="art-room real ses-pic" onClick={onPic}>
              <canvas ref={canvas} className="art-px" role="img" aria-label="Where the session happened" />
              <button
                type="button"
                className="pp"
                aria-label={going ? 'Pause' : 'Play'}
                aria-pressed={going}
                onClick={(e) => {
                  e.stopPropagation()
                  onPic()
                }}
              >
                <i />
              </button>
            </div>
          </div>
          <div className="brief">
            <p className="lq">
              <b>You</b>“{s.asked}”
            </p>
            <p className="b2">
              {s.agent}
              {reminders ? `, with ${name} on` : ''}
            </p>
          </div>
        </aside>
      </div>
    </article>
  )
}

/** A file's path, its folders quieter than its name. */
function Path({ p }: { p: string }) {
  const i = p.lastIndexOf('/')
  return (
    <span className="t-file">
      {i >= 0 && <span className="dir">{p.slice(0, i + 1)}</span>}
      {p.slice(i + 1)}
    </span>
  )
}

/** A line's words, coloured as a flow's are. */
function Words({ l }: { l: SessionLine }) {
  if (l.kind === 'you')
    return (
      <>
        <span className="t-you">you:</span> <span className="t-yous">{l.text}</span>
      </>
    )
  if (l.kind === 'kelve')
    return (
      <>
        <span className="t-kelve">kelve:</span> <span className="t-said">{l.text}</span>
      </>
    )
  const sp = l.text.indexOf(' ')
  const verb = sp < 0 ? l.text : l.text.slice(0, sp)
  const rest = sp < 0 ? '' : l.text.slice(sp + 1)
  return (
    <>
      <span className={`t-v t-v-${l.kind}`}>{verb}</span>{' '}
      {l.kind === 'read' || l.kind === 'edit' ? <Path p={rest} /> : <span className={l.kind === 'think' ? 't-th' : 't-stage'}>{rest}</span>}
      {l.failed && <span className="t-bad">{'   '}failed</span>}
    </>
  )
}

function Line({ l, at, open, time, onPlay, onFold }: { l: SessionLine; at: boolean; open: boolean; time: string; onPlay: () => void; onFold: () => void }) {
  const opens = l.kind !== 'you' || !!l.back
  return (
    <div
      className={`ln can k-${l.kind}${at ? ' at' : ''}${open ? ' open' : ''}`}
      data-n={l.n}
      tabIndex={0}
      role="button"
      aria-label={`Line ${l.n}: ${l.text}`}
      onClick={(e) => {
        if (String(window.getSelection()) !== '') return
        if ((e.target as HTMLElement).closest('.fx')) onFold()
        else onPlay()
      }}
    >
      <span className="no">{l.n}</span>
      <i className="mk" />
      <div className="c">
        <Words l={l} />
      </div>
      <span className="tm">{time}</span>
      {opens ? (
        <button type="button" className="fx" tabIndex={-1} aria-expanded={open} aria-label="What came back">
          <span className="chev">›</span>
        </button>
      ) : (
        <span className="fx" />
      )}
    </div>
  )
}

/** What came back, folded under a line; under the agent's own, what it should have done instead. */
function Back({ l, sessionId, name, example, done }: { l: SessionLine; sessionId: string; name: string; example?: boolean; done: () => void }) {
  const r = l.reminder
  return (
    <div className="raw">
      {r && (
        <>
          <p className="rm">
            {r.when}.
            {r.character && (
              <>
                {' '}
                Who {name} is.{' '}
                <a className="where" href={hrefOf('quarters', example)}>
                  Quarters
                </a>
              </>
            )}
          </p>
          {r.lines.map((x) => (
            <div key={x.id} className="r-line">
              <p className="rm">
                {originHref(x, example) ? (
                  <a className="where" href={originHref(x, example)!}>
                    {x.place}
                  </a>
                ) : (
                  x.place
                )}
              </p>
              {x.said.length > 0 && (
                <div className="codeb yours">
                  {x.said.map((w, i) => (
                    <div key={i} className="cl">
                      {w}
                    </div>
                  ))}
                </div>
              )}
            </div>
          ))}
        </>
      )}
      {l.back && <BackText l={l} />}
      {ITS_OWN.includes(l.kind) && <InsteadField l={l} sessionId={sessionId} done={done} />}
    </div>
  )
}

function BackText({ l }: { l: SessionLine }) {
  const text = l.back ?? ''
  if (l.kind === 'say' || l.kind === 'think' || l.kind === 'you' || l.kind === 'plan' || l.kind === 'hand') return <p className="said">{text}</p>
  return (
    <pre>
      {text.split('\n').map((x, i) => {
        const cls = l.kind === 'run' && i === 0 ? 'cmd' : l.kind === 'edit' && x.startsWith('+ ') ? 'add' : l.kind === 'edit' && x.startsWith('- ') ? 'del' : l.failed && i > 0 ? 'badl' : ''
        return (
          <span key={i} className={cls}>
            {x}
            {cls === 'add' || cls === 'del' ? '' : '\n'}
          </span>
        )
      })}
    </pre>
  )
}

/** What the person wrote instead, kept under the agent's line, and the line kelve made of it. */
function Instead({ x, onOpen }: { x: LineView; onOpen: () => void }) {
  return (
    <button type="button" className="ln inst" onClick={onOpen}>
      <span className="no" />
      <i className="mk" />
      <span className="c">
        <span className="t-cm">instead: </span>
        {x.said[0] ?? ''}
        <span className="i-line">{x.sentence}</span>
      </span>
      <span className="tm" />
      <span className="fx" />
    </button>
  )
}

/**
 * One line: what it should have done instead. Return keeps it. With no key,
 * kelve asks for one here, and what was written waits for it: once it's
 * given, kelve keeps it, and the session shows it.
 */
function InsteadField({ l, sessionId, done }: { l: SessionLine; sessionId: string; done: () => void }) {
  const [v, setV] = useState('')
  const [asked, setAsked] = useState(false)
  const [busy, setBusy] = useState(false)
  /** What was written while there was no key, waiting for kelve to keep it now there is one. */
  const [waiting, setWaiting] = useState<string | null>(null)
  const [said, setSaid] = useState<string>()
  // The session is asked for again until it shows what waited, kept; or for half a minute.
  useEffect(() => {
    if (waiting === null) return
    if (l.instead.some((x) => x.said.includes(waiting))) return done()
    let tries = 0
    const again = window.setInterval(() => {
      if (++tries > 30) {
        window.clearInterval(again)
        done()
      } else changed('persona')
    }, 1000)
    return () => window.clearInterval(again)
  }, [waiting, l])
  const keep = async () => {
    const wrote = v.trim()
    if (!wrote || busy) return
    setBusy(true)
    setSaid(undefined)
    try {
      await post<LineView>(`/api/sessions/${encodeURIComponent(sessionId)}/instead`, { line: l.n, wrote })
      setV('')
      changed('persona')
      done()
    } catch (e) {
      if ((e as { status?: number }).status === 428) setAsked(true)
      else setSaid((e as Error).message)
    } finally {
      setBusy(false)
    }
  }
  return (
    <>
      <div className="instw">
        <span className="lbl">instead</span>
        <input
          {...NOT_A_LOGIN}
          type="text"
          className="i-field"
          aria-label="What it should have done instead"
          placeholder="ask you: which account?"
          spellCheck={false}
          value={v}
          onChange={(e) => setV(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault()
              void keep()
            }
          }}
        />
      </div>
      {(busy || waiting !== null) && (
        <p className="rm" aria-live="polite">
          <i className="lit" />
          Keeping it
        </p>
      )}
      {said && (
        <p className="rm" role="alert">
          {said}
        </p>
      )}
      {asked && (
        <NeedsKey
          what="Keeping what it should have done"
          kept={() => {
            setAsked(false)
            setWaiting(v.trim())
          }}
        />
      )}
    </>
  )
}
