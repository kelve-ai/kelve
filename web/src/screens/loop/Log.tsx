// The decision log (board LogA) and its questions (board AskA): two
// experiences, never both on one page.
//
// The log: the person's requests as anchors, one line a decision, a dot and a
// sentence; only the decisions worth a look, and the rest folded into "and
// five smaller ones", which ↵ opens. A red dot where its account doesn't
// match what it did; a green one where it followed one of the person's
// rules. Opened, a decision shows its paths not taken, one sentence of why
// (or the mismatch, or the rule it followed), and the line to type in:
// typing corrects it, ↵ on the empty line says it was right. After a
// correction, their words and one grey line on what their agent will now do.
// J, K and the arrows move; Esc closes, then goes home; Q starts the
// questions.
//
// The questions: one at a time, each with its piece of the log; the answer;
// then their words and the grey line, and the next question rising in. L
// opens the log at that decision, and Esc comes straight back; S skips; at
// the end, ↵ goes back to the log where they left it.

import { type ReactNode, useEffect, useMemo, useState } from 'react'
import { post } from '../../api/client'
import type { LogDecision, LogQuestion, LogQuestions, LogView, PersonaView } from '../../api/types'
import { exampleKept, exampleLog, examplePersona, exampleQuestions } from '../../example/persona'
import { count, logPlace, mismatched, questionsSaid, willNow } from '../../loop'
import { useLoad } from '../../useLoad'
import { useScreenKeys } from '../../ui/keys'
import { asOf, Coded, hrefTo, Write } from './Bits'
import '../../styles/persona.css'

/** A line of the log: a decision, or the smaller ones folded. */
type Item = { key: string; d: LogDecision } | { key: string; fold: number; n: number }

/** The person's own rules, for the grey lines: theirs, or the example's. */
function usePersona(example?: boolean): PersonaView | undefined {
  const loaded = useLoad<PersonaView>(example ? null : '/api/persona', ['persona'])
  if (!example) return loaded.data
  const as = asOf()
  const p = examplePersona(null)
  if (as === 'kept' || as === 'back-from-questions' || as === 'q-kept') return { ...p, records: [exampleKept, ...p.records.filter((r) => r.id !== exampleKept.id)] }
  return p
}

/** The decisions worth a look in a request: those that need the person, then those that could have gone either way, three at least where there are. */
function worthALook(ds: LogDecision[], asked: Set<number>): Set<number> {
  const flagged = ds.filter((d) => mismatched(d) || d.fromRecord != null || d.kind === 'against' || asked.has(d.id) || d.call?.words)
  const shown = new Set(flagged.map((d) => d.id))
  for (const d of ds) {
    if (shown.size >= 3) break
    if (d.over.length > 0 && d.kind !== 'check') shown.add(d.id)
  }
  return shown
}

/** The rule a decision followed, in the person's words, if it's theirs to see. */
function followed(persona: PersonaView | undefined, d: LogDecision): string | null {
  if (d.fromRecord == null) return null
  return persona?.records.find((r) => r.id === d.fromRecord)?.rule ?? null
}

/** A decision's dot: red where its account doesn't match, green where it followed a rule. */
const dotOf = (d: LogDecision) => (mismatched(d) ? ' mis' : d.fromRecord != null ? ' rule' : '')

/** The decisions of a request, in order. */
const decisionsOf = (steps: LogView['requests'][number]['steps']) => steps.flatMap((s) => (s.step === 'decision' ? [s as LogDecision] : []))

export function LogScreen({ handover, example }: { handover: number; example?: boolean }) {
  const as = example ? asOf() : null
  const loaded = useLoad<LogView>(example ? null : `/api/log/${handover}`, ['debriefs', 'asks', 'persona'])
  const qs = useLoad<LogQuestions>(example ? null : `/api/log/${handover}/questions`, ['debriefs', 'asks'])
  const persona = usePersona(example)
  const fixture = useMemo(() => (example ? { log: exampleLog(as), questions: exampleQuestions(as) } : null), [example, as])
  const log = fixture ? fixture.log : loaded.data
  const questions = fixture ? fixture.questions : qs.data
  const place = logPlace(handover)
  // What the person did here before the log came back with it.
  const [mine, setMine] = useState<Record<number, LogDecision>>({})
  const [cur, setCur] = useState<string | null>(place.cur ?? (as === 'open' || as === 'kept' || as === 'mismatch' || as === 'rules-open' || as === 'back-from-questions' ? ({ open: 'd901', kept: 'd902', mismatch: 'd903', 'rules-open': 'd907', 'back-from-questions': 'd902' } as Record<string, string>)[as] : null))
  const [open, setOpen] = useState(place.cur ? place.open : ['open', 'kept', 'mismatch', 'rules-open', 'back-from-questions', 'fix'].includes(as ?? ''))
  const [unfolded, setUnfolded] = useState<number[]>(place.unfolded.length ? place.unfolded : as === 'smaller' ? [0] : [])
  const [text, setText] = useState(as === 'fix' ? 'Fine, but take the version from the workspace, with `workspace = true`. Every crate gets its versions from there.' : '')
  const [rewriting, setRewriting] = useState(false)
  const [said, setSaid] = useState<string | null>(null)
  const asking = place.asking

  const asked = useMemo(() => new Set((questions?.questions ?? []).map((q) => q.decision.id)), [questions])
  const requests = useMemo(() => {
    if (!log) return []
    return log.requests.map((r, i) => {
      const ds = decisionsOf(r.steps).map((d) => mine[d.id] ?? d)
      const worth = worthALook(ds, asked)
      if (asking != null) worth.add(asking)
      const shown = ds.filter((d) => worth.has(d.id))
      const rest = ds.filter((d) => !worth.has(d.id))
      const items: Item[] = shown.map((d) => ({ key: `d${d.id}`, d }))
      if (rest.length && unfolded.includes(i)) items.push(...rest.map((d) => ({ key: `d${d.id}`, d })))
      else if (rest.length) items.push({ key: `f${i}`, fold: i, n: rest.length })
      return { said: r.said, items }
    }).filter((r) => r.items.length > 0)
  }, [log, mine, asked, unfolded, asking])
  const flat = requests.flatMap((r) => r.items)
  const at = Math.max(0, flat.findIndex((it) => it.key === cur))
  const here = flat[at]

  // Kept for coming back: from the questions, or home.
  useEffect(() => {
    place.cur = here?.key ?? null
    place.open = open
    place.unfolded = unfolded
  }, [here, open, unfolded, place])
  // Where you are stays in sight.
  useEffect(() => {
    if (!here) return
    document.querySelector(`[data-at="${here.key}"]`)?.scrollIntoView({ block: 'nearest' })
  }, [here?.key])

  const go = (path: string) => {
    location.hash = hrefTo(path, example)
  }
  const waiting = questions?.questions.length ?? log?.questions ?? 0
  const toQuestions = () => {
    if (waiting > 0) go(`log/${handover}/questions`)
  }
  const move = (by: number) => {
    const next = flat[Math.min(flat.length - 1, Math.max(0, at + by))]
    if (!next) return
    setCur(next.key)
    setOpen(false)
    setText('')
    setRewriting(false)
    setSaid(null)
  }
  const unfold = (i: number) => {
    const req = requests.find((r) => r.items.some((it) => 'fold' in it && it.fold === i))
    setUnfolded((u) => [...u, i])
    // The first of the smaller ones takes the fold's place.
    const shownIds = new Set(req?.items.flatMap((it) => ('d' in it ? [it.d.id] : [])) ?? [])
    const first = decisionsOf(log?.requests[i]?.steps ?? []).find((d) => !shownIds.has(d.id))
    if (first) setCur(`d${first.id}`)
  }
  const keep = (d: LogDecision) => setMine((m) => ({ ...m, [d.id]: d }))
  const right = async (d: LogDecision) => {
    setSaid(null)
    if (example) keep({ ...d, call: { right: true, words: null, at: new Date().toISOString() } })
    else {
      try {
        keep(await post<LogDecision>(`/api/log/decisions/${d.id}/right`))
      } catch (e) {
        setSaid((e as Error).message)
        return
      }
    }
    move(1)
  }
  const correct = async (d: LogDecision, words: string) => {
    setSaid(null)
    if (example) keep({ ...d, call: { right: false, words, at: new Date().toISOString() } })
    else {
      try {
        keep(await post<LogDecision>(`/api/log/decisions/${d.id}/correct`, { words }))
      } catch (e) {
        setSaid((e as Error).message)
        return
      }
    }
    setText('')
    setRewriting(false)
    ;(document.activeElement as HTMLElement | null)?.blur()
  }
  const backToQuestion = !!here && 'd' in here && asking === here.d.id && open

  useScreenKeys((k) => {
    if (!here) return k.key === 'esc' ? (go(''), true) : false
    if ((k.key === '↓' || k.key === '↑') && k.writing && !k.empty) return false
    switch (k.key) {
      case 'j':
      case '↓':
        move(1)
        return true
      case 'k':
      case '↑':
        move(-1)
        return true
      case 'q':
        toQuestions()
        return true
      case '↵': {
        if ('fold' in here) {
          unfold(here.fold)
          return true
        }
        if (k.writing) {
          const words = text.trim()
          if (words) void correct(here.d, words)
          else void right(here.d)
          return true
        }
        if (!open) setOpen(true)
        else move(1)
        return true
      }
      case 'esc':
        if (backToQuestion) {
          setOpen(false)
          go(`log/${handover}/questions`)
          return true
        }
        if (open) {
          setOpen(false)
          setText('')
          setRewriting(false)
          ;(document.activeElement as HTMLElement | null)?.blur()
          return true
        }
        place.asking = null
        go('')
        return true
    }
    return false
  })

  if (!log) {
    if (loaded.error) return <div className="s"><p className="s-quiet" role="alert">{loaded.error}</p></div>
    return <div className="s" aria-busy="true" />
  }

  const pick = (it: Item) => {
    if ('fold' in it) {
      setCur(it.key)
      unfold(it.fold)
      return
    }
    if (it.key === here?.key) {
      if (open) setOpen(false)
      else setOpen(true)
      return
    }
    setCur(it.key)
    setOpen(true)
    setText('')
    setRewriting(false)
    setSaid(null)
  }

  return (
    <div className="s">
      <div className="s-top">
        <h1 className="s-h">{log.title}</h1>
        {log.state === 'ready' && waiting > 0 && (
          <button type="button" className="s-ql" aria-keyshortcuts="Q" onClick={toQuestions}>{questionsSaid(waiting)}</button>
        )}
      </div>
      {log.state !== 'ready' || requests.length === 0 ? (
        <p className={log.said ? 's-quiet' : 's-faint'} style={{ marginTop: 56 }} role="status">
          {log.said ?? (log.state === 'reading' ? 'Reading what your agent did.' : 'Your agent made no decisions worth a look here.')}
        </p>
      ) : (
        <div className="s-line">
          {requests.map((r, i) => (
            <Request key={i} said={r.said}>
              {r.items.map((it) => {
                const isCur = it.key === here?.key
                if ('fold' in it) {
                  return (
                    <p key={it.key} data-at={it.key} className={`s-fold${isCur ? ' cur' : ''}`} onClick={() => pick(it)}>
                      and {count(it.n)} smaller {it.n === 1 ? 'one' : 'ones'}{isCur && <span className="s-k" aria-hidden="true">↵</span>}
                    </p>
                  )
                }
                const d = it.d
                const isOpen = isCur && open
                return (
                  <div key={it.key}>
                    <p data-at={it.key} className={`s-d${dotOf(d)}${isCur ? ' cur' : ''}`} aria-expanded={isOpen} onClick={() => pick(it)}>
                      <Coded text={d.chose} />{isCur && !isOpen && <span className="s-k" aria-hidden="true">↵</span>}
                    </p>
                    {isOpen && (
                      <Opened
                        d={d}
                        rule={followed(persona, d)}
                        follow={willNow(persona, d.id)}
                        back={backToQuestion}
                        rewriting={rewriting}
                        onRewrite={() => setRewriting(true)}
                        text={text}
                        setText={setText}
                        said={said}
                      />
                    )}
                  </div>
                )
              })}
            </Request>
          ))}
        </div>
      )}
    </div>
  )
}

function Request({ said, children }: { said: string | null; children: ReactNode }) {
  return (
    <>
      {said && <p className="s-req">“{said}”</p>}
      {children}
    </>
  )
}

/** An opened decision: its paths not taken, one sentence of why, and the line to type in. */
function Opened({ d, rule, follow, back, rewriting, onRewrite, text, setText, said }: {
  d: LogDecision
  rule: string | null
  follow: string
  back: boolean
  rewriting: boolean
  onRewrite: () => void
  text: string
  setText: (t: string) => void
  said: string | null
}) {
  const why = mismatched(d) && d.mismatches.length ? null : rule ? `Your rule: ${rule}` : d.why || null
  const corrected = d.call?.words && !rewriting
  return (
    <div className="s-open">
      {d.over.map((o) => <p key={o} className="s-alt"><Coded text={o} /></p>)}
      {mismatched(d) && d.mismatches.length > 0 && <p className="s-mis"><Coded text={d.mismatches.join(' ')} /></p>}
      {why && <p className="s-why"><Coded text={why} /></p>}
      {back ? (
        <p className="s-why s-faint">Esc, back to the question</p>
      ) : corrected ? (
        <>
          <p className="s-mine" onClick={onRewrite}><Coded text={d.call!.words ?? ''} /></p>
          <p className="s-follow"><Coded text={follow} /></p>
        </>
      ) : (
        <div className="s-in s-wline">
          <Write value={text} onChange={setText} placeholder="What would you have done?" label="What would you have done?" autoFocus />
          {text.trim() && <span className="s-k" aria-hidden="true">↵</span>}
        </div>
      )}
      {said && <p className="s-mis" role="alert">{said}</p>}
    </div>
  )
}

// ---------------------------------------------------------------- the questions

export function QuestionsScreen({ handover, example }: { handover: number; example?: boolean }) {
  const as = example ? asOf() : null
  const loaded = useLoad<LogQuestions>(example ? null : `/api/log/${handover}/questions`, ['debriefs', 'asks'])
  const persona = usePersona(example)
  const shown = useMemo(() => (example ? exampleQuestions(as === 'q-kept' ? null : as) : null), [example, as])
  const data = example ? shown : loaded.data
  const place = logPlace(handover)
  // The questions as they were when the person came: answering one doesn't move the rest.
  const [list, setList] = useState<LogQuestion[] | null>(null)
  useEffect(() => {
    if (!data) return
    setList((l) => (l && l.length > 0 ? [...l, ...data.questions.filter((q) => !l.some((o) => o.decision.id === q.decision.id))] : data.questions))
  }, [data])
  const [at, setAt] = useState(0)
  useEffect(() => {
    if (!list || place.asking == null) return
    const i = list.findIndex((q) => q.decision.id === place.asking)
    if (i >= 0) setAt(i)
    place.asking = null
  }, [list, place])
  const [text, setText] = useState(as === 'q-typed' ? 'No. Workspace, always. One place for versions, so the crates can’t drift apart.' : '')
  const [kept, setKept] = useState<string | null>(as === 'q-kept' ? 'No. Workspace, always. One place for versions, so the crates can’t drift apart.' : null)
  const [said, setSaid] = useState<string | null>(null)
  const q = list?.[at]
  const end = !!list && at >= list.length && !(data?.writing && list.length === 0)

  // Shown is seen: two weeks unseen, a question drops out.
  useEffect(() => {
    if (!q || example) return
    void post('/api/log/questions/seen', { decision: q.decision.id, answer: '' }).catch(() => {})
  }, [q, example])

  const go = (path: string) => {
    location.hash = hrefTo(path, example)
  }
  const next = () => {
    setKept(null)
    setText('')
    setSaid(null)
    setAt((i) => i + 1)
  }
  const answer = async () => {
    if (!q) return
    const words = text.trim()
    if (!words) return
    if (!example) {
      try {
        await post('/api/log/questions/answer', { decision: q.decision.id, answer: words })
      } catch (e) {
        setSaid((e as Error).message)
        return
      }
    }
    setKept(words)
    ;(document.activeElement as HTMLElement | null)?.blur()
  }
  const skip = () => {
    if (!q) return
    if (!example) void post('/api/log/questions/skip', { decision: q.decision.id, answer: '' }).catch(() => {})
    next()
  }
  const inLog = () => {
    if (!q) return
    place.asking = q.decision.id
    place.cur = `d${q.decision.id}`
    place.open = true
    go(`log/${handover}`)
  }

  useScreenKeys((k) => {
    if (end) {
      if (k.key === '↵' || k.key === 'esc') {
        go(`log/${handover}`)
        return true
      }
      return false
    }
    switch (k.key) {
      case '↵':
        if (kept !== null) next()
        else void answer()
        return true
      case 'esc':
        go(`log/${handover}`)
        return true
      case 'l':
        inLog()
        return true
      case 's':
        if (kept === null) skip()
        else next()
        return true
    }
    return false
  })
  // L and S alone, before anything's written: the answer's line is where you'd write, and these aren't its first letters.
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || e.defaultPrevented || text !== '' || kept !== null) return
      if (!(e.target instanceof HTMLTextAreaElement)) return
      if (e.key === 'l') {
        e.preventDefault()
        inLog()
      } else if (e.key === 's') {
        e.preventDefault()
        skip()
      }
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  })

  if (!list) {
    if (loaded.error) return <div className="s"><p className="s-quiet" role="alert">{loaded.error}</p></div>
    return <div className="s" aria-busy="true" />
  }
  if (end) {
    return (
      <div className="s" style={{ paddingTop: 160 }}>
        <h1 className="s-h">No more questions</h1>
        <p style={{ margin: '18px 0 0' }}><a className="s-go s-faint" href={hrefTo(`log/${handover}`, example)}>↵ back to the log</a></p>
      </div>
    )
  }
  if (!q) {
    return (
      <div className="s" style={{ paddingTop: 160 }}>
        <p className="s-faint" role="status">kelve is writing its questions.</p>
      </div>
    )
  }
  const d = q.decision
  const after = list[at + 1]
  return (
    <div className="s" key={d.id}>
      <div className="s-ex" onClick={inLog} title="Open it in the log">
        {q.request && <p className="s-req">“{q.request}”</p>}
        <p className={`s-d${dotOf(d)}`}><Coded text={d.chose} /></p>
        <div className="s-open">
          {d.over.map((o) => <p key={o} className="s-alt"><Coded text={o} /></p>)}
          {mismatched(d) && d.mismatches.length > 0 && <p className="s-mis"><Coded text={d.mismatches.join(' ')} /></p>}
        </div>
      </div>
      <p className="s-q"><Coded text={q.question} /></p>
      {kept !== null ? (
        <>
          <p className="s-said"><Coded text={kept} /></p>
          <p className="s-follow"><Coded text={willNow(persona, d.id)} /></p>
          {after && <p className="s-q s-next rise"><Coded text={after.question} /></p>}
        </>
      ) : (
        <div className="s-wline">
          <Write value={text} onChange={setText} placeholder="Your answer" label={q.question} autoFocus />
          {text.trim() ? <span className="s-k" aria-hidden="true">↵</span> : <button type="button" className="s-add" onMouseDown={(e) => e.preventDefault()} onClick={skip}>Skip<span className="s-k">S</span></button>}
        </div>
      )}
      {said && <p className="s-mis" role="alert">{said}</p>}
    </div>
  )
}
