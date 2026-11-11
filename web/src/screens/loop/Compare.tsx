// Comparing (boards CompareB and CompareA, persona-loop-design.md section 6):
// a past task redone by the person's own agent, twice with nothing, twice
// with how they decide and twice with someone else's rules. Before it starts,
// how many runs it is; while it runs, how far it's got. Then one difference
// at a time, large, the two runs unlabelled: ← or → picks, S says they're the
// same to you, and the next comes. Both ways are picked before anything is
// revealed, as revealing one would give the other away. Then the reveal:
// the two logs where they differ, the side not picked faded, tokens and turns
// only now, and under a pick that went against one of their rules, the way
// to change it.

import { useEffect, useMemo, useRef, useState } from 'react'
import { post } from '../../api/client'
import type { ComparePair, ComparePick, CompareTasks, CompareView, ComparisonProgress, LogDecision, CompareRun, CompareCost } from '../../api/types'
import { exampleCompare, exampleCompareTasks } from '../../example/persona'
import { count } from '../../loop'
import { useLoad } from '../../useLoad'
import { useScreenKeys } from '../../ui/keys'
import { asOf, Coded, hrefTo } from './Bits'
import '../../styles/persona.css'

type Against = 'nothing' | 'stand-in'

/** A side's decision, by its number in that side's log. */
function decisionOf(run: CompareRun, n: number | null): LogDecision | null {
  if (n == null) return null
  for (const r of run.requests) for (const s of r.steps) if (s.step === 'decision' && s.number === n) return s
  return null
}

const differs = (p: ComparePair) => p.state === 'different' || p.state === 'onlyOne'

/** What a side took, as the reveal says it. */
function cost(c: CompareCost): string {
  if (c.tokens == null || c.turns == null) return 'No run of it counted.'
  return `${c.tokens.toLocaleString('en-GB')} tokens, ${c.turns} turns`
}

export function Compare({ example }: { example?: boolean }) {
  const as = example ? asOf() : null
  const loadedTasks = useLoad<CompareTasks>(example ? null : '/api/comparisons', ['comparisons'])
  const [anew, setAnew] = useState(false)
  const fixture = useMemo(() => (example ? { tasks: exampleCompareTasks(as), nothing: exampleCompare(as, 'nothing'), standIn: exampleCompare(as, 'standIn') } : null), [example, as])
  const tasks = fixture ? fixture.tasks : loadedTasks.data
  const latest = anew ? undefined : tasks?.comparisons.find((c) => c.state !== 'failed') ?? undefined
  const id = latest?.id ?? null
  const running = !!latest && !['ready', 'finished'].includes(latest.state)
  const progress = useLoad<ComparisonProgress>(!example && running && id ? `/api/comparisons/${id}` : null, ['comparisons'])
  const ready = !!latest && !running
  const nothing = useLoad<CompareView>(!example && ready && id ? `/api/comparisons/${id}/nothing` : null, ['comparisons'])
  const standIn = useLoad<CompareView>(!example && ready && id ? `/api/comparisons/${id}/stand-in` : null, ['comparisons'])
  const [mine, setMine] = useState<Record<string, CompareView>>({})
  const views: Record<Against, CompareView | undefined> = {
    nothing: mine.nothing ?? (fixture ? fixture.nothing : nothing.data),
    'stand-in': mine['stand-in'] ?? (fixture ? fixture.standIn : standIn.data),
  }

  if (!tasks) {
    if (loadedTasks.error) return <div className="s"><p className="s-quiet" role="alert">{loadedTasks.error}</p></div>
    return <div className="s" aria-busy="true" />
  }
  if (!latest) return <Start tasks={tasks} example={example} onStarted={() => { setAnew(false); loadedTasks.reload() }} />
  if (running) {
    return (
      <div className="s">
        <h1 className="s-h">Trying how you decide on a past task</h1>
        <p className="s-req" style={{ marginTop: 56 }}>“{latest.request}”</p>
        <p className="s-faint" role="status">{(fixture ? fixture.nothing.said : progress.data?.said) ?? 'Starting.'}</p>
        {progress.data?.failures.map((f) => <p key={f} className="s-quiet">{f}</p>)}
      </div>
    )
  }
  const a = views.nothing
  const b = views['stand-in']
  if (!a || !b) return <div className="s" aria-busy="true" />
  if (a.reveal && b.reveal) return <Reveal views={[a, b]} example={example} onAgain={() => setAnew(true)} />
  const against: Against = a.finished ? 'stand-in' : 'nothing'
  return (
    <Picking
      key={against}
      view={against === 'nothing' ? a : b}
      against={against}
      example={example}
      onView={(v) => setMine((m) => ({ ...m, [against]: v }))}
    />
  )
}

/** Before a comparison: the past task it would redo, how many runs that is, and Start. */
function Start({ tasks, example, onStarted }: { tasks: CompareTasks; example?: boolean; onStarted: () => void }) {
  const task = tasks.tasks[0]
  const [said, setSaid] = useState<string | null>(null)
  const [starting, setStarting] = useState(false)
  const can = !!task && !tasks.blocked
  const start = async () => {
    if (!can || starting || example) return
    setStarting(true)
    setSaid(null)
    try {
      await post<ComparisonProgress>('/api/comparisons', { task: task.task })
      onStarted()
    } catch (e) {
      setSaid((e as Error).message)
    } finally {
      setStarting(false)
    }
  }
  useScreenKeys((k) => {
    if (k.key !== '↵' || k.writing || !can) return false
    void start()
    return true
  })
  return (
    <div className="s">
      <h1 className="s-h">Try how you decide on a past task</h1>
      {task ? (
        <>
          <p className="s-req" style={{ marginTop: 56 }}>“{task.request}”</p>
          <p className="s-quiet" style={{ margin: 0 }}>{tasks.runsSaid}</p>
          {tasks.blocked ? (
            <p className="s-mis">{tasks.blocked}</p>
          ) : (
            <p style={{ margin: '28px 0 0' }}>
              <button type="button" className="s-go" onClick={() => void start()} disabled={starting}>{starting ? 'Starting' : 'Start'}<span className="s-k" aria-hidden="true">↵</span></button>
            </p>
          )}
        </>
      ) : (
        <p className="s-quiet" style={{ marginTop: 56 }}>{tasks.none ?? 'There’s no past task to try it on yet.'}</p>
      )}
      {said && <p className="s-mis" role="alert">{said}</p>}
    </div>
  )
}

/** One difference at a time, large (board CompareB): ← or → picks, S says they're the same to you. */
function Picking({ view, against, example, onView }: { view: CompareView; against: Against; example?: boolean; onView: (v: CompareView) => void }) {
  const left = view.pairs.filter((p) => differs(p) && !p.pick)
  const [picked, setPicked] = useState<{ pair: number; pick: ComparePick } | null>(null)
  const [said, setSaid] = useState<string | null>(null)
  const pair = picked ? view.pairs.find((p) => p.id === picked.pair) : left[0]

  const finishing = useRef(false)
  const finish = async (v: CompareView) => {
    if (finishing.current) return
    finishing.current = true
    if (example) {
      onView({ ...v, finished: true })
      return
    }
    try {
      onView(await post<CompareView>(`/api/comparisons/${v.id}/${against}/finish`))
    } catch (e) {
      setSaid((e as Error).message)
    } finally {
      finishing.current = false
    }
  }
  // Nothing left to pick here: it's finished, and the other way comes.
  useEffect(() => {
    if (!picked && left.length === 0 && !view.finished) void finish(view)
  })

  const choose = async (pick: ComparePick) => {
    if (!pair || picked) return
    if (pick !== 'same' && (pick === 'run1' ? pair.run1 : pair.run2) == null && (pick === 'run1' ? pair.run2 : pair.run1) == null) return
    setPicked({ pair: pair.id, pick })
    setSaid(null)
    let next: CompareView
    if (example) next = { ...view, picked: view.picked + 1, pairs: view.pairs.map((p) => (p.id === pair.id ? { ...p, pick } : p)) }
    else {
      try {
        next = pick === 'same'
          ? await post<CompareView>(`/api/comparisons/pairs/${pair.id}/same`)
          : await post<CompareView>(`/api/comparisons/pairs/${pair.id}/pick`, { run: pick === 'run1' ? 1 : 2 })
      } catch (e) {
        setPicked(null)
        setSaid((e as Error).message)
        return
      }
    }
    // The other side fades, and the next difference comes.
    window.setTimeout(() => {
      onView(next)
      setPicked(null)
    }, 450)
  }
  useScreenKeys((k) => {
    if (k.writing) return false
    const pick: ComparePick | null = k.key === '←' ? 'run1' : k.key === '→' ? 'run2' : k.key === 's' ? 'same' : null
    if (!pick) return false
    void choose(pick)
    return true
  })

  if (!pair) return <div className="c1" aria-busy="true">{said && <p className="s-mis" role="alert">{said}</p>}</div>
  const one = decisionOf(view.run1, pair.run1)
  const two = decisionOf(view.run2, pair.run2)
  const side = (d: LogDecision | null, run: ComparePick) => {
    const faded = picked && picked.pick !== 'same' && picked.pick !== run
    return (
      <p className={d ? (faded ? 'faded' : '') : 'gap'} onClick={() => void choose(run)} role="button" aria-label={`${d ? d.chose.replaceAll('`', '') : 'Didn’t do this'}: this one`} tabIndex={0}>
        {d ? <Coded text={d.chose} /> : 'Didn’t do this'}
      </p>
    )
  }
  return (
    <div className="c1">
      <p className="s-faint" style={{ margin: 0 }}>“{view.request}”</p>
      <div className="c1-pair">
        {side(one, 'run1')}
        {side(two, 'run2')}
      </div>
      <div className="c1-keys" aria-hidden="true"><span>←</span><span>→</span></div>
      <div className="c1-bt">
        <button type="button" onClick={() => void choose('run1')}>This one</button>
        <button type="button" onClick={() => void choose('run2')}>This one</button>
      </div>
      <p className="c1-same"><button type="button" className="s-add" onClick={() => void choose('same')}>The same to me<span className="s-k">S</span></button></p>
      {said && <p className="s-mis" role="alert">{said}</p>}
    </div>
  )
}

/** The reveal (board CompareA): each way's two logs where they differ, with the picks, what each took, and the way to change a rule a pick went against. */
function Reveal({ views, example, onAgain }: { views: CompareView[]; example?: boolean; onAgain: () => void }) {
  // The picks that went against one of the person's rules, in order: J and K move between them, ↵ changes the rule.
  const notes = views.flatMap((v) => (v.reveal?.picks ?? []).filter((p) => !p.persona && p.record != null && p.pick !== 'same').map((p) => ({ pair: p.pair, record: p.record as number })))
  const [cur, setCur] = useState(0)
  const [sameOpen, setSameOpen] = useState<number[]>([])
  const change = (record: number) => {
    location.hash = `${hrefTo('decide', example)}?rule=${record}`
  }
  useScreenKeys((k) => {
    if (k.writing || notes.length === 0) return false
    if (k.key === 'j' || k.key === '↓') setCur((c) => Math.min(notes.length - 1, c + 1))
    else if (k.key === 'k' || k.key === '↑') setCur((c) => Math.max(0, c - 1))
    else if (k.key === '↵') change(notes[cur].record)
    else return false
    return true
  })
  return (
    <>
      {views.map((v, i) => {
        const r = v.reveal!
        const mineFirst = r.persona === 1
        const [mineRun, otherRun] = mineFirst ? [v.run1, v.run2] : [v.run2, v.run1]
        const [mineCost, otherCost] = mineFirst ? [r.run1, r.run2] : [r.run2, r.run1]
        const standIn = v.against === 'standIn'
        const same = v.pairs.filter((p) => p.state === 'same')
        const H = i === 0 ? 'h1' : 'h2'
        return (
          <div className="c2" key={v.against} style={i > 0 ? { paddingTop: 40 } : undefined}>
            <div className="s-top"><H className="s-h">{r.said}</H></div>
            <p className="s-req" style={{ marginTop: 56 }}>“{v.request}”</p>
            <div className="c2-head">
              <p>With how you decide<span>{cost(mineCost)}</span></p>
              <p>{standIn ? 'With someone else’s rules' : 'With nothing'}<span>{cost(otherCost)}</span></p>
            </div>
            {v.pairs.filter(differs).map((p) => {
              const mineN = mineFirst ? p.run1 : p.run2
              const otherN = mineFirst ? p.run2 : p.run1
              const mineRun1 = mineFirst ? 'run1' : 'run2'
              const preferMine = p.pick === mineRun1
              const preferOther = p.pick != null && p.pick !== 'same' && !preferMine
              const d1 = decisionOf(mineRun, mineN)
              const d2 = decisionOf(otherRun, otherN)
              const at = notes.findIndex((n) => n.pair === p.id)
              const cell = (d: LogDecision | null, faded: boolean) =>
                d ? <p className={`s-d${faded ? ' faded' : ''}`}><Coded text={d.chose} /></p> : <p className="c2-gap">Didn’t do this</p>
              return (
                <div key={p.id} className={`c2-row${at >= 0 && at === cur && notes.length > 1 ? ' cur' : ''}`}>
                  {cell(d1, preferOther)}
                  {cell(d2, preferMine)}
                  {at >= 0 && (
                    <p className="c2-note">
                      <button type="button" onClick={() => change(notes[at].record)}>
                        {standIn ? 'Here you preferred someone else’s rules.' : 'Here you preferred what your agent does on its own.'} ↵ to change the rule behind it.
                      </button>
                    </p>
                  )}
                </div>
              )
            })}
            {same.length > 0 && !sameOpen.includes(i) && (
              <p className="c2-same" onClick={() => setSameOpen((o) => [...o, i])}>and {count(same.length)} {same.length === 1 ? 'decision' : 'decisions'} the same</p>
            )}
            {sameOpen.includes(i) && same.map((p) => {
              const d = decisionOf(mineRun, mineFirst ? p.run1 : p.run2) ?? decisionOf(otherRun, mineFirst ? p.run2 : p.run1)
              return d ? <p key={p.id} className="s-d faded" style={{ color: 'var(--ev-done)' }}><Coded text={d.chose} /></p> : null
            })}
            {i === views.length - 1 && (
              <p className="s-end"><button type="button" className="s-add" onClick={onAgain}>Try it on another past task</button></p>
            )}
          </div>
        )
      })}
    </>
  )
}
