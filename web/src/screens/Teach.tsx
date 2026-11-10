// The one-question loop (boards LoopHandOver, LoopGoDeeper, PartHintsAsk).
// When your agent hands work over, kelve opens on one question about how it
// went about it: what it did, in its own words, leading to its lines; the
// question, in italics, kelve's and never saved; and the agent's draft of
// your answer, faint. Tab takes the draft, typing writes your own, ↵ ends it,
// and Skip, beside those keys with a key of its own, lets the question go.
// Esc never does: it closes the code when that's open, and otherwise goes
// home, keeping the question. A line that starts with `?` asks your agent, and what
// it finds lands faint under it, the same way (ui/Research.tsx). The answer settles into the right skill as a part, the
// agent's heading over your words, and its check starts by itself. Then one
// quiet offer, One more? ↵, the next question most worth teaching, from any
// pile. Going deeper in a skill is the same page, its pile a question at a
// time. Never a list, and never a count. The header steps aside: one quiet
// way back, Home, Esc, in the corner.

import { type CSSProperties, Fragment, type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { Extension } from '@codemirror/state'
import { post } from '../api/client'
import type { AnsweredView, DebriefChangeView, PartAskView, QuestionPage, QuestionView } from '../api/types'
import { exampleChange } from '../example/debriefs'
import { answeredIn, exampleDeeper, exampleHandOver, exampleNext, exampleQuestionChange, type ExampleAnswer, type ExampleLoop } from '../example/teach'
import { hrefOf } from '../routes'
import { useLoad } from '../useLoad'
import { heldKey, keyOf, SKIP } from '../ui/keys'
import { useToast } from '../ui/kit'
import { neverChecked, statusOf, statusSaid } from '../ui/partWords'
import { type Marking, MarkingContext, Prose } from '../ui/markdown'
import { Looks, type ResearchAt, useResearch } from '../ui/Research'
import { Writer, type WriterHandle } from '../ui/Writer'
import { Grip, usePaneWidths } from '../reader/widths'
import { FirstRunInto, FirstRunJobs, FirstRunWork, useIsFirstRun } from './FirstRun'
import { type Hot, hotKey, Viewer, type Zoom } from './Viewer'
import '../styles/teach.css'

/** The page's `as`, in the example. */
const asOf = () => new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')

/** A code link's target, as the viewer marks it: `src/a.rs:4-9`. */
function hotOf(target: string): Hot | null {
  const m = /^(.+):(\d+)(?:-(\d+))?$/.exec(target)
  if (!m) return null
  return { path: m[1], from: Number(m[2]), to: Number(m[3] ?? m[2]) }
}

/** A time, as the line above the question says it: "14:40". */
const clock = (iso: string) => new Date(iso).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })

/** A day, as a line says it: "today", "yesterday", "on Tuesday", "on 3 November". */
function dayOf(iso: string): string {
  const d = new Date(iso)
  const days = Math.round((new Date(new Date().toDateString()).getTime() - new Date(d.toDateString()).getTime()) / 86_400_000)
  if (days <= 0) return 'today'
  if (days === 1) return 'yesterday'
  if (days < 7) return `on ${d.toLocaleDateString('en-GB', { weekday: 'long' })}`
  return `on ${d.toLocaleDateString('en-GB', { day: 'numeric', month: 'long' })}`
}

/** A day's work, as a line says it: "today’s", "yesterday’s", "Tuesday’s". */
const daysWork = (iso: string) => `${dayOf(iso).replace(/^on /, '')}’s`

/** Where a question came from, after its pile's name, going deeper. */
function fromLine(q: QuestionView): ReactNode {
  if (q.recurs > 1) return <>from a choice I make often: in {q.recurs} past tasks.</>
  if (q.from === 'corrected') return <>from what you corrected{q.project ? <> in <b>{q.project}</b></> : null} {dayOf(q.at)}.</>
  return <>from {daysWork(q.at)} work on <b>{q.work}</b>.</>
}

/** A line with `code` in it, as an agent may write its question: the code as code, never its backticks. */
function Coded({ text }: { text: string }) {
  const bits = text.split('`')
  if (bits.length % 2 === 0) return <>{text}</>
  return <>{bits.map((b, i) => (i % 2 ? <code key={i}>{b}</code> : <Fragment key={i}>{b}</Fragment>))}</>
}

/** Where one more came from, beside its pile's name. */
function pileLine(q: QuestionView): string {
  if (q.recurs > 1) return `A choice I make often: in ${q.recurs} past tasks.`
  if (q.from === 'corrected') return `From what you corrected${q.project ? ` in ${q.project}` : ''} ${dayOf(q.at)}.`
  const d = daysWork(q.at)
  return `From ${d.charAt(0)}${d.slice(1)} work on ${q.work}.`
}

/** How a part's check stands, in a line under it: its dot, and the words the skills page uses too. */
function checkLine(p: AnsweredView): { dot: string; words: string } {
  const status = statusOf(p)
  // Not checked, and can't be yet: why, or that it starts once its one question is answered.
  if (status.dot === 'unchecked' && (p.held || p.ask)) return { dot: 'unchecked', words: p.held ?? 'Its check starts once you’ve answered.' }
  return { dot: status.dot, words: statusSaid(status) }
}

/** Skip, beside the answer's keys: the question is let go, by a click or its own key, which typing never is. */
function Skip({ onSkip }: { onSkip: () => void }) {
  return (
    <button type="button" className="qp-skip" aria-keyshortcuts="Alt+S" onMouseDown={(e) => e.preventDefault()} onClick={onSkip}>
      Skip<kbd aria-hidden="true">{heldKey('s')}</kbd>
    </button>
  )
}

/**
 * Where you answer: writing in the page, with the agent's draft faint under
 * the caret until you write. Tab takes the draft, typing writes over it, ↵
 * ends it, and Skip lets the question go. Esc goes home, and the question
 * stays. ↵ on a line that starts with `?` asks your agent instead, and what
 * it finds lands faint on the line under it: Tab takes that, typing writes
 * over it, and Esc lets it go.
 */
function Answer({ draft, coming, label, busy, start, at, example, onEnd, onSkip, onEscape, size = 'big' }: {
  draft: string | null
  /** With no draft yet: the agent is drafting it now, or it waits for one. */
  coming?: 'drafting' | 'waiting'
  label: string
  busy: boolean
  /** In the example: the answer as it's drawn. */
  start?: ExampleAnswer | null
  /** Where research a `?` line asks is kept. */
  at: ResearchAt
  example?: boolean
  onEnd: (text: string, taken: boolean) => void
  /** Skip: the question is let go. */
  onSkip: () => void
  /** Esc, in the answer: home, and the question stays. */
  onEscape: () => void
  size?: 'big' | 'part'
}) {
  const [text, setText] = useState(start?.text ?? '')
  const [taken, setTaken] = useState(start?.taken ?? false)
  const research = useResearch(at, example, start?.looks)
  const writer = useRef<WriterHandle>(null)
  const [ready, setReady] = useState(false)
  // Where each research shows in the editor, as it places them.
  const [slots, setSlots] = useState<Record<number, HTMLElement>>({})
  const parts = useRef<typeof import('../ui/writerParts') | null>(null)
  const onAsk = (q: string) => research.ask(q, writer.current?.value() ?? text)
  const onLooks = (v: NonNullable<ReturnType<WriterHandle['view']>>) => {
    const found = parts.current?.lookSlots(v) ?? {}
    setSlots((was) => (Object.keys(found).length === Object.keys(was).length && Object.entries(found).every(([k, el]) => was[Number(k)] === el) ? was : found))
  }
  const latest = useRef({ draft, text, taken, busy, onEnd, onEscape, onSkip, onAsk, onForget: research.forget, onLooks })
  latest.current = { draft, text, taken, busy, onEnd, onEscape, onSkip, onAsk, onForget: research.forget, onLooks }
  // The keys, asked before the editor's own: given once, reading what's latest.
  // They come with the editor, which is fetched as it's first needed.
  const [keys, setKeys] = useState<Extension | null>(null)
  useEffect(() => {
    let on = true
    void import('../ui/writerParts').then((m) => {
      if (!on) return
      parts.current = m
      setKeys(m.answerKeys(() => latest.current, () => setTaken(true)))
    })
    return () => {
      on = false
    }
  }, [])
  // The research, as it comes, placed under the lines that ask it.
  const looks = research.looks
  useEffect(() => {
    const v = writer.current?.view()
    if (!v || !parts.current) return
    parts.current.showLooks(v, looks.map((r) => ({ id: r.id, question: r.question, found: r.found })), start?.took)
  }, [looks, ready, start?.took])
  // Skip at the end of what's written is the editor's own: its click rises to here.
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const el = box.current
    const on = () => latest.current.onSkip()
    el?.addEventListener(SKIP, on)
    return () => el?.removeEventListener(SKIP, on)
  }, [])
  const empty = !text
  const ink = empty ? '' : taken && text === draft ? ' taken' : ' mine'
  return (
    <div ref={box} className={`qp-a ${size}${ink}${busy ? ' busy' : ''}${empty && (draft || coming) ? ' drafted' : ''}`}>
      <div className="qp-in">
        {empty && draft && (
          <div className="qp-draft">
            <div className="qp-dt" aria-hidden="true"><Prose text={draft} /></div>
            <span className="qp-ks"><kbd aria-hidden="true">Tab</kbd><Skip onSkip={onSkip} /></span>
          </div>
        )}
        {/* Before the draft is here, the answer line says so; you can write your own straight away. */}
        {empty && !draft && coming && (
          <p className={`qp-coming ${coming}`} role="status">{coming === 'drafting' ? 'Your agent is drafting an answer.' : 'Waiting for your agent to draft an answer.'}</p>
        )}
        {/* With nothing drafted and nothing written, Skip has a quiet line of its own. */}
        {empty && !draft && <p className="qp-ks alone"><Skip onSkip={onSkip} /></p>}
        {keys && <Writer
          ref={writer}
          value={start?.text ?? ''}
          placeholder={draft || coming ? '' : 'Write your own.'}
          label={label}
          autoFocus
          extensions={keys}
          onLayout={() => setReady(true)}
          onChange={(t) => {
            setText(t)
            if (!t) setTaken(false)
          }}
        />}
        <Looks slots={slots} looks={looks} onDrawn={() => {
          const v = writer.current?.view()
          if (v) parts.current?.sizeLooks(v)
        }} />
      </div>
    </div>
  )
}

/** One question under a part (board PartHintsAsk): kelve's question, and the agent's draft once it's there. */
function UnderPart({ ask, busy, start, example, onEnd, onSkip, onEscape }: {
  ask: PartAskView
  busy: boolean
  start?: ExampleAnswer | null
  example?: boolean
  onEnd: (text: string) => void
  onSkip: () => void
  onEscape: () => void
}) {
  return (
    <div className="qp-qa">
      <p className="qp-uq">{ask.question}</p>
      <Answer key={ask.draft ? 'drafted' : 'coming'} size="part" draft={ask.draft} coming={ask.drafting ? 'drafting' : 'waiting'} label={ask.question} busy={busy} start={start} at={{ part: ask.id }} example={example} onEnd={(t) => onEnd(t)} onSkip={onSkip} onEscape={onEscape} />
    </div>
  )
}

/** A part the answer became: its file, the agent's heading in its ink, your words, and how its check stands. */
function Part({ part, taken, settling, example, under }: {
  part: AnsweredView
  taken: boolean
  settling: boolean
  example?: boolean
  /** Its one question, as it stands now: the agent's draft comes in as it's written. */
  under?: (ask: PartAskView) => ReactNode
}) {
  // Its check, as it goes: what the jobs session says, as it says it.
  const live = useLoad<AnsweredView>(example ? null : `/api/teach/part?skill=${encodeURIComponent(part.skill.name)}&key=${encodeURIComponent(part.key)}`, ['skills', 'asks'])
  const fresh = live.data && live.data.key === part.key && live.data.body.length >= part.body.length ? live.data : null
  const p = fresh ? { ...fresh, held: fresh.held ?? part.held } : part
  const line = checkLine(p)
  return (
    <div className={`qp-part${settling ? ' settling' : ''}`}>
      <p className="qp-fn">{p.file}</p>
      <h2>{p.heading}</h2>
      <div className={`qp-body${taken ? ' ag' : ''}`}><Prose text={p.body} /></div>
      {p.ask && under?.(p.ask)}
      {/* How you work is never checked: no state, only that your agent has it. */}
      {!(p.ask && under) && (neverChecked(p.skill.name) ? (
        <p className="qp-st" role="status"><span>Your agent has it from now on. How you work isn’t checked.</span></p>
      ) : (
        <p className="qp-st" role="status">
          <i className={`sd ${line.dot}`} aria-hidden="true" />
          <span>{line.words}</span>
        </p>
      ))}
    </div>
  )
}

/** A question asked this visit, and the part its answer became. */
type Entry = { q: QuestionView; part: AnsweredView | null; taken: boolean }

/** Going deeper in a skill: its pile, a question at a time. */
export function Teach({ skill, example }: { skill: string; example?: boolean }) {
  return <Loop deeper={skill} example={example} />
}

/** The question at a hand-over, by the debrief of the work. */
export function Question({ id, example }: { id: string; example?: boolean }) {
  return <Loop debrief={id} example={example} />
}

/** The entries a page starts with, in the example: what `as` draws. */
function drawnEntries(d: ExampleLoop | null): Entry[] {
  if (!d) return []
  const done: Entry[] = d.answered.map((a) => ({ q: a.q, part: a.part, taken: a.taken }))
  const q = d.page.question
  if (d.phase === 'asking' && q && !done.some((e) => e.q.key === q.key)) done.push({ q, part: null, taken: false })
  if (d.more) done.push({ q: d.more, part: null, taken: false })
  return done
}

function Loop({ deeper, debrief, example }: { deeper?: string; debrief?: string; example?: boolean }) {
  const local = !!example
  const path = deeper ? `/api/teach/${encodeURIComponent(deeper)}` : `/api/q/${debrief}`
  const loaded = useLoad<QuestionPage>(local ? null : path, ['debriefs'])
  const drawn = useMemo<ExampleLoop | null>(() => (local ? (deeper ? exampleDeeper(deeper, asOf()) : exampleHandOver(asOf())) : null), [local, deeper])
  const first = drawn?.page ?? loaded.data
  const isFirst = useIsFirstRun(debrief, example)
  const [entries, setEntries] = useState<Entry[]>(() => drawnEntries(drawn))
  const [phase, setPhase] = useState<'asking' | 'more' | 'stopped'>(drawn?.phase ?? 'asking')
  const [next, setNext] = useState<QuestionView | null | undefined>(undefined)
  const [busy, setBusy] = useState(false)
  // Questions skipped before any was answered: One more comes from the rest.
  const [gone, setGone] = useState<QuestionView[]>(() => drawn?.gone ?? [])
  // The part that just settled, for its moment of light.
  const [settled, setSettled] = useState<string | null>(null)
  // How many times One more was taken: going deeper, each next question rises in.
  const [turns, setTurns] = useState(0)
  const [toast, say] = useToast(4200)
  const [hot, setHot] = useState<Hot | null>(null)
  const [zoom, setZoom] = useState<Zoom>('lines')
  const [file, setFile] = useState<string | null>(null)
  const [full, setFull] = useState(false)
  // How wide the code is, as you dragged it: kept in this browser.
  const [widths, setWidth] = usePaneWidths()
  const home = hrefOf('', example)

  // The first question, once it's there: while the agent writes it, the page waits for it.
  useEffect(() => {
    if (local || entries.length || gone.length || !first?.question) return
    setEntries([{ q: first.question, part: null, taken: false }])
  }, [local, first, entries.length, gone.length])

  const current = entries[entries.length - 1] as Entry | undefined
  const asking = phase === 'asking' && !!current && !current.part
  const underPart = current?.part?.ask ?? null

  // A question shown is seen: two weeks unseen, it drops out.
  const asked = asking && current ? current.q : null
  useEffect(() => {
    if (!asked || local) return
    void post('/api/teach/seen', { debrief: asked.debrief, key: asked.key }).catch(() => {})
  }, [asked, local])

  // Once a part has settled, the next question is fetched, so One more is offered only when there is one.
  const offer = phase === 'more' && !underPart
  useEffect(() => {
    if (!offer || next !== undefined) return
    const had = [...gone, ...entries.map((e) => e.q)]
    if (local) {
      setNext(exampleNext(!!deeper, had.map((q) => q.key)))
      return
    }
    const not = had.map((q) => ({ debrief: q.debrief, key: q.key }))
    post<QuestionPage>('/api/teach/next', { skill: deeper ?? null, not })
      .then((p) => setNext(p.question))
      .catch(() => setNext(null))
  }, [offer, next, entries, gone, local, deeper])

  const end = useCallback(async (text: string, taken: boolean) => {
    if (!current || busy) return
    setBusy(true)
    try {
      const part = local
        ? answeredIn(current.q, text, 0, text.trim().split(/\s+/).length >= 6 ? null : { id: 3, question: 'When does it apply? A part that says when, and why, usually changes what your agent does.', draft: null, drafting: true })
        : await post<AnsweredView>('/api/teach/answer', { debrief: current.q.debrief, key: current.q.key, answer: text })
      setEntries((es) => es.map((e, i) => (i === es.length - 1 ? { ...e, part, taken } : e)))
      setSettled(part.key)
      setNext(undefined)
      setPhase('more')
      setHot(null)
    } catch (e) {
      say((e as Error).message)
    } finally {
      setBusy(false)
    }
  }, [current, busy, local, say])

  const settlePart = useCallback(async (how: 'answer' | 'dismiss', text = '') => {
    const part = current?.part
    if (!part?.ask || busy) return
    setBusy(true)
    try {
      const after: AnsweredView = local
        ? { ...part, body: how === 'answer' ? `${part.body}\n\n${text}` : part.body, ask: null, check: 'checking', progress: { done: 0, of: 4 } }
        : await post<AnsweredView>(`/api/teach/part/${how}`, { id: part.ask.id, answer: text })
      setEntries((es) => es.map((e, i) => (i === es.length - 1 ? { ...e, part: after } : e)))
    } catch (e) {
      say((e as Error).message)
    } finally {
      setBusy(false)
    }
  }, [current, busy, local, say])

  // Skip lets the question go (let go twice, it drops out). After an answer,
  // that's stopping; with nothing answered, the next most worth asking is
  // offered. Esc never does this: it goes home, and the question stays.
  const letGo = useCallback(() => {
    if (!current) return
    if (!local) void post('/api/teach/skip', { debrief: current.q.debrief, key: current.q.key }).catch(() => {})
    if (entries.some((e) => e.part)) {
      setEntries((es) => es.filter((e) => e.part))
      setPhase('stopped')
    } else {
      setGone((g) => [...g, ...entries.map((e) => e.q)])
      setEntries([])
      setNext(undefined)
      setTurns((t) => t + 1)
      setPhase('more')
    }
  }, [current, local, entries])

  // The agent stopped before it wrote its question: ask it again.
  const askAgain = useCallback(() => {
    if (local || !debrief || busy) return
    setBusy(true)
    post(`/api/debriefs/${debrief}/again`)
      .then(() => loaded.reload())
      .catch((e) => say((e as Error).message))
      .finally(() => setBusy(false))
  }, [local, debrief, busy, loaded, say])

  const more = useCallback(() => {
    if (!next) return
    setEntries((es) => [...es, { q: next, part: null, taken: false }])
    setNext(undefined)
    setSettled(null)
    setTurns((t) => t + 1)
    setPhase('asking')
  }, [next, deeper])

  // With the code open beside the question, the first Esc closes it and does
  // nothing else, wherever the focus is (WebKit leaves it where it was when a
  // link is clicked): taken before anything else sees it, the answer line,
  // the question and the corner's way home included. Typing in the code's
  // own find box, Esc stays the box's.
  const codeOpen = useRef(false)
  codeOpen.current = !!hot
  useEffect(() => {
    const close = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.metaKey || e.ctrlKey || e.altKey || !codeOpen.current) return
      if (e.target instanceof Element && e.target.closest('#code input, #code textarea, #code select')) return
      e.preventDefault()
      e.stopImmediatePropagation()
      setHot(null)
    }
    window.addEventListener('keydown', close, true)
    return () => window.removeEventListener('keydown', close, true)
  }, [])

  // Skip's own key, S: alone outside where you write, and with Option (Alt
  // elsewhere) while you're writing, when a letter alone is a letter. The
  // question waiting is let go; so is the one under a part.
  const skip = useCallback(() => {
    if (busy) return
    if (asking) letGo()
    else if (underPart) void settlePart('dismiss')
  }, [busy, asking, underPart, letGo, settlePart])
  const canSkip = asking || !!underPart
  useEffect(() => {
    if (!canSkip) return
    const on = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.shiftKey || e.repeat) return
      const { key, held } = keyOf(e)
      if (key !== 's') return
      if (!held && e.target instanceof Element && e.target.closest('input, textarea, select, [contenteditable="true"]')) return
      e.preventDefault()
      skip()
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [canSkip, skip])

  // Esc in the answer goes home, at once, and the question stays (the code,
  // when it's open, has taken the Esc before this, above).
  const goHome = useCallback(() => {
    location.hash = home
  }, [home])

  // The page's own keys, outside where you write: ↵ for one more. Esc is
  // the corner's, home, once the code beside is closed.
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return
      if (e.target instanceof Element && e.target.closest('input, textarea, [contenteditable="true"]')) return
      if (e.key === 'Escape') {
        if (!hot) return
        setHot(null)
        e.preventDefault()
      } else if (e.key === 'Enter' && offer && next) {
        e.preventDefault()
        more()
      } else if (e.key === 'Enter' && !current && first?.stopped && !gone.length) {
        e.preventDefault()
        askAgain()
      } else if (e.key === 'Enter' && !current && first && !first.writing && !(offer && next === undefined)) {
        e.preventDefault()
        location.hash = home
      }
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [hot, offer, next, more, home, current, first, gone, askAgain])

  // Code links open the lines beside.
  const marking = useMemo<Marking>(() => ({
    phrase: (target, words) => {
      const h = hotOf(target)
      if (!h) return words
      const on = !!hot && hotKey(hot) === hotKey(h)
      return (
        <a className={`cl${on ? ' hot' : ''}`} href={`#${target}`} onClick={(e) => {
          e.preventDefault()
          setZoom('lines')
          setFile(null)
          setHot(on ? null : h)
        }}>{words}</a>
      )
    },
    term: (name) => name,
  }), [hot])

  // What the code beside is of: the question the link is in.
  const codeOf = hot ? (entries.find((e) => e.q.context.includes(`(${hot.path}:`)) ?? current ?? null) : null
  const from = codeOf ? `/api/debriefs/${codeOf.q.debrief}` : ''
  const change = useLoad<DebriefChangeView>(!local && codeOf ? `${from}/change` : null, ['debriefs'])
  const whole = local && codeOf ? (exampleQuestionChange(codeOf.q.debrief) ?? exampleChange(String(codeOf.q.debrief))) : change.data

  if (!first) {
    return (
      <div className="qp dt">
        <Shell>{loaded.error ? <p className="qp-error" role="alert">{loaded.error}</p> : <div aria-busy="true" />}</Shell>
      </div>
    )
  }

  // At the hand-over, what you answered stays above the next question; going
  // deeper, each question is a page of its own, and stopping shows what you added.
  const shown = deeper && phase !== 'stopped' && entries.length ? entries.slice(-1) : entries
  const top = shown[0]
  const handOver = !deeper && !!first.work
  // The first run's own question: the work kelve chose for it, where its
  // answer goes, and once it's answered, the jobs step (board LoopFirstRun).
  const firstRun = isFirst && !!debrief
  return (
    <div className={`qp dt${hot ? ' qp-code' : ''}`} style={widths.code ? ({ '--qp-code-w': `${widths.code}px` } as CSSProperties) : undefined}>
      <Shell>
        <MarkingContext.Provider value={marking}>
          {/* The line above: the work handed over, or the pile and where the question came from. */}
          {firstRun && debrief ? (
            <FirstRunWork debrief={debrief} example={example} />
          ) : handOver ? (
            <p className="qp-wk">Your agent handed over <b>{first.work}</b>{first.at ? <> at {clock(first.at)}</> : null}.</p>
          ) : top ? (
            <p className="qp-wk"><b>{top.q.skill.title}</b>, {fromLine(top.q)}</p>
          ) : null}
          {!asking && <h1 className="sr-only">{handOver ? first.work : top ? `${top.q.skill.title}: what you taught` : 'Nothing to ask'}</h1>}
          {first.writing && !entries.length && (
            <p className="qp-wait" role="status"><i className="sd checking" aria-hidden="true" />Your agent is writing its question about this work.</p>
          )}
          {first.stopped && !entries.length && !gone.length && (
            <div className="qp-none">
              <p>Your agent stopped before it wrote its question about this work.</p>
              <p className="qp-more"><button type="button" disabled={busy} onClick={askAgain}><b>Ask it again</b><kbd>↵</kbd></button></p>
            </div>
          )}
          {!first.writing && !first.stopped && !entries.length && !gone.length && (
            <div className="qp-none">
              <p>{handOver ? 'Nothing in this one is worth a question.' : first.pile ? `Nothing waits to be asked in ${first.pile} for now.` : 'Nothing waits to be asked here for now.'}</p>
              <p className="qp-more"><a href={home}><b>Home</b><kbd>↵</kbd></a></p>
            </div>
          )}
          {/* A question skipped, with nothing answered: the next, if there is one, else home. */}
          {!entries.length && gone.length > 0 && next === null && (
            <div className="qp-none arriving">
              <p>Nothing else waits to be asked for now.</p>
              <p className="qp-more"><a href={home}><b>Home</b><kbd>↵</kbd></a></p>
            </div>
          )}
          {shown.map((e, i) => {
            const last = i === shown.length - 1
            const later = i > 0 && !deeper
            return (
              <section key={`${e.q.debrief}:${e.q.key}`} className={`qp-q${later || (deeper && turns > 0) ? ' arriving' : ''}`} aria-label={e.q.question}>
                {later && <p className="qp-pile"><b>{e.q.skill.title}</b><span>{pileLine(e.q)}</span></p>}
                {!later && <div className="qp-ctx"><Prose text={e.q.context} links="marked" /></div>}
                {e.part ? (
                  <>
                    <Part
                      part={e.part}
                      taken={e.taken}
                      settling={settled === e.part.key}
                      example={example}
                      under={last && e.part.ask ? (ask) => <UnderPart ask={ask} busy={busy} start={drawn?.answer} example={example} onEnd={(t) => void settlePart('answer', t)} onSkip={skip} onEscape={goHome} /> : undefined}
                    />
                    {firstRun && debrief && i === 0 && <FirstRunJobs debrief={debrief} example={example} />}
                  </>
                ) : last && phase === 'asking' ? (
                  <>
                    <h1 className="qp-qq"><Coded text={e.q.question} /></h1>
                    <Answer
                      key={`${e.q.debrief}:${e.q.key}`}
                      draft={e.q.draft || null}
                      label={e.q.question}
                      busy={busy}
                      start={drawn?.answer}
                      at={{ debrief: e.q.debrief, key: e.q.key }}
                      example={example}
                      onEnd={(t, taken) => void end(t, taken)}
                      onSkip={skip}
                      // Lines open beside take Esc first; then it's home, and the question stays.
                      onEscape={() => (hot ? setHot(null) : goHome())}
                    />
                    {firstRun && <FirstRunInto question={e.q} />}
                  </>
                ) : null}
              </section>
            )
          })}
          {offer && next && (
            <p className="qp-more arriving"><button type="button" onClick={more}><b>One more?</b><kbd>↵</kbd></button></p>
          )}
        </MarkingContext.Provider>
        {toast}
      </Shell>
      {hot && codeOf && (
        <Viewer
          from={from}
          local={local}
          change={whole ?? undefined}
          item={{ id: codeOf.q.key, title: codeOf.q.question, view: [{ path: hot.path, ranges: [{ from: hot.from, to: hot.to }] }] }}
          hot={hot}
          refs={[]}
          zoom={zoom}
          file={file ?? hot.path}
          full={full}
          drawer={false}
          back={zoom === 'file' ? { label: 'Back to these lines', go: () => setZoom('lines') } : null}
          close={<button type="button" className="vb" aria-keyshortcuts="Escape" onClick={() => setHot(null)}>Close<kbd aria-hidden="true">esc</kbd></button>}
          grip={<Grip width={widths.code} set={(w) => setWidth('code', w)} label="The width of the code" />}
          onZoom={setZoom}
          onFile={(p, line) => {
            setZoom('file')
            setFile(p)
            if (line && !(hot && hot.path === p && line >= hot.from && line <= hot.to)) setHot({ path: p, from: line, to: line })
          }}
          onFull={setFull}
          onDrawer={() => {}}
          onStep={() => {}}
          onHover={() => {}}
          onPin={(h) => setHot(h)}
          onCopy={() => {}}
          copied={false}
        />
      )}
    </div>
  )
}

/** The page: one thing to do, under the corner's one quiet way back (Header's Corner). */
function Shell({ children }: { children: ReactNode }) {
  return (
    <div className="qp-page">
      <div className="qp-col">{children}</div>
    </div>
  )
}
