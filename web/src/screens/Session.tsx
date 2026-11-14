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

import { type CSSProperties, memo, type PointerEvent as ReactPointerEvent, type RefObject, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { changed, post } from '../api/client'
import type { InsteadOffer, LineView, PersonaView, SessionLine, SessionRow, SessionView } from '../api/types'
import { Clock, mountWorkshop, player, workshopSpeed, type Player, type Step, type VerbName } from '../art'
import { hrefOf, type PageProps } from '../routes'
import { useScreenKeys } from '../ui/keys'
import { NeedsKey, useHasKey } from '../ui/NeedsKey'
import { dotLook } from '../ui/Sprite'
import { useLoad } from '../useLoad'
import { called } from '../words'
import { lineHTML } from '../editor/editor'
import { readLine, type Names } from '../editor/lex'
import { frameNow, setFrame } from './sandbox/data'
import { Explorer, sessionTree } from './sandbox/Explorer'
import { FlowField } from './FlowField'
import './sandbox/sandbox.css'
import '../editor/editor.css'
import { clock, count, day, originHref } from './rooms'
import '../styles/rooms.css'

/** A session longer than this, in lines, lays out only the lines near view. */
const LONG = 500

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
        let next: SessionLine | undefined
        for (let k = j + 1; k < lines.length && !next; k++) if (ITS_OWN.includes(lines[k].kind)) next = lines[k]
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
  const loaded = useLoad<SessionView>(`/api/sessions/${encodeURIComponent(id)}`, ['persona', 'log'])
  const sessions = useLoad<SessionRow[]>('/api/sessions', ['log']).data
  const persona = useLoad<PersonaView>('/api/persona', ['persona']).data
  const s = loaded.data
  // The log's page, as the room's own is: the session is in it.
  return (
    <section aria-label="Log">
      {s ? <Frame key={s.id} s={s} sessions={sessions ?? []} persona={persona} example={example} /> : <article className="ide ses" aria-label="A session" aria-busy="true" />}
    </section>
  )
}

function Frame({ s, sessions, persona, example }: { s: SessionView; sessions: SessionRow[]; persona?: PersonaView; example?: boolean }) {
  const lines = s.lines
  const name = called(persona?.name)
  const [open, setOpen] = useState<Set<number>>(() => new Set(lineAsked() ? [lineAsked()! - 1] : []))
  // The explorer of sessions by day, as the sandbox's of tasks: as it was left.
  const [exp, setExp] = useState(() => frameNow().explorer)
  // What was just kept instead, by line, shown at once: the session, fetched again, has it too.
  const [kept, setKept] = useState<Map<number, LineView[]>>(() => new Map())
  const insteadOf = (l: SessionLine): LineView[] => {
    const more = (kept.get(l.n) ?? []).filter((x) => !l.instead.some((y) => y.id === x.id))
    return [...l.instead, ...more]
  }
  const [only, setOnly] = useState(false)
  const [at, setAt] = useState(() => (lineAsked() ?? 1) - 1)
  const [playing, setPlaying] = useState(false)
  const [held, setHeld] = useState(false)
  const [tap, setTap] = useState(false)
  const ended = useRef(false)
  const file = useRef<HTMLDivElement>(null)
  const frame = useRef<HTMLElement>(null)
  const ibody = useRef<HTMLDivElement>(null)
  // The column beside the file is as wide as the sandbox's, and dragged the same.
  const [side, setSide] = useState(() => frameNow().side)
  const dragSide = (ev: ReactPointerEvent<HTMLDivElement>) => {
    const h = ev.currentTarget
    h.setPointerCapture(ev.pointerId)
    h.classList.add('on')
    const move = (m: PointerEvent) => {
      const b = ibody.current?.getBoundingClientRect()
      if (!b) return
      const w = Math.round(Math.max(280, Math.min(b.width * 0.62, b.right - m.clientX)))
      setSide(w)
      setFrame({ side: w })
    }
    const up = () => {
      h.classList.remove('on')
      h.removeEventListener('pointermove', move)
      h.removeEventListener('pointerup', up)
    }
    h.addEventListener('pointermove', move)
    h.addEventListener('pointerup', up)
  }
  const canvas = useRef<HTMLCanvasElement>(null)
  const play = useRef<{ p: Player; clock: Clock } | null>(null)
  const shown = useMemo(() => (only ? remindersOnly(lines) : lines.map((_, j) => j)), [only, lines])
  const shownRef = useRef(shown)
  shownRef.current = shown
  const reminders = lines.filter((l) => l.kind === 'kelve').length
  // How the session's lines are read for colouring: the files it read and edited, and who it asked.
  // The same while its files are, as the session is fetched again with each step it takes: its lines are coloured once.
  const files = useMemo(() => [...new Set(lines.filter((l) => l.kind === 'read' || l.kind === 'edit').map((l) => l.text.slice(5)))].join('\n'), [lines])
  const names = useMemo<Names>(() => ({ files: files ? files.split('\n') : [], people: ['you', 'kelve'], tools: null, keys: false }), [files])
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
  const fold = (j: number, to: boolean) =>
    setOpen((was) => {
      const next = new Set(was)
      if (to) next.add(j)
      else next.delete(j)
      return next
    })
  // What a line does when it's clicked, the same from one render to the next, so a line is drawn again only when it changes.
  const acts = useRef({ from, fold })
  acts.current = { from, fold }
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
        <button
          type="button"
          className="path"
          aria-expanded={exp}
          aria-label={`Log, ${day(s.started)}: show the sessions`}
          onClick={() => {
            setExp(!exp)
            setFrame({ explorer: !exp })
          }}
        >
          <i className="xi" />
          <span>Log</span>
          <i className="sl">/</i>
          <span>{day(s.started)}</span>
        </button>
        <span className="tabs">
          <span className="tab" aria-current="page">
            {s.title}
          </span>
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
      <div className={`ibody${exp ? ' x' : ''}`} ref={ibody} style={side ? ({ '--sidew': `${side}px` } as CSSProperties) : undefined}>
        {exp && <Explorer tree={sessionTree(sessions, s.id, example)} current={s.id} label="Sessions" find="Find a session" />}
        <section className="fcol">
          <div className="edh">
            <div className={`fl${going ? ' playing' : ''}${lines.length > LONG ? ' long' : ''}`} ref={file}>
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
                    <Line l={l} j={j} names={names} at={j === at} open={open.has(j)} time={time} acts={acts} />
                    {open.has(j) && (
                      <Back
                        l={l}
                        sessionId={s.id}
                        name={name}
                        names={names}
                        example={example}
                        done={() => fold(j, false)}
                        kept={(x) => setKept((k) => new Map(k).set(l.n, [...(k.get(l.n) ?? []), x]))}
                      />
                    )}
                    {!open.has(j) &&
                      insteadOf(l).map((x) => (
                        <Instead key={x.id} x={x} names={names} onOpen={() => fold(j, true)} />
                      ))}
                  </div>
                )
              })}
            </div>
          </div>
          <div className="wfoot">
            <span>{s.whole ? '' : 'Only what kelve saw of it.'}</span>
            <span className="gap" />
            <span className="pos">
              Ln {Math.min(at + 1, lines.length)} of {lines.length}
            </span>
          </div>
        </section>
        <div className="vsplit" role="separator" aria-orientation="vertical" onPointerDown={dragSide} onDoubleClick={() => { setSide(null); setFrame({ side: null }) }} />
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
          <div className="pane">
            <h2 className="ph">{s.agent}{reminders ? `, with ${name} on` : ''}</h2>
            <div className="pb brief">
              <p className="lq">
                <b>You</b>“{s.asked}”
              </p>
            </div>
          </div>
        </aside>
      </div>
    </article>
  )
}

/** A line's words, coloured as the editor colours a flow. */
/** Whether a line reads the same: the session fetched again has new ones, mostly the same. */
const same = (a: SessionLine, b: SessionLine) => a === b || (a.n === b.n && a.kind === b.kind && a.text === b.text && a.failed === b.failed && !a.back === !b.back)

/** A line's words, coloured: read again only when the line or the session's names change, not as the picture plays. */
const Words = memo(function Words({ l, names }: { l: SessionLine; names: Names }) {
  if (l.kind === 'you' || l.kind === 'kelve')
    return (
      <>
        <span className={`t-${l.kind}`}>{l.kind}:</span> <span className={l.kind === 'you' ? 't-yous' : 't-said'}>{l.text}</span>
      </>
    )
  return (
    <>
      <span dangerouslySetInnerHTML={{ __html: lineHTML(l.text, readLine(l.text, names)) }} />
      {l.failed && <span className="t-bad">{'   '}failed</span>}
    </>
  )
}, (a, b) => same(a.l, b.l) && a.names === b.names)

type Acts = RefObject<{ from: (j: number) => void; fold: (j: number, to: boolean) => void }>

const Line = memo(function Line({ l, j, names, at, open, time, acts }: { l: SessionLine; j: number; names: Names; at: boolean; open: boolean; time: string; acts: Acts }) {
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
        if ((e.target as HTMLElement).closest('.fx')) acts.current.fold(j, !open)
        else acts.current.from(j)
      }}
    >
      <span className="no">{l.n}</span>
      <i className="mk" />
      <div className="c">
        <Words l={l} names={names} />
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
}, (a, b) => same(a.l, b.l) && a.j === b.j && a.names === b.names && a.at === b.at && a.open === b.open && a.time === b.time && a.acts === b.acts)

/** What came back, folded under a line; under the agent's own, what it should have done instead. */
function Back({ l, sessionId, name, names, example, done, kept }: { l: SessionLine; sessionId: string; name: string; names: Names; example?: boolean; done: () => void; kept: (x: LineView) => void }) {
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
      {ITS_OWN.includes(l.kind) && <InsteadField l={l} sessionId={sessionId} names={names} done={done} kept={kept} />}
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
function Instead({ x, names, onOpen }: { x: LineView; names: Names; onOpen: () => void }) {
  return (
    <button type="button" className="ln inst" onClick={onOpen}>
      <span className="no" />
      <i className="mk" />
      <span className="c">
        <span className="t-cm">instead: </span>
        <span dangerouslySetInnerHTML={{ __html: lineHTML(x.said[0] ?? '', readLine(x.said[0] ?? '', names)) }} />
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
function InsteadField({ l, sessionId, names, done, kept }: { l: SessionLine; sessionId: string; names: Names; done: () => void; kept: (x: LineView) => void }) {
  const hasKey = useHasKey()
  const [v, setV] = useState('')
  const [asked, setAsked] = useState(false)
  const [busy, setBusy] = useState(false)
  const [said, setSaid] = useState<string>()
  const keep = (text = v) => {
    if (!text.trim() || busy) return
    if (hasKey === false) setAsked(true)
    else void send(text)
  }
  const send = async (text: string) => {
    const wrote = text.trim()
    setBusy(true)
    setSaid(undefined)
    try {
      kept(await post<LineView>(`/api/sessions/${encodeURIComponent(sessionId)}/instead`, { line: l.n, wrote }))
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
        <FlowField
          value={v}
          label="What it should have done instead"
          rows={1}
          names={names}
          change={setV}
          enter={keep}
          suggest={async (_text, _n, before) => (await post<InsteadOffer>(`/api/sessions/${encodeURIComponent(sessionId)}/offer`, { before })).offer}
        />
      </div>
      {busy && (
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
            void send(v)
          }}
        />
      )}
    </>
  )
}
