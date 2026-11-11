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
// The questions: one at a time, each with the decision it's about, one line
// and its paths not taken, never the person's message; the answer;
// then their words and the grey line, and the next question rising in. L
// opens the log at that decision, and Esc comes straight back; S skips; at
// the end, ↵ goes back to the log where they left it.

import { useEffect, useMemo, useState } from 'react'
import { post } from '../../api/client'
import type { LogDecision, LogQuestion, LogQuestions, LogView, PersonaView } from '../../api/types'
import { exampleKept, exampleLog, examplePersona, exampleQuestions } from '../../example/persona'
import { count, logPlace, mismatched, questionsSaid, willNow } from '../../loop'
import { useLoad } from '../../useLoad'
import { useScreenKeys } from '../../ui/keys'
import { asOf, Coded, hrefTo, Write } from './Bits'
import '../../styles/persona.css'

/** What the agent did for a decision, a short line each, and whether it failed: from the log's view once it carries it. */
type Did = { what: string; failed: boolean }
/** A decision as the log may carry it: with what the agent did, and the subagent that made it, by its few words. */
type Decision = LogDecision & { did?: Did[]; by?: string | null }
/** A request as the log may carry it: with its message cut short. */
type Request = LogView['requests'][number] & { saidShort?: string | null }

/** A line of the log: a request, a decision, or the smaller ones folded. */
type Item =
  | { key: string; req: number; said: string; faint: number | null; long: boolean }
  | { key: string; d: Decision; sub: boolean; by: string | null }
  | { key: string; fold: number; n: number }

/** How many decisions a request shows before the rest fold. */
const HANDFUL = 4

/** The person's message as plain words: no tags from their agent's harness, no markup, one run of spaces. */
export function plain(text: string): string {
  return text
    .replace(/<([a-z_][\w-]*)\b[^>]*>[\s\S]*?<\/\1>/gi, ' ')
    .replace(/<\/?[a-z_][\w-]*\b[^>]*\/?>/gi, ' ')
    .replace(/`+|\*\*|(^|\s)#+\s/g, '$1')
    .replace(/\s+/g, ' ')
    .trim()
}

/** A message long enough to be cut to two lines. */
const isLong = (said: string) => said.length > 140

/** The person's own rules, for the grey lines: theirs, or the example's. */
function usePersona(example?: boolean): PersonaView | undefined {
  const loaded = useLoad<PersonaView>(example ? null : '/api/persona', ['persona'])
  if (!example) return loaded.data
  const as = asOf()
  const p = examplePersona(null)
  if (as === 'kept' || as === 'back-from-questions' || as === 'q-kept') return { ...p, records: [exampleKept, ...p.records.filter((r) => r.id !== exampleKept.id)] }
  return p
}

/** Why a decision is worth a look, most first: it needs the person, then it could have gone either way. */
function worthOf(d: Decision, asked: Set<number>): number {
  if (mismatched(d)) return 5
  if (d.call?.words) return 4
  if (asked.has(d.id)) return 3
  if (d.fromRecord != null || d.kind === 'against') return 2
  if (d.over.length > 0 && d.kind !== 'check') return 1
  return 0
}

/** The decisions worth a look in a request, a handful at most, those that need the person first. */
function worthALook(ds: Decision[], asked: Set<number>, also: number | null): Set<number> {
  const ranked = ds.map((d) => ({ d, w: d.id === also ? 9 : worthOf(d, asked) })).filter((x) => x.w > 0)
  ranked.sort((x, y) => y.w - x.w)
  return new Set(ranked.slice(0, HANDFUL).map((x) => x.d.id))
}

/** The rule a decision followed, in the person's words, if it's theirs to see. */
function followed(persona: PersonaView | undefined, d: LogDecision): string | null {
  if (d.fromRecord == null) return null
  return persona?.records.find((r) => r.id === d.fromRecord)?.rule ?? null
}

/** A decision's dot: red where its account doesn't match, green where it followed a rule. */
const dotOf = (d: LogDecision) => (mismatched(d) ? ' mis' : d.fromRecord != null ? ' rule' : '')

/** The decisions of a request, in order. */
const decisionsOf = (steps: LogView['requests'][number]['steps']) => steps.flatMap((s) => (s.step === 'decision' ? [s as Decision] : []))

/** A request's lines: its message, then its decisions worth a look, each followed by its subagent's, then the rest folded. */
function linesOf(r: Request, i: number, ds: Decision[], worth: Set<number>, unfolded: boolean): Item[] {
  const said = plain(r.said ?? '')
  const child = (d: Decision) => !!d.by && d.after != null && ds.some((p) => p.number === d.after && p.id !== d.id)
  const top = ds.filter((d) => !child(d))
  const under = (p: Decision) => ds.filter((d) => child(d) && d.after === p.number)
  // A subagent's decision worth a look brings the one that handed it the work.
  for (const d of ds) if (child(d) && worth.has(d.id)) {
    const p = top.find((t) => t.number === d.after)
    if (p) worth.add(p.id)
  }
  const shownTop = top.filter((d) => worth.has(d.id) || unfolded)
  const out: Item[] = []
  const rest = ds.filter((d) => !worth.has(d.id)).length
  if (said) out.push({ key: `r${i}`, req: i, said, faint: shownTop.length === 0 && !unfolded ? ds.length : null, long: isLong(said) })
  if (shownTop.length === 0 && !unfolded) return out
  for (const d of shownTop) {
    out.push({ key: `d${d.id}`, d, sub: false, by: null })
    under(d).filter((c) => worth.has(c.id) || unfolded).forEach((c, j) => out.push({ key: `d${c.id}`, d: c, sub: true, by: j === 0 ? c.by ?? null : null }))
  }
  if (!unfolded && rest > 0) out.push({ key: `f${i}`, fold: i, n: rest })
  return out
}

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
  const [cur, setCur] = useState<string | null>(place.cur ?? (as ? ({ open: 'd901', kept: 'd902', mismatch: 'd903', 'rules-open': 'd907', 'back-from-questions': 'd902', fix: 'd902', sub: 'd915' } as Record<string, string>)[as] ?? null : null))
  const [open, setOpen] = useState(place.cur ? place.open : ['open', 'kept', 'mismatch', 'rules-open', 'back-from-questions', 'fix', 'sub'].includes(as ?? ''))
  const [unfolded, setUnfolded] = useState<number[]>(place.unfolded.length ? place.unfolded : as === 'smaller' ? [0] : [])
  const [whole, setWhole] = useState<number[]>(as === 'pasted-whole' ? [0] : [])
  const [text, setText] = useState(as === 'fix' ? 'Fine, but take the version from the workspace, with `workspace = true`. Every crate gets its versions from there.' : '')
  const [rewriting, setRewriting] = useState(false)
  const [said, setSaid] = useState<string | null>(null)
  const asking = place.asking

  const asked = useMemo(() => new Set((questions?.questions ?? []).map((q) => q.decision.id)), [questions])
  const flat = useMemo(() => {
    if (!log) return []
    return (log.requests as Request[]).flatMap((r, i) => {
      const ds = decisionsOf(r.steps).map((d) => (mine[d.id] as Decision | undefined) ?? d)
      return linesOf(r, i, ds, worthALook(ds, asked, asking), unfolded.includes(i))
    })
  }, [log, mine, asked, unfolded, asking])
  // Only what can be acted on holds the cursor: a decision, a fold, and a message that's folded or cut short.
  const stops = flat.filter((it) => !('req' in it) || it.faint != null || it.long)
  const at = Math.max(0, stops.findIndex((it) => it.key === cur))
  const here = stops[at]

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
    const next = stops[Math.min(stops.length - 1, Math.max(0, at + by))]
    if (!next) return
    setCur(next.key)
    setOpen(false)
    setText('')
    setRewriting(false)
    setSaid(null)
  }
  const unfold = (i: number) => {
    const shown = new Set(flat.flatMap((it) => ('d' in it ? [it.d.id] : [])))
    setUnfolded((u) => [...u, i])
    // The first of the smaller ones takes the fold's place.
    const first = decisionsOf(log?.requests[i]?.steps ?? []).find((d) => !shown.has(d.id))
    if (first) setCur(`d${first.id}`)
  }
  const toggleWhole = (i: number) => setWhole((w) => (w.includes(i) ? w.filter((x) => x !== i) : [...w, i]))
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
        if ('req' in here) {
          if (here.faint != null) unfold(here.req)
          else toggleWhole(here.req)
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
    if ('req' in it) {
      setCur(it.key)
      if (it.faint != null) unfold(it.req)
      return
    }
    if (it.key === here?.key) {
      setOpen((o) => !o)
      return
    }
    setCur(it.key)
    setOpen(true)
    setText('')
    setRewriting(false)
    setSaid(null)
  }
  const decisions = flat.filter((it) => 'd' in it).length

  return (
    <div className="s">
      <div className="s-top">
        <h1 className="s-h">{log.title}</h1>
        {log.state === 'ready' && waiting > 0 && (
          <button type="button" className="s-ql" aria-keyshortcuts="Q" onClick={toQuestions}>{questionsSaid(waiting)}</button>
        )}
      </div>
      {log.state !== 'ready' || flat.length === 0 ? (
        <p className={log.said ? 's-quiet' : 's-faint'} style={{ marginTop: 48 }} role="status">
          {log.said ?? (log.state === 'reading' ? 'Reading what your agent did.' : 'Your agent made no decisions worth a look here.')}
        </p>
      ) : (
        <ol className="lg" aria-label={`What your agent decided: ${decisions} ${decisions === 1 ? 'decision' : 'decisions'} shown`}>
          {flat.map((it, n) => {
            const isCur = it.key === here?.key
            const edge = `${n === 0 ? ' first' : ''}${n === flat.length - 1 ? ' last' : ''}`
            if ('req' in it) {
              const cut = it.long && !whole.includes(it.req)
              return [
                // Room between requests, with the line carried through it.
                n > 0 && <li key={`${it.key}-gap`} className={`lg-gap${it.faint != null && 'req' in flat[n - 1] ? ' near' : ''}`} aria-hidden="true"><span className="lg-rail" /></li>,
                <li key={it.key} data-at={it.key} className={`lg-row lg-r${it.faint != null ? ' faint' : ''}${isCur ? ' cur' : ''}${edge}`} onClick={() => pick(it)}>
                  <span className="lg-rail" aria-hidden="true"><i /></span>
                  <div className="lg-c">
                    {it.faint != null ? (
                      <p className="lg-said one">
                        <span className="lg-t">{it.said}</span>
                        <span className="lg-n">{it.faint === 1 ? 'one decision' : `${count(it.faint)} decisions`}</span>
                        {isCur && <span className="s-k" aria-hidden="true">↵</span>}
                      </p>
                    ) : (
                      <p className={`lg-said${cut ? ' cut' : ''}`}>{it.said}</p>
                    )}
                    {it.long && it.faint == null && (
                      <button type="button" className="s-add lg-more" onClick={(e) => { e.stopPropagation(); setCur(it.key); toggleWhole(it.req) }}>
                        {cut ? 'All of it' : 'Less'}{isCur && <span className="s-k">↵</span>}
                      </button>
                    )}
                  </div>
                </li>,
              ]
            }
            if ('fold' in it) {
              return (
                <li key={it.key} data-at={it.key} className={`lg-row lg-fold${isCur ? ' cur' : ''}${edge}`} onClick={() => pick(it)}>
                  <span className="lg-rail" aria-hidden="true"><i /></span>
                  <p className="lg-c">and {count(it.n)} smaller {it.n === 1 ? 'one' : 'ones'}{isCur && <span className="s-k" aria-hidden="true">↵</span>}</p>
                </li>
              )
            }
            const d = it.d
            const isOpen = isCur && open
            return (
              <li key={it.key} data-at={it.key} className={`lg-row lg-d${dotOf(d)}${it.sub ? ' lg-sub' : ''}${isCur ? ' cur' : ''}${isOpen ? ' open' : ''}${edge}`}>
                <span className="lg-rail" aria-hidden="true"><i /></span>
                <div className="lg-c">
                  <p className="lg-chose" onClick={() => pick(it)} data-open={isOpen || undefined}>
                    <span className="lg-t"><Coded text={d.chose} /></span>
                    {it.by && <span className="lg-by">{it.by}</span>}
                    {isCur && !isOpen && <span className="s-k" aria-hidden="true">↵</span>}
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
              </li>
            )
          })}
        </ol>
      )}
    </div>
  )
}

/** What the agent did for a decision, a short line each in the code face, five at most, a failed one marked. */
function DidLines({ did }: { did: Did[] }) {
  if (did.length === 0) return null
  const shown = did.slice(0, 5)
  return (
    <ul className="lg-did" aria-label="What it did">
      {shown.map((x, i) => (
        <li key={i} className={x.failed ? 'x' : undefined}><Coded text={x.what} />{x.failed && <span className="lg-x">failed</span>}</li>
      ))}
      {did.length > shown.length && <li className="lg-also">and {count(did.length - shown.length)} more</li>}
    </ul>
  )
}

/** An opened decision: what the agent did, why in one sentence, the paths not taken, and the line to type in. */
function Opened({ d, rule, follow, back, rewriting, onRewrite, text, setText, said }: {
  d: Decision
  rule: string | null
  follow: string
  back: boolean
  rewriting: boolean
  onRewrite: () => void
  text: string
  setText: (t: string) => void
  said: string | null
}) {
  const mis = mismatched(d) && d.mismatches.length > 0
  const why = mis ? null : rule ? `Your rule: ${rule}` : d.why || null
  const corrected = d.call?.words && !rewriting
  return (
    <div className="lg-open">
      <DidLines did={d.did ?? []} />
      {mis && <p className="lg-mis"><Coded text={d.mismatches.join(' ')} /></p>}
      {why && <p className="lg-why"><Coded text={why} /></p>}
      {d.over.length > 0 && (
        <ul className="lg-over" aria-label="What else it could have done">
          {d.over.map((o) => <li key={o}><Coded text={o} /></li>)}
        </ul>
      )}
      {back ? (
        <p className="lg-why s-faint">Esc, back to the question</p>
      ) : corrected ? (
        <>
          <p className="lg-mine" onClick={onRewrite}><Coded text={d.call!.words ?? ''} /></p>
          <p className="lg-why"><Coded text={follow} /></p>
        </>
      ) : (
        <div className="lg-in s-wline">
          <Write value={text} onChange={setText} placeholder="What would you have done?" label="What would you have done?" autoFocus />
          {text.trim() && <span className="s-k" aria-hidden="true">↵</span>}
        </div>
      )}
      {said && <p className="lg-mis" role="alert">{said}</p>}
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
    <div className="s qa" key={d.id}>
      <div className="qa-d" onClick={inLog} title="Open it in the log">
        <p className={`qa-chose${dotOf(d)}`}><Coded text={d.chose} /></p>
        {d.over.length > 0 && (
          <ul className="lg-over" aria-label="What else it could have done">
            {d.over.map((o) => <li key={o}><Coded text={o} /></li>)}
          </ul>
        )}
      </div>
      <p className="s-q qa-q"><Coded text={q.question} /></p>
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
