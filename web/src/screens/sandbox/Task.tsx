// A task: a file, written and run, in the frame (Frame.tsx).
//
// Run plays the flow from the top, in a fresh world, every time, and writes
// what happened beside the file (Output.tsx). The gutter marks each line
// that ran, the line the run is on, and the line it stopped on. When
// something happens that the flow has nothing for, the run stops there and
// a block is offered in the file, faint: the `when …:` for what happened,
// holding what Standard Co.'s agent would do. Tab keeps it; typing writes over
// its steps; Run without either leaves it to the standard way. A run that
// reaches its end lists the task's other what-ifs. Nothing is right or
// wrong, and nothing is counted.
//
// As the person writes, the gutter marks the lines they've changed from the
// file the task opened with. Once a run has ended, Try it has kelve learn
// from their flow on the person's key, the lines it keeps each noted in the
// gutter beside the part of the flow it came from, then run their agent on
// a situation like it, without kelve and with it (or their model in
// kelve's own agent), said in a line as it goes.
//
// A task that teaches the language opens on Standard Co.'s flow, with its
// lessons over the file, one at a time (Guide.tsx); the next comes as the
// last is done, by what's written or by a run.

import { Key } from '../../ui/Key'
import { useEffect, useMemo, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent } from 'react'
import type { AreaView, LessonView, RunView, TaskView, TryView } from '../../api/types'
import { Editor, lineHTML, type Caret } from '../../editor/editor'
import { lex, namesOf, readLine, type Names } from '../../editor/lex'
import { Loading } from '../../Loader'
import { hrefOf } from '../../routes'
import { Alone } from './Alone'
import { Beside } from './Beside'
import { onChange } from '../../api/client'
import type { LineView } from '../../api/types'
import { Loader } from '../../Loader'
import { changed as askChanged, exampleState, frameNow, isFailing, keep, keptFor, learntFrom, needsKey, nextAfter, offer as askOffer, onFailing, run as askRun, save, setFrame, takeLine, task as loadTask, tried, tryIt, type Kept } from './data'
import { NeedsKey, useHasKey } from '../../ui/NeedsKey'
import { Frame } from './Frame'
import { Guide } from './Guide'
import { FirstMarks } from './Marks'
import { itemsOf, Row, WhatIfs, type Item } from './Output'

/** Whether a file of prompts has an answer to any of them. */
function answers(text: string, names: Names): boolean {
  const raws = text.split('\n')
  return lex(text, names).some((l, i) => l.kind === 'key' && l.tokens.some((x) => x.kind === 'said' && raws[i].slice(x.start, x.end).trim()))
}

/** Whether a flow says anything yet: a step, a block or a thought. */
export function hasSteps(text: string, names: Names): boolean {
  return lex(text, names).some((l) => l.kind === 'step' || l.kind === 'head' || l.kind === 'thought')
}

const still = () => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches
const touch = () => typeof matchMedia === 'function' && matchMedia('(hover: none)').matches

export function TaskPage({ id, beside, areas, example }: { id: string; beside: boolean; areas: AreaView[]; example?: boolean }) {
  const [t, setT] = useState<TaskView>()
  const [error, setError] = useState<string>()
  const [as] = useState(() => (example ? new URLSearchParams(location.hash.split('?')[1] ?? '').get('as') : null))
  const [opening, setOpening] = useState<{ ran: boolean } | null>(null)
  // Dot's own flow, made theirs: from then on it's a file like any other.
  const [mine, setMine] = useState(false)
  useEffect(() => {
    let live = true
    loadTask(id, example)
      .then(async (v) => {
        // The example opens on the state its address names.
        const state = example ? await exampleState(id, as) : null
        if (!live) return
        if (state) keep(v.id, { ...keptFor(v), flow: state.flow, shown: state.shown })
        else keptFor(v)
        setOpening({ ran: !!state?.ran })
        setT(v)
      })
      .catch((e: Error) => live && setError(e.message))
    return () => {
      live = false
    }
  }, [id, example, as])
  if (error) return <Loading error={error} />
  if (!t || !opening) return <Loading />
  const area = areas.find((a) => a.id === t.area.id)
  if (!area && !t.keys) return <Loading error="There’s no such task. Choose one from the sandbox’s areas." />
  if (t.alone && !t.flow && !mine) return <Alone t={t} areas={areas} example={example} mine={() => setMine(true)} />
  if (beside && t.standard && area) return <Beside t={t} areas={areas} area={area} example={example} />
  return <File t={t} areas={areas} area={area} example={example} runAtOnce={opening.ran} />
}

/**
 * What the last run left in the output, and how far it's been written out;
 * and which rows have what came back folded: those the run before showed
 * too, until they're opened.
 */
type Out = { r: RunView; whatif: string | null; items: Item[]; shown: number; rested: boolean; shift: { after: number; added: number } | null; folded: Set<number> }

function File({ t, areas, area, example, runAtOnce }: { t: TaskView; areas: AreaView[]; area?: AreaView; example?: boolean; runAtOnce: boolean }) {
  const names = useMemo(() => namesOf(t), [t])
  const kept = useRef<Kept>(keptFor(t))
  const host = useRef<HTMLDivElement>(null)
  const root = useRef<HTMLDivElement>(null)
  const ed = useRef<Editor | null>(null)
  const [steps, setSteps] = useState(() => hasSteps(kept.current.flow, names))
  const [out, setOut] = useState<Out | null>(null)
  const [going, setGoing] = useState(false)
  const [ghost, setGhost] = useState(false)
  const [marked, setMarked] = useState(false)
  const [caret, setCaret] = useState<Caret | null>(null)
  const [fold, setFold] = useState(() => frameNow().fold)
  const [legendOpen, setLegendOpen] = useState(false)
  const [answered, setAnswered] = useState(() => answers(kept.current.flow, names))
  const [failed, setFailed] = useState<string | null>(null)
  const [learnt, setLearnt] = useState<Learning | null>(null)
  // How many of the task's lessons are done, and the lines changed from the file it opened with.
  const [shown, setShown] = useState(kept.current.shown)
  const [changed, setChanged] = useState<number[]>([])
  const guided = t.lessons.length > 0
  const hasKey = useRef<boolean | undefined>(undefined)
  hasKey.current = useHasKey()
  // A flow that couldn't be kept says so, in one line, while it's tried again.
  const [unsaved, setUnsaved] = useState(isFailing)
  useEffect(() => onFailing(setUnsaved), [])
  // What the run in progress, the offered block and the lessons need between renders.
  const live = useRef({ running: false, token: 0, fast: false, timer: 0, pend: null as string | null, quiet: 0, last: { whatif: null as string | null, keys: [] as string[] }, asking: 0, asked: 0 })
  const keys = t.keys

  // ---------------------------------------------------------------- the lessons, and what's changed

  /** The lessons done, as kelve counts them: they only ever move on. */
  const lessonsDone = (done: number) => {
    if (done <= kept.current.shown) return
    keep(t.id, { shown: done })
    setShown(done)
    if (!example) setFrame({ lessons: { ...frameNow().lessons, [t.id]: done } })
  }

  /** The lines changed from the file the task opened with, and the lessons it has done: a moment after it changes. */
  const askNow = () => {
    window.clearTimeout(live.current.asking)
    if (keys) return
    const my = ++live.current.asked
    const k = kept.current
    askChanged(t.id, { flow: k.flow, met: k.met, ended: k.ended }, example).then(
      (r) => {
        if (my !== live.current.asked) return
        setChanged(r.changed)
        lessonsDone(r.lessons)
      },
      () => {},
    )
  }
  const askSoon = () => {
    window.clearTimeout(live.current.asking)
    live.current.asking = window.setTimeout(askNow, 450)
  }

  /** A lesson's lines into the file, where it says. */
  const putIn = (l: LessonView) => {
    if (l.put) ed.current?.place(l.put.lines, l.put)
  }

  // ---------------------------------------------------------------- the editor

  useEffect(() => {
    if (!host.current) return
    const e = new Editor(host.current, {
      value: kept.current.flow,
      label: `${t.title}: the file`,
      rows: keys ? 9 : 12,
      lex: (text) => lex(text, names),
      suggest: keys
        ? undefined
        : async (text, n, before) => {
            const r = await askOffer(t.id, { flow: text, line: n + 1, before }, example)
            return r.offer
          },
      // A file with nothing written in it shows what a first line looks like at once; after that, offers wait for a pause.
      pause: (text, empty) => (!empty ? 700 : hasSteps(text, names) ? 2000 : 0),
      eager: (text) => !keys && !hasSteps(text, names),
      run: () => void goRef.current(live.current.last.whatif),
      ghost: (what) => {
        setGhost(false)
        if (what === 'kept' || what === 'typed') live.current.pend = null
      },
      change: (text) => {
        // A run ended with the flow as it was: changed, it hasn't.
        keep(t.id, { flow: text, ended: false })
        save(t.id, text, example)
        setSteps(hasSteps(text, names))
        if (keys) {
          const any = answers(text, names)
          keep(t.id, { done: any })
          setAnswered(any)
          return
        }
        askSoon()
        if (live.current.quiet > 0) live.current.quiet--
        else setMarked(false)
      },
      where: (c) => setCaret(c),
    })
    ed.current = e
    setGhost(false)
    const chosen = takeLine(t.id)
    if (chosen !== null) e.line(chosen)
    else if (!touch()) e.focus('end')
    if (runAtOnce) void goRef.current(null)
    else askNow()
    return () => {
      live.current.token++
      window.clearTimeout(live.current.timer)
      window.clearTimeout(live.current.asking)
      e.dispose()
      ed.current = null
    }
    // The editor is made once for the task; what it calls reads the latest through refs.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [t.id])

  // ---------------------------------------------------------------- running it

  const go = async (whatif: string | null) => {
    const e = ed.current
    if (!e || keys) return
    if (live.current.running) {
      live.current.fast = true
      return
    }
    live.current.running = true
    // A block offered and not taken is left to the standard way.
    if (e.offered()) {
      live.current.quiet++
      e.drop()
    }
    const k = kept.current
    if (live.current.pend) {
      if (!k.left.includes(live.current.pend)) keep(t.id, { left: [...k.left, live.current.pend] })
      live.current.pend = null
    }
    let r: RunView
    try {
      r = await askRun(t.id, { flow: e.value, whatif, left: k.left }, example)
    } catch (err) {
      live.current.running = false
      setOut(null)
      setFailed((err as Error).message)
      return
    }
    setFailed(null)
    const items = itemsOf(r)
    const last = live.current.last
    let same = 0
    if (last.whatif === whatif) while (same < items.length && last.keys[same] === items[same].key) same++
    live.current.last = { whatif, keys: items.map((i) => i.key) }
    const my = ++live.current.token
    live.current.fast = still()
    window.clearTimeout(live.current.timer)
    setGoing(true)
    setMarked(true)
    setOut({ r, whatif, items, shown: same, rested: false, shift: null, folded: new Set(Array.from({ length: same }, (_, i) => i)) })
    if (frameNow().fold.out) foldPane('out', false)
    const tick = (i: number) => {
      if (my !== live.current.token) return
      if (live.current.fast || i >= items.length) {
        live.current.timer = 0
        setOut((o) => (o ? { ...o, shown: items.length } : o))
        rest(r, whatif)
        return
      }
      setOut((o) => (o ? { ...o, shown: i + 1 } : o))
      live.current.timer = window.setTimeout(() => tick(i + 1), items[i].wait)
    }
    tick(same)
  }

  const rest = (r: RunView, whatif: string | null) => {
    const e = ed.current
    live.current.running = false
    setGoing(false)
    if (!e) return
    const stop = r.run.stop
    if (stop) {
      live.current.pend = stop.happening
      const before = e.value.split('\n').length
      live.current.quiet++
      e.offer(stop.after - 1, stop.head, stop.body)
      setGhost(true)
      setOut((o) => (o ? { ...o, rested: true, shift: { after: stop.after - 1, added: e.value.split('\n').length - before } } : o))
    } else setOut((o) => (o ? { ...o, rested: true } : o))
    if (whatif === null) {
      const ended = r.run.done && !stop
      keep(t.id, { met: r.run.met, ended, ...(ended ? { done: true } : {}) })
      lessonsDone(r.lessons)
      if (ended) {
        setChanged(r.changed)
        learnNow(r.changed.length > 0)
      } else askSoon()
    }
    e.reveal(e.caret().n)
  }
  // ---------------------------------------------------------------- what kelve learns

  /** Once a run ends, when they've changed the flow: Try it, when they ask. */
  const learnNow = (any: boolean) => {
    if (example || !any) return setLearnt(null)
    setLearnt((was) => (was?.state === 'shown' ? was : { state: 'ready' }))
  }
  /** Try it, as they ask: with no key, asks for one here first, without asking kelve. */
  const tryNow = () => (hasKey.current === false ? setLearnt({ state: 'key' }) : learnFrom())
  /** Try it: learns from their flow, then shows the lines that came from this task and how the pair goes. */
  const learnFrom = () => {
    setLearnt({ state: 'learning' })
    tryIt(t.id).then(
      (v) => follow(v.id),
      (e: Error) => setLearnt(needsKey(e) ? { state: 'key' } : { state: 'failed', said: e.message }),
    )
  }
  /** Follows a try: its lines once learnt, and the pair, in a line, as it goes. */
  const follow = (id: string) => {
    let shown = false
    const tick = () =>
      tried(id).then(
        (v) => {
          if (v.learnt && !shown) {
            shown = true
            void showLearnt(v.learnt.lines.map((l) => l.from))
          }
          setPair(pairSaid(v))
          if (v.state !== 'done' && v.state !== 'failed') window.setTimeout(tick, 1000)
        },
        (e: Error) => setPair(e.message),
      )
    void tick()
  }
  const [pair, setPair] = useState<string | null>(null)
  const showLearnt = (kept?: number[][]) =>
    learntFrom(t.id).then(
      (lines) => setLearnt((was) => ({ state: 'shown', lines, kept: kept ?? (was?.state === 'shown' ? was.kept : []) })),
      (e: Error) => setLearnt({ state: 'failed', said: e.message }),
    )
  // Learning that waited for a key, done since: the lines it made.
  const learning = useRef(learnt)
  learning.current = learnt
  useEffect(() => onChange(['persona'], () => learning.current && learning.current.state !== 'learning' && learning.current.state !== 'ready' && void showLearnt()), [])
  const goRef = useRef(go)
  goRef.current = go

  // The gutter: each line that ran, the line it's on, and where it stopped.
  useEffect(() => {
    const e = ed.current
    if (!e) return
    if (!out || !marked) return e.mark({})
    const move = (n: number) => (out.shift && n > out.shift.after ? n + out.shift.added : n)
    const ran = new Set<number>()
    let at: number | null = null
    for (const it of out.items.slice(0, out.shown)) {
      if (it.line === null) continue
      ran.add(move(it.line))
      at = move(it.line)
    }
    const stopLine = out.rested && out.r.run.stop?.line ? out.r.run.stop.line - 1 : null
    e.mark({ ran, at: out.rested ? null : at, stop: stopLine })
    if (!out.rested && at !== null) e.reveal(at)
  }, [out, marked])
  // The lines changed from the file it opened with, in the gutter; once kelve has learnt, in a task that teaches, a note on each part it kept.
  useEffect(() => {
    const lines = new Set(changed.map((n) => n - 1))
    const heads = new Set<number>()
    if (learnt?.state === 'shown') for (const k of learnt.kept) if (k.length) heads.add(Math.min(...k) - 1)
    ed.current?.parts({ lines, heads, note: guided ? 'kelve learns from this' : '' })
  }, [changed, learnt, guided])
  // The output follows what's written, as a terminal does; on a phone, the page is left where it is.
  useEffect(() => {
    const pane = root.current?.querySelector<HTMLElement>('.pb.out')
    if (!out || !pane || matchMedia('(max-width: 760px)').matches) return
    const follow = () => pane.scrollTo({ top: pane.scrollHeight })
    follow()
    // Again once the type is in, which can make what's written taller.
    void document.fonts?.ready.then(follow)
  }, [out, learnt])

  // ---------------------------------------------------------------- the page's keys

  useEffect(() => {
    const on = (ev: KeyboardEvent) => {
      const e = ed.current
      if (!e || ev.defaultPrevented) return
      if ((ev.metaKey || ev.ctrlKey) && ev.key === 'Enter') {
        ev.preventDefault()
        void go(live.current.last.whatif)
        return
      }
      const inEd = document.activeElement === e.ta
      if (inEd || ev.metaKey || ev.ctrlKey || ev.altKey) return
      const el = document.activeElement
      const onControl = !!el?.closest('a, button, input, textarea, select')
      // Escape while a run is written out writes the rest at once; otherwise the ship takes it back to the areas.
      if (ev.key === 'Escape' && live.current.running) {
        live.current.fast = true
        ev.preventDefault()
        return
      }
      if (live.current.running && ev.key === 'Enter' && !onControl) {
        live.current.fast = true
        ev.preventDefault()
        return
      }
      // Writing anywhere goes to the file.
      if (ev.key.length === 1 && ev.key !== ' ' && !onControl) e.focus()
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  })

  // ---------------------------------------------------------------- the legend puts things in the file

  const put = (kind: 'verb' | 'form' | 'file' | 'who' | 'key', v: string) => {
    const e = ed.current
    if (!e) return
    const c = e.caret()
    const line = e.value.split('\n')[c.n] ?? ''
    const bare = !line.trim()
    const before = line.slice(0, c.col)
    if (kind === 'key') {
      const n = e.value.split('\n').findIndex((l) => l.trim().toLowerCase().startsWith(`${v.toLowerCase()}:`))
      if (n >= 0) return e.line(n)
      e.focus('end')
      return e.insert(`${v}: `, true)
    }
    if (kind === 'verb') return e.insert(v === 'say' || v === 'think' ? `${v}: ` : `${v} `, true)
    if (kind === 'form') return e.insert(v, true)
    if (kind === 'file') {
      const m = /^\s*(read|edit)\s*$/.exec(before)
      return bare ? e.insert(`read ${v}`, true) : e.insert(m?.[1] === 'edit' ? `${v}: ` : v, false)
    }
    const helper = t.people.find((p) => p.name === v)?.helper
    const m = /^\s*(ask|hand)\s*$/.exec(before)
    return bare ? e.insert(`${helper ? 'hand' : 'ask'} ${v}: `, true) : e.insert(m ? `${v}: ` : v, false)
  }

  // ---------------------------------------------------------------- the panes beside the file

  const foldPane = (id: 'lg' | 'out', on: boolean) => {
    const next = { ...frameNow().fold, [id]: on }
    setFold(next)
    setFrame({ fold: next })
  }
  const ibody = () => root.current?.querySelector<HTMLElement>('.ibody') ?? null
  const drag = (h: HTMLElement, move: (ev: PointerEvent) => void, ev: ReactPointerEvent) => {
    ev.preventDefault()
    h.setPointerCapture(ev.pointerId)
    h.classList.add('on')
    const up = () => {
      h.classList.remove('on')
      h.removeEventListener('pointermove', move)
      h.removeEventListener('pointerup', up)
      h.removeEventListener('pointercancel', up)
    }
    h.addEventListener('pointermove', move)
    h.addEventListener('pointerup', up)
    h.addEventListener('pointercancel', up)
  }
  const dragSide = (ev: ReactPointerEvent<HTMLDivElement>) =>
    drag(ev.currentTarget, (m) => {
      const ib = ibody()
      if (!ib) return
      const b = ib.getBoundingClientRect()
      const w = Math.round(Math.max(280, Math.min(b.width * 0.62, b.right - m.clientX)))
      ib.style.setProperty('--sidew', `${w}px`)
      setFrame({ side: w })
    }, ev)
  const [lgh, setLgh] = useState(() => frameNow().lgh)
  const dragSplit = (ev: ReactPointerEvent<HTMLDivElement>) => {
    const side = ev.currentTarget.parentElement
    drag(ev.currentTarget, (m) => {
      if (!side) return
      const b = side.getBoundingClientRect()
      const h = Math.round(Math.max(72, Math.min(b.height - 110, m.clientY - b.top)))
      setLgh(h)
      setFrame({ lgh: h })
    }, ev)
  }

  // In a task that teaches, what's next once its lessons are done.
  const ctlNext = area && out?.rested && !going && kept.current.done && shown >= t.lessons.length ? nextAfter(areas, area, t.id) : null
  const ended = out?.rested ? out.r : null
  const reached = !!ended && ended.run.done && !ended.run.stop
  const legend = <Legend t={t} names={names} put={put} />
  const side = (
    <>
      <div className="vsplit" role="separator" aria-orientation="vertical" onPointerDown={dragSide} onDoubleClick={() => { ibody()?.style.removeProperty('--sidew'); setFrame({ side: null }) }} />
      <aside className={`side${out ? ' ran' : ''}${fold.lg ? ' nolg' : ''}`}>
        <div className={`pane lgp${fold.lg ? ' folded' : ''}`} style={lgh && !keys ? ({ flex: `0 0 ${lgh}px` } as CSSProperties) : undefined}>
          <h2>
            <button type="button" className="ph" aria-expanded={!fold.lg} onClick={() => foldPane('lg', !fold.lg)}>
              <span className="chev">›</span>
              {t.title}
            </button>
          </h2>
          <div className="pb lg">{legend}</div>
        </div>
        {!keys && (
          <>
            <div className="hsplit" role="separator" aria-orientation="horizontal" onPointerDown={dragSplit} />
            <div className={`pane outp${fold.out ? ' folded' : ''}`} style={lgh ? { flex: '1 1 0' } : undefined}>
              <h2>
                <button type="button" className="ph" aria-expanded={!fold.out} onClick={() => foldPane('out', !fold.out)}>
                  <span className="chev">›</span>
                  Output
                </button>
              </h2>
              <div className="pb out" aria-live="polite">
                {failed && <p className="oh">{failed}</p>}
                {out && (
                  <>
                    {out.whatif && (
                      <p className="oh">
                        <b>What if: {t.whatifs.find((w) => w.id === out.whatif)?.title}</b>
                      </p>
                    )}
                    {out.items.slice(0, out.shown).map((it, i) => (
                      <Row
                        key={i}
                        item={it}
                        names={names}
                        go={(n) => ed.current?.line(n)}
                        open={!out.folded.has(i)}
                        fold={() =>
                          setOut((o) => {
                            if (!o) return o
                            const folded = new Set(o.folded)
                            if (!folded.delete(i)) folded.add(i)
                            return { ...o, folded }
                          })
                        }
                      />
                    ))}
                    {ended && !ended.run.stop && !ended.run.done && ended.run.steps > 0 && (
                      <p className="oend">
                        Ended without a <code>say</code>.
                      </p>
                    )}
                    {reached && !out.whatif && <Learnt changed={changed.length} guided={guided} learning={learnt} start={tryNow} again={learnFrom} pair={pair} />}
                    {ended && !ended.run.stop && ended.run.steps > 0 && <WhatIfs whatifs={ended.whatifs} now={out.whatif} run={(w) => void go(w)} />}
                  </>
                )}
              </div>
              {ctlNext && (
                <p className="octl">
                  <a href={hrefOf(`sim/${ctlNext.id}`, example)}>Next: {ctlNext.title}</a>
                </p>
              )}
            </div>
          </>
        )}
      </aside>
    </>
  )
  return (
    <div className="app-frame" ref={root} style={{ display: 'contents' }}>
      <Frame
        t={t}
        areas={areas}
        tab="file"
        steps={steps}
        example={example}
        run={keys ? undefined : { going, onRun: () => void go(live.current.last.whatif) }}
        side={side}
        legend={{ open: legendOpen, toggle: () => setLegendOpen(!legendOpen) }}
      >
        <section className="fcol" aria-label="The file">
          {guided && <Guide lessons={t.lessons} at={shown} names={names} put={putIn} run={() => void go(live.current.last.whatif)} going={going} />}
          <div className="edh" ref={host} />
          <div className="wfoot">
            {ghost && (
              <>
                <button type="button" onMouseDown={(e) => e.preventDefault()} onClick={() => ed.current?.keep()}>
                  Keep it<Key k="tab" />
                </button>
                <button type="button" className="q" onMouseDown={(e) => e.preventDefault()} onClick={() => ed.current?.drop()}>
                  Take it out<Key k="esc" />
                </button>
              </>
            )}
            {unsaved && (
              <span className="unsaved" role="status">
                Not saved yet. Trying again.
              </span>
            )}
            <span className="gap" />
            {(keys ? answered : steps) && !going && (
              <button
                type="button"
                className="q"
                onClick={() => {
                  live.current.quiet++
                  ed.current?.replace(t.start)
                  keep(t.id, { left: [], met: [], shown: 0 })
                  setShown(0)
                  if (!example && guided) setFrame({ lessons: { ...frameNow().lessons, [t.id]: 0 } })
                }}
              >
                Clear
              </button>
            )}
            {caret && <span className="pos">Ln {caret.n + 1}, Col {caret.col + 1}</span>}
          </div>
        </section>
      </Frame>
      {!keys && !example && !guided && <FirstMarks root={root} name={t.name} />}
    </div>
  )
}

/** Learning from their flow: Try it to ask for, under way, waiting on a key, its lines, or why it couldn't. */
type Learning = { state: 'ready' } | { state: 'learning' } | { state: 'key' } | { state: 'shown'; lines: LineView[]; kept: number[][] } | { state: 'failed'; said: string }

/** How a try's pair is going, in a line: nothing says which run is better. */
function pairSaid(v: TryView): string {
  const said = v.said ? ` ${v.said}` : ''
  if (v.state === 'failed') return v.said ?? 'This try stopped. Try it again.'
  if (v.state === 'done') {
    const yours = v.with?.lines.filter((l) => l.theirs !== null).length ?? 0
    return `${v.agent}: ${v.without?.lines.length ?? 0} steps without kelve, ${v.with?.lines.length ?? 0} with it, ${yours} as your flow does them.${said}`
  }
  if (v.state === 'running') return `Running ${v.agent} without kelve and with it.${said}`
  if (v.state === 'writing') return 'Writing a new situation of the same kind.'
  return ''
}

/**
 * Under a run that ended: what kelve learns from the flow, on the person's
 * key, the lines their agent is given; nothing while it's the file the task
 * opened with. In a task that teaches, one more sentence: how those reach
 * their real agent.
 */
function Learnt({ changed, guided, learning, start, again, pair }: { changed: number; guided: boolean; learning: Learning | null; start: () => void; again: () => void; pair: string | null }) {
  const lines = learning?.state === 'shown' ? learning.lines : null
  return (
    <div className="learnt">
      <h3>What kelve learns</h3>
      {!changed && <p className="said">Nothing yet: it’s the flow the task started with.</p>}
      {lines && lines.length > 0 &&
        lines.map((l) => (
          <p key={l.id} className="tr">
            <b>{l.trait}</b>
            <span>{l.sentence}</span>
          </p>
        ))}
      {lines && !lines.length && changed > 0 && <p className="said">Nothing new.</p>}
      {learning?.state === 'ready' && changed > 0 && (
        <p className="said">
          <button type="button" className="try" onClick={start}>
            Try it
          </button>
        </p>
      )}
      {learning?.state === 'learning' && <Loader size="small" label="Learning" />}
      {learning?.state === 'key' && <NeedsKey what="Try it" kept={again} />}
      {learning?.state === 'failed' && <p className="said">{learning.said}</p>}
      {pair && <p className="said pair">{pair}</p>}
      {guided && changed > 0 && <p className="how">kelve gives what it learns to your real coding agent: as each session starts, and again at the moment each line applies.</p>}
    </div>
  )
}

/** The brief, and the legend: what the agent has. Names, and one example of each thing that can be written. No sentences. */
function Legend({ t, names, put }: { t: TaskView; names: Names; put: (kind: 'verb' | 'form' | 'file' | 'who' | 'key', v: string) => void }) {
  const [open, setOpen] = useState<Record<string, boolean>>({})
  const hold = (e: { preventDefault: () => void }) => e.preventDefault()
  const ex = (raw: string, kind: 'verb' | 'form' | 'key', v: string) => (
    <button key={`${kind}${v}`} type="button" className="ins ex" onMouseDown={hold} onClick={() => put(kind, v)} dangerouslySetInnerHTML={{ __html: lineHTML(raw, readLine(raw, names)) }} />
  )
  // An example, and what it does in a few words.
  const means = (raw: string, kind: 'verb' | 'form', v: string, said: string) => (
    <div key={`${kind}${v}`} className="lx">
      {ex(raw, kind, v)}
      <span>{said}</span>
    </div>
  )
  return (
    <>
      <div className="brief">
        <p>{t.brief}</p>
        {!t.keys && (
          <p className="lq">
            <b>{t.who}</b>“{t.ask}”
          </p>
        )}
      </div>
      {t.keys ? (
        <div className="lgs">{t.prompts.map((p) => ex(`${p.prompt}: ${p.answer}`, 'key', p.prompt))}</div>
      ) : (
        <>
          <div className="lgs">
            <h3>People</h3>
            {t.people.map((p) => (
              <p key={p.name} className="lp">
                <button type="button" className="ins t-who" onMouseDown={hold} onClick={() => put('who', p.name)}>
                  {p.name}
                </button>
                <span>{p.about}</span>
              </p>
            ))}
          </div>
          <div className="lgs">
            <h3>Files</h3>
            {t.files.map((f) => (
              <div key={f.name} className="lf">
                <button type="button" className="fx" aria-expanded={!!open[f.name]} aria-label={`Show ${f.name}`} onMouseDown={hold} onClick={() => setOpen({ ...open, [f.name]: !open[f.name] })}>
                  <span className="chev">›</span>
                </button>
                <button type="button" className="ins fn" onMouseDown={hold} onClick={() => put('file', f.name)}>
                  {f.name}
                </button>
                {open[f.name] && (
                  <div className="fv">
                    {f.lines.map((l, i) => (
                      <div key={i}>
                        <span>{i + 1}</span>
                        {l}
                      </div>
                    ))}
                  </div>
                )}
              </div>
            ))}
          </div>
          <div className="lgs">
            <h3>Tools</h3>
            {t.tools.map((x) => means(x.example, 'verb', x.verb, x.means))}
          </div>
          <div className="lgs">
            <h3>Forms</h3>
            {t.forms.map((f) => means(f.example, 'form', f.put, f.means))}
          </div>
        </>
      )}
      <a className="docs" href="https://github.com/kelve-ai/kelve/blob/main/docs/flows.md" target="_blank" rel="noopener">
        Docs
      </a>
    </>
  )
}
