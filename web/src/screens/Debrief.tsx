// A debrief, as one document with its code on the facing page (board OneDown,
// and DebriefWriting while it's written). A short summary whose phrases lead to
// the code, then how your agent went about the work, one thing at a time, each
// asked and written on in the page, moving down: what's past goes to a line, and
// the page holds still around what you're on. It's where skills come from, so it
// reads as a document you write in, never a review to get through.

import { type KeyboardEvent as KeyEvent, type ReactNode, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { CaughtView, DebriefChangeView, DebriefView, DecisionView, DiffNote, IdeaView, ItemLines, SkillTarget, SkillView, TaughtPart, TeachingView } from '../api/types'
import { post, postLeaving } from '../api/client'
import { checkIn, forgetIn, notesIn, exampleChange, exampleDebrief, explainIn, knowIn, leaveIn, lookIn, sendIn, takeBackIn, teachIn } from '../example/debriefs'
import { hrefOf } from '../routes'
import { useLoad } from '../useLoad'
import { Spinner, useToast } from '../ui/kit'
import { block, MarkingContext, type Marking, parse, Prose } from '../ui/markdown'
import type { WriterHandle } from '../ui/Writer'
import { START_NOW } from '../agentNow'
import { JobsNow } from '../ui/AsTheyCome'
import { Grip, usePaneWidths } from '../reader/widths'
import { agentLines, onlyAgents, pageOf, yoursIn } from './choicePage'
import { firstText, ideaQuestion, NotePage, type NotebookActs } from './Notebook'
import { Key, keyOf } from '../ui/keys'
import { PART_WORDS } from '../ui/partWords'
import { filesInOrder, keepDiffs, type Hot, hotKey, linesOf, type ViewItem, Viewer, type Zoom } from './Viewer'
import { selectedWord } from './Explore'

const params = () => new URLSearchParams(location.hash.split('?')[1] ?? '')

/** The day's sitting: today's debrief page, its choices from every piece of work waiting. */
export const TODAY = 'today'

/**
 * What the page does with what's in it: through kelve, or, in the example,
 * on the page alone.
 */
type Act = {
  look: (n: number, question: string) => Promise<void>
  /** How far they've gone through it, so it opens there again: in the day's sitting, by what each thing gone past is taught under. */
  reach: (reached: number, keys: string[]) => Promise<void>
  explain: (idea: string) => Promise<void>
  know: (idea: string) => Promise<void>
  teach: (t: { key: string; words: string; taught: boolean; target: string | null }) => Promise<void>
  leave: (candidate: number, left: boolean) => Promise<void>
  takeBack: (key: string) => Promise<void>
  /** Finds out if the parts a debrief became change what the agent does. */
  check: (skill: string, keys: string[]) => Promise<void>
  send: () => Promise<void>
  again: () => Promise<void>
  askHow: () => Promise<void>
  /** What's written in the notebook, kept: it doesn't change the page. */
  notes: (title: string, markdown: string, leaving?: boolean, placed?: number[]) => Promise<void>
  forget: (n: number, research: number) => Promise<void>
}

export function Debrief({ id, example }: { id: string; example?: boolean }) {
  const local = example || id === 'example'
  const loaded = useLoad<DebriefView>(local ? null : `/api/debriefs/${id}`, ['debriefs', 'spec', 'skills'])
  const [mock, setMock] = useState<DebriefView | null>(() => (local ? exampleDebrief(id, params().get('as')) : null))
  const [mine, setMine] = useState<DebriefView | null>(null)
  const [justSent, setJustSent] = useState(params().has('sent'))
  const [toast, say] = useToast(3200)
  // What kelve said last, until what's loaded is newer.
  useEffect(() => setMine(null), [loaded.data])
  const v = local ? mock : (mine ?? loaded.data)

  const through = (path: string, body?: unknown) => async () => {
    try {
      setMine(await post<DebriefView>(`/api/debriefs/${id}/${path}`, body))
    } catch (e) {
      say((e as Error).message)
      throw e
    }
  }
  const act: Act = local
    ? {
        look: async (n, q) => setMock((m) => m && lookIn(m, n, q)),
        reach: async () => {},
        explain: async (idea) => setMock((m) => m && explainIn(m, idea)),
        know: async (idea) => setMock((m) => m && knowIn(m, idea)),
        teach: async (t) => setMock((m) => m && teachIn(m, t)),
        leave: async (c, left) => setMock((m) => m && leaveIn(m, c, left)),
        takeBack: async (key) => setMock((m) => m && takeBackIn(m, key)),
        check: async (_skill, keys) => {
          // The example's check: waiting, then checking, then what it found.
          setMock((m) => m && checkIn(m, keys, 'waiting'))
          window.setTimeout(() => setMock((m) => m && checkIn(m, keys, 'checking')), 900)
          window.setTimeout(() => setMock((m) => m && checkIn(m, keys, 'done')), 2600)
        },
        send: async () => {
          setMock((m) => m && sendIn(m))
          setJustSent(true)
        },
        again: async () => {},
        askHow: async () => setMock((m) => m && { ...m, askedHow: true }),
        notes: async (title, markdown, _leaving, placed) => setMock((m) => m && notesIn(m, title, markdown, placed)),
        forget: async (n, research) => setMock((m) => m && forgetIn(m, n, research)),
      }
    : {
        look: (n, question) => through('look', { n, question })(),
        reach: async (reached, keys) => {
          await post(`/api/debriefs/${id}/reach`, id === TODAY ? { keys } : { reached })
        },
        explain: (idea) => through('explain', { idea })(),
        know: (idea) => through('know', { idea })(),
        teach: (t) => through('teach', t)(),
        leave: (candidate, left) => through('leave', { candidate, left })(),
        takeBack: (key) => through('take-back', { key })(),
        check: async (skill, keys) => {
          try {
            await post(`/api/skills/${encodeURIComponent(skill)}/check`, { keys })
            setMine(null)
            loaded.reload()
          } catch (e) {
            say((e as Error).message)
            throw e
          }
        },
        send: async () => {
          await through('send')()
          setJustSent(true)
        },
        again: through('again'),
        askHow: through('how'),
        notes: async (title, markdown, leaving, placed) => {
          await (leaving ? postLeaving : post)(`/api/debriefs/${id}/notes`, { title, markdown, placed: placed ?? [] })
        },
        forget: (n, research) => through('forget', { n, research })(),
      }

  if (!v) {
    if (loaded.error) return <Gone said={loaded.error} example={example} />
    return <div className="db" aria-busy="true" />
  }
  // Being brought up to date, what was there stays, to carry on with.
  if ((v.state === 'waiting' || v.state === 'writing') && !v.did) return <Writing v={v} example={example} />
  if (v.state === 'failed') return <Failed v={v} act={act} example={example} toast={toast} />
  if (v.state === 'sent' && justSent) return <Sent v={v} act={act} example={example} back={() => setJustSent(false)} />
  return (
    <>
      <Ready id={id} v={v} act={act} local={!!local} example={example} />
      {toast}
    </>
  )
}

function Gone({ said, example }: { said: string; example?: boolean }) {
  return (
    <div className="db db-gone">
      <h1>This debrief isn’t here</h1>
      <p>{said}</p>
      <a className="btn btn-s" href={hrefOf('', example)}>Back to home</a>
    </div>
  )
}

// ---------------------------------------------------------------- while it's written

const ICONS = { done: 'm5 12 5 5 9-10', now: 'M12 6v6l4 2', later: 'M8 12h8' }

function Writing({ v, example }: { v: DebriefView; example?: boolean }) {
  const queued = v.state === 'waiting'
  return (
    <div className="db db-writing">
      <div className="db-writing-main">
        <div className="db-writing-head">
          <h1>{v.title}</h1>
          <Spinner>{queued ? `Your agent is busy with something else. ${START_NOW}` : 'Your agent is writing this.'}</Spinner>
        </div>
        <ol className="db-steps">
          {v.steps.map((s) => {
            const k = s.done ? 'done' : s.now ? 'now' : 'later'
            return (
              <li key={s.text} className={k}>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={ICONS[k]} /></svg>
                {s.text}
                {s.done && <span className="sr-only"> (done)</span>}
              </li>
            )
          })}
        </ol>
        <div className={`db-skel${queued ? ' still' : ''}`} aria-hidden="true">
          <i style={{ width: '38%', height: 22 }} />
          <i style={{ width: '96%' }} />
          <i style={{ width: '88%' }} />
          <i style={{ width: '70%' }} />
        </div>
        <p className="db-writing-note">{queued ? 'It’ll be on home when it’s ready.' : 'About a minute. It’ll be on home when it’s ready.'}</p>
        <div><a className="btn btn-s" href={hrefOf('', example)}>Back to home</a></div>
      </div>
    </div>
  )
}

function Failed({ v, act, example, toast }: { v: DebriefView; act: Act; example?: boolean; toast: React.ReactNode }) {
  return (
    <div className="db db-writing">
      <div className="db-writing-main">
        <div className="db-writing-head">
          <h1>{v.title}</h1>
          <p className="db-lead">Your agent couldn’t write this debrief.</p>
        </div>
        {v.problems.length > 0 && (
          <ul className="db-problems">{v.problems.map((p) => <li key={p}>{p}</li>)}</ul>
        )}
        <div className="db-acts">
          <button type="button" className="btn btn-p" onClick={() => void act.again().catch(() => {})}>Ask it again</button>
          <a className="btn btn-g" href={hrefOf('', example)}>Back to home</a>
        </div>
      </div>
      {toast}
    </div>
  )
}

// ---------------------------------------------------------------- sent

/** All that was taught from a debrief, with where it's from. */
function allTaught(v: DebriefView): TeachingView[] {
  return [
    ...v.approach.flatMap((d) => (d.teaching ? [d.teaching] : [])),
    ...v.used.flatMap((u) => (u.teaching ? [u.teaching] : [])),
    ...v.caught.map((c) => c.teaching),
  ].filter((t) => t.taught)
}

/** The end of a debrief, once sent (board TeachEnd): what it taught, as the
 *  parts of skills it became, then finding out if they change what the
 *  agent does, there and then, with ⌘↵. */
function Sent({ v, act, example, back }: { v: DebriefView; act: Act; example?: boolean; back: () => void }) {
  const taught = allTaught(v)
  // What else sending did: research to look into.
  const rows = v.onSend.filter((r) => r.kind === 'research')
  const skills = [...new Map(v.became.filter((p) => p.placed).map((p) => [p.skill, p.skillTitle])).entries()]
  return (
    <div className="db db-end">
      <main className="db-end-l">
        <h1>Sent to your agent</h1>
        {v.became.length > 0 && (
          <ul className="db-end-parts">
            {v.became.map((p) => (
              <li key={p.key}>
                <p>{p.heading}</p>
                <span>{p.placed ? `In your ${p.skillTitle} skill${p.from ? `, from ${p.from}` : ''}.` : 'I’ll put it in your skill next time I work.'}</span>
              </li>
            ))}
          </ul>
        )}
        {taught.length > 0
          ? <p className="db-end-fi">That’s {taught.length === 1 ? 'one thing' : `${taught.length} things`} a standard agent was never told.</p>
          : <p className="db-end-fi">Nothing taught this time, and the work stands as it is.</p>}
        {rows.map((r) => (
          <p key={r.text} className="db-end-fi">
            {r.text}{' '}
            {r.action && r.to && (r.to === `debrief/${v.id}`
              ? <button type="button" className="pa" onClick={back}>{r.action}</button>
              : <a className="pa" href={hrefOf(r.to, example)}>{r.action}</a>)}
          </p>
        ))}
        <TaughtCheck v={v} act={act} example={example} keys />
        {v.since && <p className="db-end-fi">Since you read it, there’s more: <a className="pa" href={hrefOf(`debrief/${v.since.id}`, example)}>{v.since.title}</a></p>}
        <p className="db-end-home"><a className="pa" href={hrefOf('', example)}>Back to home</a></p>
      </main>
      {skills.length > 0 && (
        <aside className="db-end-r" aria-label="Your skills">
          {skills.map(([skill, title]) => (
            <EndSkill key={skill} skill={skill} title={title} mine={v.became.filter((p) => p.skill === skill)} example={example} />
          ))}
        </aside>
      )}
    </div>
  )
}

/** How a check of what a debrief taught stands, and what to do about it. */
function TaughtCheck({ v, act, example, keys }: { v: DebriefView; act: Act; example?: boolean; keys?: boolean }) {
  const [later, setLater] = useState(false)
  const [busy, setBusy] = useState(false)
  const placed = v.became.filter((p) => p.placed)
  const unplaced = v.became.filter((p) => !p.placed)
  const going = placed.filter((p) => p.check === 'waiting' || p.check === 'checking')
  const checked = placed.filter((p) => p.check === 'works' || p.check === 'noDifference' || p.check === 'failed')
  const waiting = placed.filter((p) => p.check === 'notChecked')
  const c = v.check
  const canAsk = !!c && c.when === 'ask' && c.keys.length > 0 && !later && going.length === 0
  const check = useCallback(async () => {
    if (!c || busy) return
    setBusy(true)
    try {
      await act.check(c.skill, c.keys)
      setLater(false)
    } catch {
      // Said by the toast.
    } finally {
      setBusy(false)
    }
  }, [act, c, busy])
  useEffect(() => {
    if (!keys || !canAsk) return
    const on = (e: KeyboardEvent) => {
      if (e.defaultPrevented || (e.target instanceof Element && e.target.closest('input, textarea, select, [contenteditable="true"]'))) return
      if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
        e.preventDefault()
        void check()
      } else if (e.key === 'l' && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault()
        setLater(true)
      }
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [keys, canAsk, check])
  if (v.became.length === 0) return null
  const them = (n: number, one: string, many: string) => (n === 1 ? one : many)
  const noDiff = checked.filter((p) => p.check !== 'works')
  const works = checked.length - noDiff.length
  let body: ReactNode
  if (going.length > 0) {
    const started = going.some((p) => p.check === 'checking')
    body = started ? (
      <>
        <p className="db-ck-state">Checking: {checked.length} of {placed.length} done</p>
        <p className="db-ck-fine">I’m redoing your past tasks in fresh worktrees. Your own work isn’t touched.</p>
      </>
    ) : (
      <>
        <p className="db-ck-state">I’ll check {them(going.length, 'it', 'them')} when I’m next free.</p>
        <p className="db-ck-fine"><JobsNow me later="" soon="I’m doing kelve’s jobs as they come, so I’ll start in a moment." /> You can close this page: the results come to home, and I’ll tell you in your next session.</p>
      </>
    )
  } else if (waiting.length > 0 && c) {
    if (c.when === 'never') {
      body = <p className="db-ck-state">Checks are off, so {them(waiting.length, 'it stays', 'these stay')} not checked. <a className="pa" href={hrefOf('settings', example)}>Settings</a></p>
    } else if (c.when === 'whenFree') {
      body = <p className="db-ck-state">I’ll check {them(waiting.length, 'it', 'them')} when I’m next free.</p>
    } else if (c.held) {
      body = <p className="db-ck-state">{c.held}</p>
    } else if (later) {
      body = (
        <>
          <p className="db-ck-state">{them(waiting.length, 'It’ll', 'They’ll')} wait in your skill.</p>
          <p className="db-ck-fine">Check {them(waiting.length, 'it', 'them')} from there, or from home, whenever you like. <button type="button" className="pa" onClick={() => void check()}>Check {them(waiting.length, 'it', 'them')} now</button></p>
        </>
      )
    } else {
      body = (
        <>
          <h2 className="db-ck-t">Find out if {them(c.keys.length, 'it changes', 'they change')} what I do</h2>
          <div className="db-ck-acts">
            <button type="button" className="db-ck-go" disabled={busy} onClick={() => void check()}><span>{them(c.keys.length, 'Check it', 'Check them')}</span><Key k={COMMIT} /></button>
            <button type="button" className="db-ck-later" onClick={() => setLater(true)}>Later<Key k="l" /></button>
          </div>
          <p className="db-ck-fine">I redo {c.tasks} of your past tasks, with and without {them(c.keys.length, 'it', 'each part')}: about {c.runs} runs, when I’m next free. Your own work isn’t touched.</p>
        </>
      )
    }
  } else if (checked.length > 0) {
    const first = v.firstSkill
    const test = first?.stage === 'pick'
    const skill = checked[0]
    body = (
      <div className="db-ck-res">
        <h2 className="db-ck-t">
          {works === checked.length
            ? checked.length === 1 ? 'It changes what I do' : `All ${checked.length} change what I do`
            : works === 0 ? (checked.length === 1 ? 'It made no difference' : 'None of them changed what I do') : `${works} of ${checked.length} ${works === 1 ? 'changes' : 'change'} what I do`}
        </h2>
        {noDiff.length > 0 && (
          <p className="db-ck-sub">
            {noDiff.length === 1 ? `“${noDiff[0].heading}” made no difference on your past tasks. Rewrite it with an example of what to do, or let it go.` : `${noDiff.length} made no difference on your past tasks. Rewrite them with an example of what to do, or let them go.`}
          </p>
        )}
        <div className="db-ck-acts">
          {test
            ? <a className="db-ck-go" href={hrefOf('agent/fits', example)}><span>Test me on your own work</span></a>
            : <a className="db-ck-go" href={hrefOf(`skills/${skill.skill}`, example)}><span>See your {skill.skillTitle} skill</span></a>}
        </div>
      </div>
    )
  } else if (unplaced.length > 0) {
    body = (
      <>
        <p className="db-ck-state">I’ll put {them(unplaced.length, 'it', 'them')} in your skill next time I work. Then you can find out here if {them(unplaced.length, 'it changes', 'they change')} what I do.</p>
        <p className="db-ck-fine"><JobsNow me later="" soon="I’m doing kelve’s jobs as they come, so I’ll put them there in a moment." /></p>
      </>
    )
  } else return null
  return <section className="db-ck" aria-live="polite">{body}</section>
}

/** A skill beside the end of a debrief: what's just gone in, marked, and
 *  how each part's check stands. */
function EndSkill({ skill, title, mine, example }: { skill: string; title: string; mine: TaughtPart[]; example?: boolean }) {
  const had = useLoad<SkillView>(example ? null : `/api/skills/${encodeURIComponent(skill)}`, ['skills'])
  const others = (had.data?.sections.flatMap((s) => s.parts) ?? []).filter((p) => !mine.some((m) => m.key === p.key))
  const row = (key: string, heading: string, check: string, hint: string, isNew: boolean) => (
    <div key={key} className={`db-es-r${isNew ? ' new' : ''}`}>
      <p>{heading}</p>
      <span className={`db-es-w ${check}`}><span><i aria-hidden="true" />{CHECK[check] ?? 'Not checked'}</span>{hint && <em>{hint}</em>}</span>
    </div>
  )
  return (
    <section className="db-es">
      <div className="db-es-h">
        <h2>{title}</h2>
        <a className="pa" href={hrefOf(`skills/${skill}`, example)}>See it</a>
      </div>
      {mine.map((p) => row(p.key, p.heading, p.check, p.progress ? `Past task ${Math.min(p.progress.done + 1, p.progress.of)} of ${p.progress.of}` : p.hint, true))}
      {others.slice(0, 4).map((p) => row(p.key, p.heading, p.check, p.hint, false))}
      {others.length > 4 && <p className="db-quiet">And {others.length - 4} more {others.length - 4 === 1 ? 'part' : 'parts'}.</p>}
    </section>
  )
}

const CHECK: Record<string, string> = PART_WORDS

// ---------------------------------------------------------------- ready

/** A phrase's target: a file, and its lines. */
function hotOf(target: string): Hot | null {
  const m = /^(.+):(\d+)(?:-(\d+))?(?:,.*)?$/.exec(target)
  if (!m) return null
  return { path: m[1], from: Number(m[2]), to: Number(m[3] ?? m[2]) }
}

/** The phrases in some markdown, as the lines they lead to. */
function phrasesIn(text: string): Hot[] {
  return [...text.matchAll(/\[[^[\]]+\]\(([^()\s]+)\)/g)].flatMap((m) => {
    const h = hotOf(m[1])
    return h ? [h] : []
  })
}

/** What's on the page: `refs`, its phrases' lines, which lead back to them; `own`, the lines it says it's about. */
type Item = ViewItem & { refs: Hot[]; own: Hot[] }

function itemFrom(id: string, title: string, n: number | undefined, lines: ItemLines[], texts: string[]): Item {
  const refs = texts.flatMap(phrasesIn)
  const view: ItemLines[] = [...lines, ...refs.map((r) => ({ path: r.path, ranges: [{ from: r.from, to: r.to }] }))]
  return { id, title, n, view, refs, own: lines.flatMap((l) => l.ranges.map((r) => ({ path: l.path, from: r.from, to: r.to }))) }
}

/** One thing to go through: what you corrected, a choice, or a part of a skill it didn't follow. */
type Step = Item & {
  kind: 'caught' | 'choice' | 'used'
  why: string
  could: string
  ask: string
  t: TeachingView | null
  a?: DecisionView
  c?: CaughtView
}

/** What the first skill is about comes first: the rest can wait, or be left. In the day's sitting, kelve's order. */
function stepsOf(v: DebriefView): Step[] {
  const fs = v.firstSkill
  const fsName = fs && !v.sitting ? (fs.skill ?? fs.work) : null
  const about = (a: DecisionView) => !!fsName && a.teaching?.skill.name === fsName
  const out: Step[] = v.caught.map((c) => ({
    ...itemFrom(`c${c.id}`, c.kind === 'edit' ? 'You changed this after I handed it over.' : `You corrected me: ${c.heading.replace(/\.$/, '')}.`, undefined, c.path ? [{ path: c.path, ranges: [] }] : [], [c.said]),
    kind: 'caught', why: c.said, could: '', ask: 'Only here, or every time?', t: c.teaching, c,
  }))
  for (const a of [...v.approach.filter(about), ...v.approach.filter((x) => !about(x))]) {
    out.push({ ...itemFrom(`a${a.n}`, a.title, a.n, a.lines, [a.why]), kind: 'choice', why: a.why, could: couldHave(a.couldHave), ask: a.ask ?? 'What do you make of this?', t: a.teaching, a })
  }
  v.used.forEach((u, i) => {
    if (u.followed !== 'notFollowed' || !u.teaching) return
    out.push({ ...itemFrom(`u${i}`, `I didn’t follow this: ${u.heading}`, undefined, [], [u.how]), kind: 'used', why: u.how, could: '', ask: 'Was I right not to?', t: u.teaching })
  })
  if (!v.sitting) return out
  const at = new Map(v.sitting.order.map((o, i) => [o.id, i]))
  return out.filter((s) => at.has(s.id)).sort((a, b) => (at.get(a.id) ?? 0) - (at.get(b.id) ?? 0))
}

/** The work a choice in the day's sitting came from, and the others it was made in too. */
function FromWork({ from }: { from: string[] }) {
  if (!from.length) return null
  const [mine, ...also] = from
  return (
    <p className="st-from st-work">
      From <b>{mine}</b>
      {also.length > 0 && <>, and the same in {also.map((w, i) => <span key={w}>{i ? (i === also.length - 1 ? ' and ' : ', ') : ''}<b>{w}</b></span>)}</>}
    </p>
  )
}

/** Where it's fair to stop: past what the first skill is about, or the few that matter most. */
function stopOf(v: DebriefView, steps: Step[]): { at: number; words: string } | null {
  // The day's sitting says at its top that you can stop whenever you like.
  if (v.sitting) return null
  const fs = v.firstSkill
  const fsName = fs ? (fs.skill ?? fs.work) : null
  const choices = steps.filter((s) => s.kind === 'choice')
  const on = choices.filter((s) => s.t?.skill.name === fsName).length
  const off = choices.length - on
  if (on > 0 && off > 0) return { at: v.caught.length + on, words: `${off === 1 ? '1 more choice' : `${off} more choices`}, not about ${fs?.label}. Leave ${off === 1 ? 'it' : 'them'} if you like: nothing is taught from ${off === 1 ? 'it' : 'them'}, and the work doesn’t change.` }
  if (steps.length > 4) return { at: 3, words: `That’s the three I most wanted to ask. ${steps.length - 3} more, and they’re smaller. Leave them if you like: nothing is taught from them, and the work doesn’t change.` }
  return null
}

/** The link to follow in a step: its first; with none, its heading and its own lines. */
function linkIn(itemId: string, own: Hot | undefined): { hot: Hot | null; el: Element | null } {
  const box = document.querySelector(`[data-item="${itemId}"]`)
  if (!box) return { hot: null, el: null }
  const el = [...box.querySelectorAll('.rf[data-ref]')].find((a) => a.closest('[data-item]') === box) ?? null
  const hot = el ? hotOf(el.getAttribute('data-ref') ?? '') : null
  if (hot) return { hot, el }
  // A choice's name is a heading only for whoever reads by headings: its page is where it is.
  return own ? { hot: own, el: box.querySelector('h1, h2, h3:not(.sr-only), h4, .t, .st-page') ?? box } : { hot: null, el: null }
}

/** What the page's working state is: how close the code is. */
type Page = {
  zoom: Zoom
  file: string | null
  full: boolean
  drawer: boolean
}

function firstPage(): Page {
  const q = params()
  const file = q.get('file')
  return { zoom: file ? 'file' : 'lines', file, full: q.has('wide'), drawer: false }
}

/** What goes on from the page you're writing on, as this computer has it. */
const COMMIT = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘↵' : 'Ctrl+↵'
/** How long you rest on a link before the code goes to it, and how long it stays after, in milliseconds. */
const REST_ON_LINK = 220
const LEAVE_LINK = 900
const END = 'end'
const STOP = 'stop'
const EASE = 10
/** Where the question sits, as a share of the window: high up, with the page to write on below it. */
const HOLD_AT = 0.34
/** What the first question leaves below it, at most: room for the page to write on, and the foot. */
const LEAVE_BELOW = 300
/** Once you write, the question goes up near the top, and the page below it is the window (board WritingGlide). */
const WRITE_AT = 0.15
/** The line you're writing on stays no lower than this, so you never write at the window's foot. */
const TYPE_AT = 0.4
/** On a phone: the question under the line that names what's above, and the line you're on a little under halfway down what the keyboard leaves. */
const WRITE_AT_PHONE = 60
const TYPE_AT_PHONE = 0.45
const lineOf = (words: string) => (words.split('\n').find((l) => l.trim()) ?? '').trim().replace(/^#{1,6}\s+/, '').replace(/^>\s?/, '').replace(/^([-*+]|\d+\.)\s+/, '').replace(/[*`]/g, '')
const calmMotion = () => !!window.matchMedia?.('(prefers-reduced-motion: reduce)').matches

/** Your own first line travels between the page and its place in what's past. */
function fly(text: string, from: DOMRect | null | undefined, to: () => Element | null | undefined, sizes: [number, number]) {
  if (!text || !from || window.innerWidth < 1000 || calmMotion()) return
  const g = document.createElement('div')
  const t0 = performance.now()
  g.className = 'flyer'
  g.textContent = text
  document.body.appendChild(g)
  let hidden: HTMLElement | null = null
  const tick = (now: number) => {
    const t = Math.min(1, (now - t0) / 560)
    const e = 1 - (1 - t) ** 4
    const el = (to() ?? null) as HTMLElement | null
    if (el && hidden !== el) {
      if (hidden) hidden.style.opacity = ''
      el.style.opacity = '0'
      hidden = el
    }
    const r = el?.getBoundingClientRect() ?? from
    g.style.fontSize = `${sizes[0] + (sizes[1] - sizes[0]) * e}px`
    g.style.maxWidth = `${from.width + (r.width - from.width) * e}px`
    g.style.transform = `translate(${from.left + (r.left - from.left) * e}px, ${from.top + (r.top - from.top) * e}px)`
    if (t < 1) return void requestAnimationFrame(tick)
    g.remove()
    if (hidden) hidden.style.opacity = ''
  }
  requestAnimationFrame(tick)
}

function Ready({ id, v, act, local, example }: { id: string; v: DebriefView; act: Act; local: boolean; example?: boolean }) {
  const sent = v.state === 'sent'
  const updating = v.state === 'waiting' || v.state === 'writing'
  const from = `/api/debriefs/${id}`
  const change = useLoad<DebriefChangeView>(local ? null : `${from}/change`, ['debriefs'])
  const whole = local ? exampleChange(id) : change.data
  const steps = useMemo(() => stepsOf(v), [v])
  const byId = useMemo(() => new Map(steps.map((s) => [s.id, s])), [steps])
  const stop = useMemo(() => stopOf(v, steps), [v, steps])
  // The document's order: each thing, an honest place to stop, and the end.
  const order = useMemo(() => {
    const ids = steps.map((s) => s.id)
    if (stop) ids.splice(stop.at, 0, STOP)
    return [...ids, END]
  }, [steps, stop])
  const orderKey = order.join()
  const stepsKnown = useRef(orderKey)
  // Where you've got to: past what you've answered, and what you've gone by.
  const firstOpen = () => {
    if (sent) return order.length - 1
    const i = order.findIndex((x, n) => {
      if (n < v.reached || x === END) return x === END
      if (x === STOP) return true
      const s = byId.get(x)
      return !(s?.t?.taught || s?.c?.left || s?.a?.questions.length)
    })
    return i < 0 ? order.length - 1 : i
  }
  const [at, setAt] = useState(firstOpen)
  // How far you truly went: ending early leaves the rest unanswered, not passed by.
  const [passed, setPassed] = useState(at)
  // An address can name something you've gone by: it opens there, to change.
  const [editing, setEditing] = useState<string | null>(() => {
    const named = params().get('at')
    return named && byId.has(named) && order.indexOf(named) < at ? named : null
  })
  const [topOpen, setTopOpen] = useState(false)
  const [sayings, setSayings] = useState<Record<string, string>>({})
  const [blocked, setBlocked] = useState('')
  useEffect(() => {
    // Brought up to date, it goes on from the first thing still unanswered.
    if (stepsKnown.current === orderKey) return
    stepsKnown.current = orderKey
    setEditing(null)
    const first = firstOpen()
    setAt(first)
    setPassed(first)
    // Only when what's in it changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [orderKey])
  const place = order[Math.min(at, order.length - 1)]
  const current = editing ?? place
  const currentRef = useRef(current)
  currentRef.current = current
  // The ending sits at the top: it holds nothing at a height.
  const unheld = place === END && !editing
  const firstRef = useRef(unheld)
  firstRef.current = unheld
  // The first question sits no higher than it falls, so the summary's title stays in view.
  const openingRef = useRef(false)
  openingRef.current = !unheld && current === order[0]
  const step = byId.get(current)

  const [page, setPage] = useState<Page>(firstPage)
  const set = useCallback((p: Partial<Page>) => setPage((was) => ({ ...was, ...p })), [])
  const [hover, setHover] = useState<Hot | null>(null)
  const [followed, setFollowed] = useState<Hot | null>(null)
  const [pin, setPin] = useState<Hot | null>(() => {
    const q = params()
    const m = /^(\d+)(?:-(\d+))?$/.exec(q.get('lines') ?? '')
    const file = q.get('file')
    return m && file ? { path: file, from: Number(m[1]), to: Number(m[2] ?? m[1]) } : null
  })
  const [pick, setPick] = useState<(Hot & { x: number; y: number }) | null>(null)
  const [copied, setCopied] = useState(false)
  // One link is live at a time: the one you're on, the one you clicked, or the first of what you're on.
  const hot = hover ?? pin ?? followed
  // The code holds every run this debrief leads to, in one column, so going on never swaps it: it glides.
  const allLines = useMemo<Item>(() => {
    const top = itemFrom('all', 'What this debrief leads to', undefined, [], [v.did, ...v.used.map((u) => u.how)])
    return { ...top, view: [...steps.flatMap((s) => s.view), ...top.view], refs: [...steps.flatMap((s) => s.refs), ...top.refs] }
  }, [steps, v.did, v.used])
  const item = allLines.view.length ? allLines : null
  const leaving = useRef(0)
  const threadRef = useRef<SVGSVGElement>(null)
  const aboveRef = useRef<HTMLButtonElement>(null)
  const selecting = useRef(false)
  const live = useRef<{ el: Element | null; key: string }>({ el: null, key: '' })

  // ---- the movement: what you're on holds at one height, and everything else moves around it.
  const glide = useRef<{ at: string; until: number } | null>(null)
  const place_y = useRef<number | null>(null)
  const speed = useRef(0)
  const opening = useRef(true)
  /** Opening, it's simply where it's held: the next frame starts there. */
  const snap = useRef(false)
  const kick = useRef<() => void>(() => {})
  const holdY = useCallback(() => (window.innerWidth < 1000 ? 96 : Math.round(window.innerHeight * HOLD_AT)), [])
  // Writing: from the first letter, until Esc, a click above, or going on. Free: scrolled up by hand to look, until the next letter.
  const [writing, setWriting] = useState(false)
  const writingRef = useRef(false)
  const [free, setFree] = useState(false)
  // Whether the next change to the page is yours, typed or pasted: words the page puts there itself, as asking what an idea is, start nothing.
  const typed = useRef(false)
  useEffect(() => {
    const on = (e: Event) => {
      if (e.target instanceof Element && e.target.closest('.st.now .w-at')) typed.current = true
    }
    const off = () => {
      typed.current = false
    }
    document.addEventListener('beforeinput', on, true)
    document.addEventListener('mousedown', off, true)
    return () => {
      document.removeEventListener('beforeinput', on, true)
      document.removeEventListener('mousedown', off, true)
    }
  }, [])
  /**
   * Where the question is held, given where it falls with nothing above it
   * moved: the ending stays where it falls; while you write, near the top;
   * the first question no higher, so the title stays in view, and no lower
   * than leaves the page to write on in sight; any other at its height.
   */
  const heldAt = useCallback((falls: number) => {
    if (firstRef.current) return falls
    if (writingRef.current) return window.innerWidth < 1000 ? WRITE_AT_PHONE : Math.round(window.innerHeight * WRITE_AT)
    const top = holdY()
    if (!openingRef.current) return top
    return Math.min(Math.max(falls, top), Math.max(top, window.innerHeight - LEAVE_BELOW))
  }, [holdY])
  // The page is as long as it needs to be: enough above and below for what you're on to sit at its height.
  const fit = useCallback(() => {
    const inner = document.querySelector<HTMLElement>('.dt .read-in')
    const main = document.querySelector<HTMLElement>('.dt main.rd')
    // What's held is the question: what's above it goes up out of the way, and you can scroll back to it.
    const el = document.querySelector('.st.now .st-ask') ?? document.querySelector('.st.now, .fin2')
    if (!inner || !main || !el) return
    // The foot is as wide as the words, whatever the code's width or a scrollbar leaves them.
    main.closest<HTMLElement>('.dt')?.style.setProperty('--read', `${main.getBoundingClientRect().width}px`)
    const wide = window.innerWidth >= 1000
    const box = el.getBoundingClientRect()
    const all = inner.getBoundingClientRect()
    const pad = parseFloat(inner.style.paddingTop) || 0
    const above = box.top - all.top - pad
    // Where the column starts, whatever's scrolled.
    const start = all.top + window.scrollY
    const top = heldAt(start + above)
    const want = wide ? Math.max(0, top - start - above) : 0
    if (!glide.current && Math.abs(want - pad) >= 0.5) inner.style.paddingTop = `${want}px`
    // Never less than clears what's fixed at the foot; while you write, enough for the line you're on to stay where it is.
    main.style.paddingBottom = `${Math.max(wide ? 112 : 200, window.innerHeight - top - (all.bottom - box.top), writingRef.current ? Math.round(window.innerHeight * (1 - TYPE_AT)) : 0)}px`
    // The page to write on runs to the window's foot, however short the note. On a phone, what's under it stays in reach.
    const w = document.querySelector('.st.now .w-at')
    if (w) main.closest<HTMLElement>('.dt')?.style.setProperty('--to-foot', wide ? `${Math.max(145, Math.round(window.innerHeight - top - (w.getBoundingClientRect().top - box.top) - 72))}px` : '145px')
    const past = [...document.querySelectorAll<HTMLElement>('.st.past')].filter((x) => x.getBoundingClientRect().top < box.top)
    past.forEach((x, i) => x.style.setProperty('--age', String(past.length - 1 - i)))
  }, [heldAt])
  const arrive = useCallback((target: string) => {
    document.querySelector('.dt')?.classList.add('going')
    place_y.current = null
    speed.current = 0
    glide.current = { at: target, until: performance.now() + 700 }
    kick.current()
  }, [])
  /** Into writing, the question glides up and what's above goes to one line; out of it, the page is as you read it. */
  const write = useCallback((on: boolean) => {
    setFree(false)
    if (writingRef.current === on) return
    writingRef.current = on
    setWriting(on)
    // A line's smooth scroll still under way would pull against the glide: it stops where it is.
    window.scrollTo(0, window.scrollY)
    arrive(currentRef.current)
  }, [arrive])
  /** The line you're writing on stays no lower than its height: the page goes up a line as you go down one. */
  const typewriter = useCallback(() => {
    if (!writingRef.current) return
    // While the question is still gliding up, it waits; past its time, the next letter ends the glide where it is.
    if (glide.current && performance.now() < glide.current.until) return
    if (glide.current) {
      glide.current = null
      document.querySelector('.dt')?.classList.remove('going')
    }
    const view = noteHandle.current?.view()
    const at = view?.coordsAtPos(view.state.selection.main.head)
    if (!at) return
    const vv = window.visualViewport
    const line = (vv?.offsetTop ?? 0) + Math.round((vv?.height ?? window.innerHeight) * (window.innerWidth < 1000 ? TYPE_AT_PHONE : TYPE_AT))
    // Where to, not how far: typing fast, a line's scroll can still be under way.
    if (at.top - line > 1) window.scrollTo({ top: window.scrollY + at.top - line, behavior: calmMotion() ? 'auto' : 'smooth' })
  }, [])
  /** One frame of it: a critically damped spring, so it starts gently, arrives gently and never overshoots. */
  const glideFrame = useCallback((dt: number) => {
    fit()
    const g = glide.current
    if (!g) return false
    const el = document.querySelector(`[data-item="${g.at}"] .st-ask`) ?? document.querySelector(`[data-item="${g.at}"]`)
    const inner = document.querySelector<HTMLElement>('.dt .read-in')
    if (!el || !inner) return true
    const top = el.getBoundingClientRect().top
    if (place_y.current == null) place_y.current = top
    const pad = parseFloat(inner.style.paddingTop) || 0
    const above = top - inner.getBoundingClientRect().top - pad
    const start = inner.getBoundingClientRect().top + window.scrollY
    const fixed = heldAt(start + above)
    if (snap.current) {
      snap.current = false
      place_y.current = fixed
      speed.current = 0
    }
    const s = Math.min(dt, 32) / 1000
    speed.current += (-EASE * EASE * (place_y.current - fixed) - 2 * EASE * speed.current) * s
    place_y.current = calmMotion() ? fixed : place_y.current + speed.current * s
    const need = place_y.current - start - above
    const nextPad = window.innerWidth >= 1000 && need > 0 ? need : 0
    if (Math.abs(nextPad - pad) >= 0.05) inner.style.paddingTop = `${nextPad}px`
    window.scrollTo(0, Math.max(0, nextPad > 0 ? 0 : -need))
    if (performance.now() > g.until && Math.abs(top - fixed) < 1 && Math.abs(speed.current) < 8) {
      glide.current = null
      place_y.current = null
      document.querySelector('.dt')?.classList.remove('going')
      fit()
      // What was written while it moved is caught up with.
      typewriter()
      return false
    }
    return true
  }, [fit, heldAt, typewriter])
  // Scrolling by hand takes over, until the next thing you do. Scrolling up while you write is to look at what's above: the line over it goes.
  useEffect(() => {
    let touchY = 0
    const take = () => {
      glide.current = null
      document.querySelector('.dt')?.classList.remove('going')
    }
    const wheel = (e: WheelEvent) => {
      take()
      if (e.deltaY < 0 && writingRef.current) setFree(true)
    }
    const start = (e: TouchEvent) => {
      touchY = e.touches[0]?.clientY ?? 0
    }
    const move = (e: TouchEvent) => {
      take()
      if ((e.touches[0]?.clientY ?? 0) - touchY > 8 && writingRef.current) setFree(true)
    }
    window.addEventListener('wheel', wheel, { passive: true })
    window.addEventListener('touchstart', start, { passive: true })
    window.addEventListener('touchmove', move, { passive: true })
    return () => {
      window.removeEventListener('wheel', wheel)
      window.removeEventListener('touchstart', start)
      window.removeEventListener('touchmove', move)
    }
  }, [])
  useLayoutEffect(() => {
    fit()
  })
  useEffect(() => {
    const inner = document.querySelector('.dt .read-in')
    if (!inner || typeof ResizeObserver === 'undefined') return
    const seen = new ResizeObserver(() => fit())
    seen.observe(inner)
    return () => seen.disconnect()
  }, [fit])
  // What you're on sets the link the code follows, and where the page holds still.
  useLayoutEffect(() => {
    const s = byId.get(current)
    const found = window.innerWidth < 1000 || !s ? { hot: null, el: null } : linkIn(current, s.own[0])
    live.current = { el: found.el, key: found.hot ? hotKey(found.hot) : '' }
    setFollowed(found.hot)
    setPin(null)
    setHover(null)
    // Each thing arrives to be read: writing starts again with its first letter.
    writingRef.current = false
    setWriting(false)
    setFree(false)
    arrive(current)
    // Opening, it's simply there: only going on moves.
    if (!opening.current) return
    opening.current = false
    snap.current = true
    // As it changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [current])

  // The address names what you're looking at, so it can be reloaded and shared.
  const address = useMemo(() => {
    const bits = new URLSearchParams()
    const file = page.zoom === 'file' ? page.file : pin?.path
    if (file && page.zoom !== 'tree') bits.set('file', file)
    if (pin && pin.path === file) bits.set('lines', pin.from === pin.to ? String(pin.from) : `${pin.from}-${pin.to}`)
    if (page.full) bits.set('wide', '1')
    const q = bits.toString().replaceAll('%2F', '/')
    return `${hrefOf(`debrief/${id}`, example)}${q ? `?${q}` : ''}`
  }, [page, pin, id, example])
  useEffect(() => {
    history.replaceState(null, '', address)
  }, [address])

  // The files the page leads to, ready before they're wanted.
  useEffect(() => {
    if (!local) keepDiffs(from, [...new Set(allLines.view.map((l) => l.path))])
  }, [from, local, allLines])
  const filesOrder = useMemo(() => filesInOrder(whole), [whole])
  // How wide the code is: drag the line between them, or - and =. Kept in this browser.
  const [widths, setWidth] = usePaneWidths()
  const codeWidth = widths.code || Math.max(340, window.innerWidth - 760)

  // Lines selected in the code can drop into your notes, from right beside
  // them; while they're being selected, moving over the code changes nothing.
  useEffect(() => {
    const down = (e: MouseEvent) => {
      selecting.current = e.target instanceof Element && !!e.target.closest('.vw .vw-s')
    }
    const gone = () => {
      const sel = window.getSelection()
      if (!sel || sel.isCollapsed) setPick(null)
    }
    window.addEventListener('mousedown', down, true)
    document.addEventListener('selectionchange', gone)
    const on = (e: MouseEvent) => {
      selecting.current = false
      const pane = document.querySelector('.vw-s')
      if (!pane || !(e.target instanceof Element) || !e.target.closest('.vw-s')) return
      const sel = window.getSelection()
      if (!sel || sel.isCollapsed || !sel.anchorNode || !pane.contains(sel.anchorNode)) return setPick(null)
      const of = (n: Node | null) => (n instanceof Element ? n : n?.parentElement)?.closest('.ln')
      const a = of(sel.anchorNode)
      const b = of(sel.focusNode)
      const path = a?.getAttribute('data-f')
      if (!a || !b || !path || path !== b.getAttribute('data-f')) return
      const x = Number(a.getAttribute('data-n'))
      const y = Number(b.getAttribute('data-n'))
      if (x && y) {
        setPick({ path, from: Math.min(x, y), to: Math.max(x, y), x: e.clientX, y: e.clientY })
        setHover(null)
      }
    }
    window.addEventListener('mouseup', on)
    return () => {
      window.removeEventListener('mousedown', down, true)
      document.removeEventListener('selectionchange', gone)
      window.removeEventListener('mouseup', on)
    }
  }, [])

  // The one connection, and the code at its level. Each frame finds where the
  // link is and eases the first line to the same height, as near as lets the
  // whole run be seen, so going down the page carries the code with it. With
  // the mouse in the code, the code is yours and stays put.
  const hotK = hot ? hotKey(hot) : ''
  const shownKey = `${page.zoom}|${page.file}`
  const lead = useRef<{ on: Element | null; by: number; shown: string; hot: string }>({ on: null, by: 0, shown: '', hot: '' })
  useEffect(() => {
    let frame = 0
    let last = 0
    let tries = 0
    const paint = (now: number) => {
      frame = 0
      const dt = last ? Math.min(48, now - last) : 16
      last = now
      const going = glideFrame(dt)
      // While you write, the line at the top covers what's above the question, so that one line is all that's left of it;
      // once the question goes up out of sight too, the line names it instead.
      const band = aboveRef.current
      const ask = document.querySelector('.st.now .st-ask')
      let cover = 0
      if (band && ask) {
        const natural = window.innerWidth < 1000 ? 50 : 58
        const qTop = Math.round(ask.getBoundingClientRect().top)
        band.dataset.q = qTop < natural - 8 ? '1' : '0'
        band.style.height = `${Math.max(natural, qTop - 6)}px`
        if (band.classList.contains('on')) cover = Math.max(natural, qTop - 6)
      }
      // The code fills the window under whatever of the app's header is still in sight.
      const dtEl = document.querySelector<HTMLElement>('.dt.flow')
      if (dtEl) dtEl.style.setProperty('--gap', `${Math.max(0, Math.round(dtEl.getBoundingClientRect().top))}px`)
      const again = () => {
        if (going) frame = requestAnimationFrame(paint)
      }
      const svg = threadRef.current
      const path = svg?.querySelector('path')
      const dots = svg?.querySelectorAll('circle')
      if (!svg || !path || !dots) return again()
      const hide = () => {
        path.setAttribute('d', '')
        dots.forEach((c) => c.setAttribute('cx', '-20'))
      }
      const box = document.querySelector('.vw-s')
      const hunks = box?.querySelector<HTMLElement>('.hunks') ?? null
      const flat = page.full || window.innerWidth < 1000
      if (lead.current.on !== hunks || flat) {
        if (lead.current.on instanceof HTMLElement) lead.current.on.style.transform = ''
        if (hunks) hunks.style.transform = ''
        lead.current.on = hunks
        lead.current.by = 0
      }
      if (!hot || flat) {
        hide()
        // With no link to be level with, the code goes back to its top.
        if (lead.current.by && hunks) {
          hunks.style.transform = ''
          lead.current.by = 0
        }
        return again()
      }
      const lines = box?.querySelectorAll('.ln.hot')
      const ln = lines?.[0]
      if (!box || !hunks || !lines || !ln) {
        hide()
        if (tries++ < 240 || going) frame = requestAnimationFrame(paint)
        return
      }
      tries = 0
      const key = hotKey(hot)
      const a = live.current.key === key && live.current.el?.isConnected
        ? live.current.el
        : document.querySelector(`[data-item="${currentRef.current}"] [data-ref="${CSS.escape(key)}"]`) ?? document.querySelector(`[data-ref="${CSS.escape(key)}"]`)
      const rects = a?.getClientRects()
      const r = rects?.[rects.length - 1]
      const seen = !!r && r.bottom > cover && r.top < window.innerHeight
      let moving = false
      if (!box.closest('.vw')?.matches(':hover')) {
        const b = box.getBoundingClientRect()
        const l = ln.getBoundingClientRect()
        const run = lines[lines.length - 1].getBoundingClientRect().bottom - l.top
        const want = Math.max(b.top + 10, Math.min(seen ? r.top + r.height / 2 - l.height / 2 : b.top + 90, b.bottom - 14 - run))
        const was = box.scrollTop - lead.current.by
        const goal = was + l.top - want
        // Near, it glides. Further than the pane can show, scrolling through everything
        // between says nothing: it fades in where it's going, from the way it's going.
        const far = lead.current.hot !== key && Math.abs(goal - was) > b.height * 0.35
        lead.current.hot = key
        if (far && !calmMotion()) box.animate?.([{ opacity: 0, transform: `translateY(${goal > was ? 18 : -18}px)` }, { opacity: 1, transform: 'none' }], { duration: 240, easing: 'cubic-bezier(.22, 1, .36, 1)' })
        const snap = calmMotion() || lead.current.shown !== shownKey || far
        lead.current.shown = shownKey
        const next = snap ? goal : was + (goal - was) * (1 - Math.exp(-dt / 150))
        moving = Math.abs(goal - next) > 0.5
        const to = moving ? next : goal
        box.scrollTop = Math.max(0, to)
        lead.current.by = Math.max(0, -to)
        hunks.style.transform = lead.current.by ? `translateY(${lead.current.by}px)` : ''
        if (to > 0 && Math.abs(box.scrollTop - to) > 1) moving = false
      }
      const l = ln.getBoundingClientRect()
      const b = box.getBoundingClientRect()
      const col = document.querySelector('.read-in')
      const lineY = l.top + l.height / 2
      if (!seen || !col || lineY < b.top - 2 || lineY > b.bottom) hide()
      else {
        const y0 = r.top + r.height / 2
        const x1 = col.getBoundingClientRect().right + 8
        const x2 = l.left + 2
        const mid = (x1 + x2) / 2
        path.setAttribute('d', `M${x1} ${y0} C${mid} ${y0} ${mid} ${lineY} ${x2} ${lineY}`)
        dots[0].setAttribute('cx', String(x1))
        dots[0].setAttribute('cy', String(y0))
        dots[1].setAttribute('cx', String(x2))
        dots[1].setAttribute('cy', String(lineY))
      }
      if (moving || going) frame = requestAnimationFrame(paint)
    }
    const on = () => {
      if (!frame) frame = requestAnimationFrame(paint)
    }
    kick.current = on
    on()
    window.addEventListener('scroll', on, { passive: true })
    window.addEventListener('resize', on)
    const box = document.querySelector('.vw-s')
    box?.addEventListener('scroll', on, { passive: true })
    // However long the code takes to come, it's drawn level with its link once it's there.
    const came = box && typeof MutationObserver !== 'undefined' ? new MutationObserver(on) : null
    if (box) came?.observe(box, { childList: true, subtree: true })
    return () => {
      cancelAnimationFrame(frame)
      window.removeEventListener('scroll', on)
      window.removeEventListener('resize', on)
      box?.removeEventListener('scroll', on)
      came?.disconnect()
    }
    // `hot` is `hotK`, and what's in a frame is read as it's drawn.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hotK, page.full, shownKey, codeWidth, glideFrame])

  // A link takes over only once you've rested on it, so crossing the words on
  // the way somewhere moves nothing, and it holds a while after you move off.
  const entering = useRef(0)
  const enter = (h: Hot, el: Element) => {
    if (window.innerWidth < 1000) return
    clearTimeout(leaving.current)
    clearTimeout(entering.current)
    entering.current = window.setTimeout(() => {
      live.current = { el, key: hotKey(h) }
      setHover(h)
      set({ zoom: page.zoom === 'tree' ? 'lines' : page.zoom, file: page.zoom === 'file' ? h.path : page.file })
    }, REST_ON_LINK)
  }
  const leave = () => {
    clearTimeout(entering.current)
    clearTimeout(leaving.current)
    leaving.current = window.setTimeout(() => setHover(null), LEAVE_LINK)
  }
  const pinIt = (h: Hot, el?: Element) => {
    clearTimeout(entering.current)
    if (el) live.current = { el, key: hotKey(h) }
    const same = pin && hotKey(pin) === hotKey(h)
    setPin(same && window.innerWidth >= 1000 ? null : h)
    set({
      drawer: true,
      zoom: page.zoom === 'tree' ? 'lines' : page.zoom,
      file: page.zoom === 'file' ? h.path : page.file,
    })
  }

  // The words of a part of the page, with its phrases and terms alive.
  const [explaining, setExplaining] = useState<Record<string, string>>({})
  const askIdeaRef = useRef<(name: string) => boolean>(() => false)
  // Where the link you reached for is: another with the same lines stays quiet.
  const reachedFrom = useRef(current)
  const marking = (itemId: string): Marking => ({
    phrase: (target, words) => {
      const h = hotOf(target)
      if (!h) return words
      const key = hotKey(h)
      return (
        <a
          href="#code"
          className={`rf${hot && hotKey(hot) === key && itemId === (hover || pin ? reachedFrom.current : current) ? ' hot' : ''}`}
          data-ref={key}
          onMouseEnter={(e) => {
            reachedFrom.current = itemId
            enter(h, e.currentTarget)
          }}
          onMouseLeave={leave}
          onFocus={(e) => {
            reachedFrom.current = itemId
            enter(h, e.currentTarget)
          }}
          onBlur={leave}
          onClick={(e) => {
            e.preventDefault()
            e.stopPropagation()
            reachedFrom.current = itemId
            pinIt(h, e.currentTarget)
          }}
        >
          {words}
        </a>
      )
    },
    term: (name) => (
      <button
        type="button"
        className={`tm${explaining[itemId] === name ? ' open' : ''}`}
        title={v.ideas.find((i) => i.name.toLowerCase() === name.toLowerCase())?.what}
        aria-expanded={explaining[itemId] === name}
        onClick={(e) => {
          e.stopPropagation()
          const idea = v.ideas.find((i) => i.name.toLowerCase() === name.toLowerCase())
          // On a choice you're writing about, it's asked in your notes, and explained there.
          if (askIdeaRef.current(idea?.name ?? name)) return
          const open = explaining[itemId] === name
          setExplaining((was) => ({ ...was, [itemId]: open ? '' : name }))
          if (!open && (!idea?.explanation || idea.explanation.state === 'failed') && !sent) void act.explain(name).catch(() => {})
        }}
      >
        {name}
      </button>
    ),
  })
  const said = (itemId: string, text: string) => (
    <MarkingContext.Provider value={marking(itemId)}>
      <Prose text={text} links="marked" />
    </MarkingContext.Provider>
  )
  const explanation = (itemId: string) => {
    const name = explaining[itemId]
    const idea = name ? v.ideas.find((i) => i.name.toLowerCase() === name.toLowerCase()) : undefined
    if (!name) return null
    return <Explained name={name} idea={idea} act={act} onShut={() => setExplaining((was) => ({ ...was, [itemId]: '' }))} />
  }

  // ---- what you write on each: kept here as it's written, and a choice's is saved a moment after.
  const noteHandle = useRef<WriterHandle | null>(null)
  const notebookText = useRef(new Map<string, string>())
  // What your agent found, put in a choice's page already: it's text of yours now, and never put in again.
  const placedRef = useRef(new Set<number>())
  const opened = useRef('')
  const saving = useRef(new Map<string, number>())
  const draftSaving = useRef(0)
  const draftSave = useRef<(() => void) | null>(null)
  const saveNow = useCallback(async (title: string, leaving = false) => {
    const timer = saving.current.get(title)
    if (timer === undefined) return
    clearTimeout(timer)
    saving.current.delete(title)
    await act.notes(title, notebookText.current.get(title) ?? '', leaving, [...placedRef.current]).catch(() => {})
    // Whichever `act` was current: only `id` matters to it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id])
  const keepNote = (s: Step, text: string) => {
    notebookText.current.set(s.title, text)
    if (s.kind !== 'choice') {
      // What you're writing on a correction, or a part it didn't follow, keeps itself until it's taught.
      const t = s.t
      if (!t || t.taught) return
      clearTimeout(draftSaving.current)
      const save = () => {
        draftSave.current = null
        void act.teach({ key: t.key, words: text, taught: false, target: t.skill.name }).catch(() => {})
      }
      draftSave.current = save
      draftSaving.current = window.setTimeout(save, 600)
      return
    }
    clearTimeout(saving.current.get(s.title))
    saving.current.set(s.title, window.setTimeout(() => void saveNow(s.title), 500))
  }
  useEffect(() => {
    const all = () => {
      [...saving.current.keys()].forEach((title) => void saveNow(title, true))
      // What's being written on a correction goes too, however soon the page is left.
      clearTimeout(draftSaving.current)
      draftSave.current?.()
    }
    const hidden = () => {
      if (document.hidden) all()
    }
    document.addEventListener('visibilitychange', hidden)
    window.addEventListener('pagehide', all)
    return () => {
      document.removeEventListener('visibilitychange', hidden)
      window.removeEventListener('pagehide', all)
      all()
    }
  }, [saveNow])
  const startOf = (s: Step) => {
    if (!s.a) return notebookText.current.get(s.title) ?? (s.t?.words ?? '')
    // What your agent found goes in as the page opens, or as it comes back (NotePage).
    return notebookText.current.get(s.title) ?? pageOf(s.a, s.ask, firstText(s.a) || (s.t?.taught ? s.t.words : ''))
  }
  /** What's yours on a step's page: on a choice, without what your agent wrote. */
  const yoursOf = (s: Step | undefined, text: string) => (s?.a ? yoursIn(text, agentLines(s.a, s.ask)) : text)

  // ---- what's past reads as a line each.
  const saidOf = (s: Step) => {
    if (sayings[s.id] != null) return sayings[s.id]
    if (s.t?.taught) return lineOf(s.t.words)
    const asks = s.a?.questions ?? []
    if (asks.length) return `? ${asks[asks.length - 1].question}`
    if (s.c ? !s.c.left : order.indexOf(s.id) >= passed) return ''
    return s.kind === 'caught' ? 'Only here' : 'No view'
  }
  const rect = (el: Element | null | undefined) => el?.getBoundingClientRect()
  const writtenLine = () => rect(document.querySelector('.st.now .cm-line'))
  const lineAt = (sid: string) => () => document.querySelector(`[data-item="${sid}"] .cs`)
  const pageAt = () => () => document.querySelector('.st.now .cm-line')

  // ---- saying what you think, and going on.
  /** Takes in what's written on a step: what's taught is what's selected, or all of it but your questions. False when it can't be. */
  const take = (s: Step): boolean => {
    const view = noteHandle.current?.view()
    if (!view || sent) return true
    const text = view.state.doc.toString()
    const sel = view.state.selection.main
    const chosen = sel.empty ? '' : view.state.sliceDoc(sel.from, sel.to).trim()
    // A ? asks only on a choice: elsewhere there's nothing to ask, and it's only words.
    const written = s.a ? yoursOf(s, text) : text.trim()
    if (s.a && chosen && onlyAgents(chosen, agentLines(s.a, s.ask))) {
      setBlocked('Change it to your own words to teach it.')
      return false
    }
    const words = chosen || written
    const t = s.t
    // What your agent suggested, or drafted, becomes yours once you've changed it.
    const own = words.replace(/\.$/, '').toLowerCase()
    if (s.a?.questions.some((q) => words && q.suggests?.toLowerCase().includes(own)) || (words && t?.draft && t.draft.replace(/\.$/, '').toLowerCase() === own)) {
      setBlocked('Change it to your own words to teach it.')
      return false
    }
    setBlocked('')
    if (s.a) {
      for (const line of text.split('\n')) {
        const m = /^\s*\?\s*(\S.*)$/.exec(line)
        if (m && !s.a.questions.some((q) => q.question.trim().toLowerCase() === m[1].trim().toLowerCase()) && !v.ideas.some((i) => ideaQuestion(i.name) === m[1].trim())) void act.look(s.a.n, m[1].trim()).catch(() => {})
      }
      void saveNow(s.title)
    }
    if (t) {
      const canTeach = words && saysSomething(words)
      if (canTeach && (chosen || text !== opened.current || !t.taught)) {
        void act.teach({ key: t.key, words, taught: true, target: t.skill.new ? (t.skill.name || 'new') : t.skill.name }).catch(() => {})
        if (s.c?.left) void act.leave(s.c.id, false).catch(() => {})
      } else if (!words && t.taught) {
        void act.teach({ key: t.key, words: '', taught: false, target: null }).catch(() => {})
      }
      if (!words && s.c && !s.c.left) void act.leave(s.c.id, true).catch(() => {})
      const asks = s.a ? text.split('\n').filter((l) => /^\s*\?/.test(l)) : []
      setSayings((was) => ({ ...was, [s.id]: words ? lineOf(words) : asks.length ? asks[asks.length - 1].trim() : s.kind === 'caught' ? 'Only here' : 'No view' }))
    }
    // Taken in, it's settled: a draft save after it would undo it.
    clearTimeout(draftSaving.current)
    draftSave.current = null
    return true
  }
  const moveOn = () => {
    clearTimeout(draftSaving.current)
    draftSave.current = null
    const n = Math.min(order.length - 1, at + 1)
    setAt(n)
    setPassed(n)
    set({ zoom: 'lines' })
    const keys = order.slice(0, n).flatMap((x) => byId.get(x)?.t?.key ?? [])
    void act.reach(n, keys).catch(() => {})
  }
  const backToPlace = (keep: boolean) => {
    const s = editing ? byId.get(editing) : undefined
    if (s && keep) {
      if (!take(s)) return
      fly(lineOf(yoursOf(s, noteHandle.current?.value() ?? '')), writtenLine(), lineAt(s.id), [18, 15])
    }
    if (s && !keep) {
      notebookText.current.set(s.title, opened.current)
      if (s.kind === 'choice') keepNote(s, opened.current)
    }
    setEditing(null)
  }
  const done = () => {
    if (editing) return backToPlace(true)
    if (!step) return
    if (!take(step)) return
    fly(lineOf(yoursOf(step, noteHandle.current?.value() ?? '')), writtenLine(), lineAt(step.id), [18, 15])
    notebookText.current.set(step.title, noteHandle.current?.value() ?? '')
    moveOn()
  }
  const open = (sid: string) => {
    if (sid === editing) return
    if (sid === place) return backToPlace(true)
    const s = byId.get(sid)
    if (!s) return
    if (editing) {
      const was = byId.get(editing)
      if (was && !take(was)) return
    }
    const words = startOf(s)
    fly(lineOf(words) || saidOf(s), rect(document.querySelector(`[data-item="${sid}"] .cs`)), pageAt(), [15, 18])
    setEditing(sid)
    set({ zoom: 'lines', drawer: false })
  }
  /** A row on the ending opens what it's about: by click, or by Enter or Space from the keyboard. */
  const rowTo = (sid: string) => ({
    role: 'button' as const,
    tabIndex: 0,
    onClick: () => open(sid),
    onKeyDown: (e: KeyEvent) => {
      if (e.key !== 'Enter' && e.key !== ' ') return
      e.preventDefault()
      open(sid)
    },
  })
  const endHere = () => {
    if (editing) {
      const was = byId.get(editing)
      if (was && !take(was)) return
      setEditing(null)
    } else if (step && noteHandle.current?.value() !== opened.current && !take(step)) return
    // What you hadn't touched stays unanswered, as you left it.
    setAt(order.length - 1)
  }
  const stepBy = useCallback((by: number) => {
    if (page.zoom === 'file' || page.full) {
      const was = filesOrder.findIndex((f) => f.path === page.file)
      const next = filesOrder[(was + by + filesOrder.length) % filesOrder.length]
      if (next) set({ zoom: 'file', file: next.path })
      setPin(null)
      setHover(null)
      return
    }
    const ids = order.slice(0, at + 1).filter((x) => x !== STOP && x !== END)
    const here = ids.indexOf(current)
    const to = ids[here < 0 ? (by < 0 ? ids.length - 1 : -1) : here + by]
    if (to) return open(to)
    if (by < 0 && here === 0) setTopOpen(true)
    // What's read as it's called.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [page, filesOrder, order, at, current, editing, place])
  const skillOptions = useMemo<SkillTarget[]>(() => [
    ...v.skills,
    ...(step?.t && step.t.skill.name !== 'new' && !v.skills.some((s) => s.name === step.t?.skill.name) ? [step.t.skill] : []),
    { name: 'new', title: 'a new skill', new: true },
  ], [v.skills, step])
  const changeSkill = () => {
    const t = step?.t
    if (!t || sent || !skillOptions.length) return
    const next = skillOptions[(skillOptions.findIndex((s) => s.name === t.skill.name) + 1) % skillOptions.length]
    void act.teach({ key: t.key, words: t.words, taught: t.taught, target: next.name }).catch(() => {})
  }
  const onlyHere = () => {
    if (!step?.c) return
    noteHandle.current?.view()?.dispatch({ changes: { from: 0, to: noteHandle.current?.value().length ?? 0, insert: '' } })
    done()
  }
  const send = () => {
    if (sending || updating || sent) return
    setSending(true)
    void act.send().catch(() => {}).finally(() => setSending(false))
  }
  const [sending, setSending] = useState(false)

  /** Your agent's draft, put on the page to start from: yours to change before it's taught. */
  const startFrom = (words: string) => {
    const view = noteHandle.current?.view()
    if (!view || !words) return
    const end = view.state.doc.length
    const lead = end ? '\n\n' : ''
    view.dispatch({ changes: { from: end, insert: lead + words }, selection: { anchor: end + lead.length + words.length }, scrollIntoView: true, userEvent: 'input' })
    view.focus()
  }

  // ---- an idea named in what you're on is asked about in your notes, and explained there.
  askIdeaRef.current = (name) => {
    if (!step?.a || sent) return false
    const line = `? ${ideaQuestion(name)}`
    const view = noteHandle.current?.view()
    if (!view) return false
    if (!view.state.doc.toString().includes(line)) {
      const end = view.state.doc.length
      const insert = `${end ? '\n\n' : ''}${line}`
      view.dispatch({ changes: { from: end, insert }, selection: { anchor: end + insert.length }, scrollIntoView: true, userEvent: 'input' })
    }
    view.focus()
    return true
  }

  // More work handed over while you're in this one: it waits till you want it.
  const [moreCame, setMoreCame] = useState<string | null>(null)
  const updatingRef = useRef(updating)
  updatingRef.current = updating
  useEffect(() => {
    // A moment later, as more on this same work brings this one up to date instead.
    const on = (e: Event) => {
      const to = (e as CustomEvent<string>).detail
      setTimeout(() => {
        if (!updatingRef.current) setMoreCame(to)
      }, 500)
    }
    window.addEventListener('kelve-more-work', on)
    return () => window.removeEventListener('kelve-more-work', on)
  }, [])

  // ---- a key for everything: a letter alone, or with Option while writing.
  const flowKeys = useRef<(e: KeyboardEvent) => void>(() => {})
  flowKeys.current = (e) => {
    if (e.defaultPrevented) return
    const typing = e.target instanceof Element && !!e.target.closest('input, textarea, select, [contenteditable="true"]')
    // ⌘↵ goes on from anywhere on the page, as it does from the page you write on.
    if ((e.metaKey || e.ctrlKey) && e.key === 'Enter' && !e.altKey) {
      if (typing || !step || (place === END && !editing) || page.full) return
      e.preventDefault()
      return done()
    }
    if (e.metaKey || e.ctrlKey) return
    if ((e.code === 'Minus' || e.code === 'Equal') && !typing && !page.full && window.innerWidth >= 1000) {
      e.preventDefault()
      return setWidth('code', Math.max(340, Math.min(codeWidth + (e.code === 'Minus' ? -40 : 40), window.innerWidth - 420)))
    }
    if (e.key === 'Escape' && editing && !page.full) {
      e.preventDefault()
      return backToPlace(false)
    }
    if (e.key === 'Escape' && writingRef.current && !page.full) {
      e.preventDefault()
      return write(false)
    }
    const { key, held } = keyOf(e)
    if (e.altKey && !held) return
    if (!held && typing) return
    if (e.target instanceof Element && e.target.closest('button, a') && (key === 'Enter' || key === ' ')) return
    const onStop = place === STOP && !editing
    const onEnd = place === END && !editing
    if (key === 'Enter' || key === ' ') {
      if (onStop) moveOn()
      else if (onEnd && key === 'Enter') send()
      else if (key === 'Enter') noteHandle.current?.focus()
      else return
    } else if (key === 'e' && !onEnd) endHere()
    else if (key === 'k' && step) changeSkill()
    else if (key === 'o' && step?.c) onlyHere()
    else if (key === 's' && onEnd) send()
    else if (key === 'w' && !steps.length && !v.askedHow && !sent) void act.askHow().catch(() => {})
    else return
    e.preventDefault()
  }
  useEffect(() => {
    const on = (e: KeyboardEvent) => flowKeys.current(e)
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [])

  // ---- what the foot says ⌘↵ will do, as it changes.
  const footRef = useRef<HTMLButtonElement>(null)
  const mood = useCallback(() => {
    const el = footRef.current
    const view = noteHandle.current?.view()
    if (!el || !view) return
    const text = view.state.doc.toString()
    const sel = view.state.selection.main
    const lines = (stepRef.current?.a ? `${yoursOf(stepRef.current, text)}\n${text.split('\n').filter((l) => /^\s*\?/.test(l)).join('\n')}` : text).split('\n')
    const has = lines.some((l) => l.trim() && (currentKind.current !== 'choice' || !/^\s*\?/.test(l)))
    // A question already asked, or an idea being explained, is placed: what's left to do is go on.
    const asking = currentKind.current === 'choice' && lines.some((l) => {
      const m = /^\s*\?\s*(\S.*)$/.exec(l)
      return m && !knownRef.current.has(m[1].trim().replace(/\s+/g, ' ').toLowerCase())
    })
    el.dataset.m = editingRef.current ? 'edit' : !sel.empty ? 'sel' : !text.trim() ? (currentKind.current === 'caught' ? 'only' : 'empty') : has ? 'text' : asking ? 'ask' : 'empty'
  }, [])
  const editingRef = useRef(editing)
  editingRef.current = editing
  const stepRef = useRef(step)
  stepRef.current = step
  const currentKind = useRef(step?.kind)
  currentKind.current = step?.kind
  const knownRef = useRef(new Set<string>())
  knownRef.current = new Set([...(step?.a?.questions ?? []).map((q) => q.question), ...v.ideas.map((i) => ideaQuestion(i.name))].map((q) => q.trim().replace(/\s+/g, ' ').toLowerCase()))
  useLayoutEffect(() => {
    opened.current = step ? startOf(step) : ''
    setBlocked('')
    // What it opened with, each time it's opened.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [current])
  useEffect(() => {
    document.addEventListener('selectionchange', mood)
    return () => document.removeEventListener('selectionchange', mood)
  }, [mood])
  useEffect(() => {
    requestAnimationFrame(mood)
  })

  const noteActs: NotebookActs = {
    ask: (n, question) => act.look(n, question),
    forget: (n, research) => act.forget(n, research),
    explain: (idea) => act.explain(idea),
    know: (idea) => act.know(idea),
  }
  const nth = step ? steps.indexOf(step) : -1
  const placeholder = step?.kind === 'caught' ? 'What should I do every time?' : step?.a ? (nth === 1 ? 'In your own words, or start a line with ? to ask me first' : 'In your own words') : 'In your own words'
  // A phrase on a choice's page leads to its code as it does anywhere: resting on it moves the code beside.
  const overPage = (e: React.MouseEvent, on: boolean) => {
    const el = (e.target as Element).closest?.('.nb-rf[data-ref]')
    const h = el ? hotOf(el.getAttribute('data-ref') ?? '') : null
    if (!el || !h || !step) return
    if (on) {
      reachedFrom.current = step.id
      enter(h, el)
    } else leave()
  }
  const writer = step && (
    <div className="w-at" onMouseOver={(e) => overPage(e, true)} onMouseOut={(e) => overPage(e, false)}>
      <NotePage
        key={step.id}
        a={step.a ?? null}
        ask={step.a ? step.ask : undefined}
        placed={placedRef.current}
        onTerm={(name) => {
          const idea = v.ideas.find((i) => i.name.toLowerCase() === name.toLowerCase())
          if (askIdeaRef.current(idea?.name ?? name)) return
          setExplaining((was) => ({ ...was, [step.id]: was[step.id] === name ? '' : name }))
          if ((!idea?.explanation || idea.explanation.state === 'failed') && !sent) void act.explain(name).catch(() => {})
        }}
        title={step.title}
        value={startOf(step)}
        placeholder={placeholder}
        ideas={v.ideas}
        acts={noteActs}
        handle={noteHandle}
        // On a phone, a choice's page arrives to be read: Android shows every mark while the caret's in it.
        autoFocus={!page.full && page.zoom === 'lines' && !(step.a && window.innerWidth < 1000)}
        onChange={(text) => {
          keepNote(step, text)
          // The first letter starts writing; every letter after keeps the line you're on in place.
          const yours = typed.current
          typed.current = false
          if (!text.trim()) setFree(false)
          else if (yours) write(true)
          fit()
          mood()
          requestAnimationFrame(typewriter)
        }}
        onCommit={done}
        onLeave={() => {
          // Esc: out of full width first, then out of what you went back to, then back to reading.
          if (page.full) set({ full: false })
          else if (editing) backToPlace(false)
          else {
            write(false)
            noteHandle.current?.view()?.contentDOM.blur()
          }
        }}
      />
      {blocked && <p className="nb-hint" role="alert">{blocked}</p>}
      {step.kind === 'caught' && step.t?.draft && !step.t.taught && (
        <div className="nb-found st-draft">
          <p className="nb-from">What I’d do</p>
          <Prose text={step.t.draft} />
          <div className="nb-ans-acts">
            <button type="button" className="nb-q-a" onClick={() => startFrom(step.t?.draft ?? '')}>Start from what I’d do</button>
          </div>
        </div>
      )}
      <div className="only-touch">
        <button type="button" onClick={() => noteHandle.current?.view()?.dispatch({ changes: { from: 0, to: noteHandle.current?.value().length ?? 0, insert: '' } })}>{step.kind === 'caught' ? 'Only here' : 'No view'}</button>
        <button type="button" onClick={done}>Done</button>
        {!sent && step.t && <button type="button" onClick={changeSkill}>Change skill: {step.t.skill.title}</button>}
        {!sent && <button type="button" onClick={endHere}>End here</button>}
      </div>
    </div>
  )

  // In the day's sitting: the work each choice came from, by its place on the page.
  const works = new Map((v.sitting?.order ?? []).map((o) => [o.id, o.from]))
  const taught = allTaught(v)
  const answered = (s: Step) => !!(s.t?.taught || s.a?.questions.length)
  const noView = steps.filter((s) => !answered(s) && (s.c ? s.c.left : order.indexOf(s.id) < passed))
  const notReached = steps.filter((s) => !answered(s) && !s.c && order.indexOf(s.id) >= passed).length
  const asks = steps.flatMap((s) => (s.a?.questions ?? []).map((q) => ({ s, q })))
  const followedParts = v.used.filter((u) => u.followed === 'followed')
  const nothing = !steps.length
  const showEnd = place === END && !editing
  // Each decision and choice beside its first line, in the whole file.
  const note = (n: DiffNote) => {
    const a = v.approach.find((x) => x.n === n.n)
    const itemId = `a${n.n}`
    return (
      <div className={`nt${current === itemId ? ' cur' : ''}`}>
        <button type="button" className="nt-t" onClick={() => open(itemId)}><span className="pixel" aria-hidden="true" />{n.title}</button>
        {a?.teaching?.taught && <span className="nt-w">Taught</span>}
      </div>
    )
  }
  // What adding lines would add, right now.
  const adding = step ? (pick ?? pin ?? step.refs[0] ?? step.own[0] ?? null) : null
  const addLabel = adding ? `Add ${adding.from === adding.to ? `line ${adding.from}` : `lines ${adding.from} to ${adding.to}`} to your notes` : null
  const addLines = () => {
    if (!adding || !step) return
    void linesOf(from, local, adding).then((got) => {
      if (got) noteHandle.current?.insertCode(got.code, got.lang, got.label)
      noteHandle.current?.focus()
      window.getSelection()?.removeAllRanges()
      setPick(null)
    })
  }

  return (
    <div className={`dt flow${page.full ? ' wide' : ''}${showEnd ? ' ending' : ''}`} style={widths.code ? { gridTemplateColumns: `minmax(0, 1fr) ${codeWidth}px` } : undefined}>
      <main className="rd" onMouseDown={(e) => {
        // A click above what you're writing goes back to reading.
        if (writingRef.current && e.target instanceof Element && !e.target.closest('.st.now .w-at, .above')) write(false)
      }}>
        {step && !showEnd && (
          <button type="button" ref={aboveRef} className={`above${writing && !free && !page.full ? ' on' : ''}`} tabIndex={writing && !free ? 0 : -1} onClick={() => write(false)}>
            <span aria-hidden="true">↑</span>
            <span className="ab-t">{step.title.replaceAll('`', '')}</span>
            <span className="ab-q">{step.ask}</span>
          </button>
        )}
        <div className="read-in">
          {updating && <p className="db-updating">I’m bringing this up to date. Carry on: what you’ve done stays.</p>}
          {v.example && <p className="db-example">An example to try. Nothing here changes your skills.</p>}
          {v.follows && <p className="db-example">Since you read <a href={hrefOf(`debrief/${v.follows.id}`, example)}>{v.follows.title}</a>, this is what’s new.</p>}
          <header className={`sum-h${at > 0 && !topOpen ? ' past' : ''}`} data-item="top">
            <button type="button" className="colline" onClick={() => setTopOpen(true)}><b>{v.title}</b></button>
            <div className="fullw"><div className="fullin">
              <h1>{v.title}</h1>
              <div className="sum">{said('top', v.did)}</div>
              {explanation('top')}
            </div></div>
          </header>

          {order.slice(0, at + 1).map((x) => {
            if (x === END) return null
            if (x === STOP) {
              return editing || place !== STOP ? null : (
                <section key={x} className="st now" data-item="stop">
                  <div className="fullw"><div className="fullin">
                    <p className="st-p">{stop?.words}</p>
                    <div className="st-go">
                      <button type="button" className="pa strong" onClick={moveOn}>Go on<Key k="Enter" /></button>
                      <button type="button" className="pa" onClick={endHere}>Leave them<Key k="e" /></button>
                    </div>
                  </div></div>
                </section>
              )
            }
            const s = byId.get(x)
            if (!s) return null
            const now = x === current && !showEnd
            return (
              <section key={x} className={`st ${now ? 'now' : 'past'}`} data-item={x}>
                <button type="button" className="colline" tabIndex={now ? -1 : 0} onClick={() => open(x)}><b>{s.title.replaceAll('`', '')}</b><span className="cs">{saidOf(s)}</span></button>
                <div className="fullw"><div className="fullin">
                  {works.has(x) ? <FromWork from={works.get(x) ?? []} /> : s.c?.from != null && <p className="st-from">From your last piece of work{s.c.from ? `: ${s.c.from}` : ''}</p>}
                  {s.a ? (
                    // A choice is one page: its question, why and ways into a rule are the start of it.
                    <>
                      {/* The question is the page's first line, not a heading of the page's own: the choice keeps its name for whoever reads by headings. */}
                      <h3 className="sr-only">{s.title.replaceAll('`', '')}</h3>
                      <div className="st-ask st-page">{now ? writer : <p className="st-t">{s.ask}</p>}</div>
                      {explanation(x)}
                    </>
                  ) : (
                    <>
                      <h3 className="st-t"><TitleWords text={s.title} /></h3>
                      {s.why && <div className="st-p">{said(x, s.why)}</div>}
                      {s.could && <div className="st-p quiet">{said(x, s.could)}</div>}
                      {explanation(x)}
                      <div className="st-ask"><Agent move="idle"><p className="ask-q">{s.ask}</p></Agent></div>
                    </>
                  )}
                  {now && s.kind === 'caught' && !sent && (
                    <div className="st-go st-either">
                      <button type="button" className="pa" onClick={onlyHere}>Only here<Key k="o" /></button>
                      <button type="button" className="pa strong" onClick={() => noteHandle.current?.focus()}>Every time<Key k="Enter" /></button>
                    </div>
                  )}
                  {now && !s.a && writer}
                </div></div>
              </section>
            )
          })}

          {showEnd && (
            <section className="fin2" data-item="end">
              {nothing ? (
                <>
                  <p className="fi">{v.askedHow ? 'I looked again, and there’s nothing here worth teaching.' : 'Nothing to teach this time: I made no choice here you’d have a view on.'}</p>
                  {!v.askedHow && !sent && <button type="button" className="pa strong" onClick={() => void act.askHow().catch(() => {})}>Ask what else I chose<Key k="w" /></button>}
                </>
              ) : (
                <>
                  <h2 className="sm-t">{sent ? 'Sent to your agent' : taught.length ? 'What you taught me' : 'Nothing taught this time'}</h2>
                  {steps.filter((s) => s.t?.taught).map((s) => (
                    <div key={s.id} className="endr" {...rowTo(s.id)}>
                      <Words text={s.t?.words ?? ''} />
                      <span>In {s.t?.skill.name === 'new' ? 'a new skill' : `${s.t?.skill.new ? 'a new' : 'your'} ${s.t?.skill.title} skill`}.</span>
                    </div>
                  ))}
                  {asks.map(({ s, q }) => (
                    <div key={q.id} className="endr quietly" {...rowTo(s.id)}>
                      <p className="y">? {q.question}</p>
                      <span>{q.markdown ? 'I looked into this.' : 'I’ll answer next time I work.'}</span>
                    </div>
                  ))}
                  {noView.map((s) => (
                    <div key={s.id} className="endr quietly" {...rowTo(s.id)}>
                      <p className="y">{s.title.replaceAll('`', '')}</p>
                      <span>{s.kind === 'caught' ? 'Only here, so I don’t carry it on.' : 'No view, so I carry on as I am.'}</span>
                    </div>
                  ))}
                  {notReached > 0 && !v.sitting && <p className="fi">You didn’t get to {notReached === 1 ? 'the last one' : `${notReached} more`}. Nothing is taught from {notReached === 1 ? 'it' : 'them'}, and the work doesn’t change.</p>}
                  {taught.length > 0 && !sent && <p className="fi">That’s {taught.length === 1 ? 'one thing' : `${taught.length} things`} a standard agent was never told.</p>}
                  {v.onSend.filter((o) => !o.text.startsWith('Nothing goes into') && !(sent && (o.kind === 'skill' || o.kind === 'newSkill') && v.became.some((p) => p.placed))).map((o) => (
                    <p key={o.text} className="fi">{o.text}{sent && o.action && o.to && o.to !== `debrief/${v.id}` && <> <a className="pa" href={hrefOf(o.to, example)}>{o.action}</a></>}</p>
                  ))}
                </>
              )}
              {sent && <TaughtCheck v={v} act={act} example={example} />}
              {!sent && <button type="button" className="send" disabled={sending || updating} onClick={send}><span>{taught.length ? 'Send to your agent' : 'Done with this'}</span><Key k="s" /></button>}
              {followedParts.length > 0 && (
                <div className="held" data-item="held">
                  <h3>What held from your skills</h3>
                  {followedParts.map((u) => (
                    <div key={`${u.skill.name}:${u.heading}`} className="us">
                      <p>{u.heading} <span className="of">{u.skill.title}.</span></p>
                      {u.how && <div className="of ofr">{said('held', u.how)}</div>}
                    </div>
                  ))}
                </div>
              )}
            </section>
          )}
        </div>
      </main>

      {!showEnd && !page.full && (
        <div className="foot">
          {step && (
            <button ref={footRef} type="button" className="done" data-m="empty" onClick={done}>
              <span className="dw dw-empty">Next</span><span className="dw dw-only">Only here</span><span className="dw dw-text">Teach this</span><span className="dw dw-ask">Ask this</span><span className="dw dw-sel">Teach these words</span><span className="dw dw-edit">Keep this</span>
              <kbd aria-hidden="true" data-w={COMMIT}>{COMMIT}</kbd>
            </button>
          )}
          {!sent && <button type="button" onClick={endHere}>End here<Key k="e" /></button>}
          {!sent && step?.c && <button type="button" onClick={onlyHere}>Only here<Key k="o" /></button>}
          {!sent && step?.t && <button type="button" onClick={changeSkill}>Change skill: {step.t.skill.title}<Key k="k" /></button>}
          {v.sitting && step && <span className="cnt">{steps.indexOf(step) + 1} of {steps.length}</span>}
        </div>
      )}

      <Viewer
        from={from}
        local={local}
        change={whole}
        item={item}
        hot={hot}
        refs={item?.refs ?? []}
        zoom={page.zoom}
        file={page.file ?? (page.zoom === 'file' ? (hot?.path ?? item?.view[0]?.path ?? filesOrder[0]?.path ?? null) : null)}
        full={page.full}
        drawer={page.drawer}
        addLabel={null}
        canAdd={!!addLabel && !!step}
        back={step && page.zoom === 'file' ? { label: `Back to ${step.title}`, go: () => set({ full: false, zoom: 'lines' }) } : null}
        onZoom={(z) => {
          const file = hot?.path ?? page.file ?? item?.view[0]?.path ?? filesOrder[0]?.path ?? null
          set({ zoom: z, file: z === 'file' ? file : page.file })
          if (z === 'tree') {
            setHover(null)
            setPin(null)
          }
        }}
        onFile={(path, line) => {
          set({ zoom: 'file', file: path, drawer: true })
          setHover(null)
          setPick(null)
          setPin(line ? { path, from: line, to: line } : null)
        }}
        onFull={(full) => set({ full, zoom: full && page.zoom !== 'file' ? 'file' : page.zoom, file: page.file ?? hot?.path ?? item?.view[0]?.path ?? filesOrder[0]?.path ?? null })}
        onDrawer={(drawer) => set({ drawer })}
        onStep={stepBy}
        onHover={(h) => {
          // Selecting lines, nothing else moves under the mouse.
          if (selecting.current || pick) return
          clearTimeout(leaving.current)
          if (h) setHover(h)
          else leave()
        }}
        onPin={(h) => pinIt(h)}
        onAdd={addLines}
        onCopy={() => {
          void navigator.clipboard?.writeText(location.href).then(() => {
            setCopied(true)
            setTimeout(() => setCopied(false), 1600)
          }, () => {})
        }}
        copied={copied}
        note={note}
        works={v.sitting ? Object.fromEntries(v.sitting.works.map((w) => [w.key, w.title])) : undefined}
        grip={<Grip width={codeWidth} set={(w) => setWidth('code', w)} label="The width of the code" />}
        selAdd={pick && step ? addLabel : null}
      />
      {/* One name selected: adding it sits with what you can do with a name, beside it. */}
      {pick && step && addLabel && !selectedWord() && (
        <button
          type="button"
          className="btn btn-s btn-sm sel-add"
          style={{ left: Math.max(12, Math.min(pick.x - 40, window.innerWidth - 340)), top: pick.y > window.innerHeight - 70 ? pick.y - 48 : pick.y + 14 }}
          aria-keyshortcuts="i"
          onMouseDown={(e) => {
            e.preventDefault()
            addLines()
          }}
        >
          {addLabel}<Key k="i" />
        </button>
      )}
      {moreCame && (
        <div className="more-came" role="status">
          <span>Your agent handed over more work.</span>
          <a href={moreCame}>Open it</a>
          <button type="button" onClick={() => setMoreCame(null)}>Not now</button>
        </div>
      )}
      <svg id="thread" ref={threadRef} aria-hidden="true"><path /><circle r="2.5" cx="-20" cy="-20" /><circle r="2.5" cx="-20" cy="-20" /></svg>
    </div>
  )
}

/** Your agent's words: ordinary text. The character isn't in a debrief: the page is about your work. */
function Agent({ className, children }: { move?: 'idle' | 'happy' | 'wave' | 'sleep'; className?: string; children: ReactNode }) {
  return (
    <div className="ag">
      <div className={`ag-t${className ? ` ${className}` : ''}`}>{children}</div>
    </div>
  )
}

/** What the person wrote, reading back: a code block's label shows above it. */
function Words({ text }: { text: string }) {
  const nodes = useMemo(() => parse(text), [text])
  return (
    <div className="wds pcol">
      {nodes.map((n, i) =>
        n.type === 'code' && n.meta ? (
          <div key={i} className="cb"><div className="cb-l">{n.meta}</div>{block(n, String(i), false)}</div>
        ) : n.type === 'code' ? (
          <div key={i} className="cb">{block(n, String(i), false)}</div>
        ) : (
          block(n, String(i), false)
        ),
      )}
    </div>
  )
}

/** Whether words can be taught: there's something said, not only code. */
const saysSomething = (words: string) => words.replace(/```[\s\S]*?(```|$)/g, '').trim().length > 0

function Tell({ children, onNever }: { children: ReactNode; onNever: () => void }) {
  const [copied, setCopied] = useState(false)
  return (
    <Agent move="sleep">
      {children}
      <div className="pacts">
        <button type="button" className="pa" onClick={() => { void navigator.clipboard?.writeText('Do kelve’s jobs').then(() => setCopied(true), () => {}) }}>{copied ? 'Copied' : 'Copy'}</button>
        <button type="button" className="pa" onClick={onNever}>Never mind</button>
      </div>
    </Agent>
  )
}

function Explained({ name, idea, act, onShut }: { name: string; idea: IdeaView | undefined; act: Act; onShut: () => void }) {
  const e = idea?.explanation
  if (e?.state === 'ready' && e.markdown) {
    return (
      <Agent move="idle">
        <Prose text={e.markdown} />
        <div className="pacts"><button type="button" className="pa" onClick={() => { void act.know(idea?.name ?? name).catch(() => {}); onShut() }}>I know this</button></div>
      </Agent>
    )
  }
  if (e?.state === 'failed') return <Agent move="idle"><p>I couldn’t explain this. Try again later.</p></Agent>
  return <Tell onNever={onShut}><p><JobsNow me later={`I’ll explain ${name} next time I work, from your own code.`} soon={`I’ll explain ${name} in a moment, from your own code: I’m doing kelve’s jobs as they come.`} /></p></Tell>
}

const couldHave = (list: string[]) => {
  if (!list.length) return ''
  const last = list[list.length - 1]
  const rest = list.slice(0, -1)
  return `I could have ${rest.length ? `${rest.join(', ')}, or ${last}` : last}.`
}

function TitleWords({ text }: { text: string }) {
  const nodes = useMemo(() => parse(text), [text])
  const first = nodes[0]
  if (first?.type !== 'paragraph') return <>{text}</>
  return <>{first.children.map((c, i) => (c.type === 'inlineCode' ? <code key={i} className="ic">{c.value}</code> : 'value' in c ? <span key={i}>{c.value}</span> : null))}</>
}
