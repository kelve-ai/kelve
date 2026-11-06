// A debrief, as one document with its code on the facing page (boards
// DebriefTeach, DebriefTeachStates, DebriefTeachSent and DebriefTeachPhone, and
// DebriefWriting while it's written). Two jobs on one page: accept or change
// what your agent did, a change redoing the work and nothing more; and look at
// how it went about it, learn what you want to, and teach it, which is where
// skills come from. Nothing in the flow is a form: you click and write, in the
// column, and an action is plain text. Each phrase leads to its lines.

import { type ReactNode, type RefObject, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { CaughtView, DebriefChangeView, DebriefView, DecisionChoice, DecisionView, DiffNote, HomeView, IdeaView, ItemLines, SendLine, SkillsView, SkillTarget, SkillView, TeachingView, UsedPart } from '../api/types'
import { post } from '../api/client'
import { agreeRestIn, decideIn, exampleChange, exampleDebrief, explainIn, knowIn, leaveIn, lookIn, sendIn, takeBackIn, teachIn } from '../example/debriefs'
import { hrefOf } from '../routes'
import { useLoad } from '../useLoad'
import { Character } from '../ui/Character'
import { Spinner, useToast } from '../ui/kit'
import { block, MarkingContext, type Marking, parse, Prose } from '../ui/markdown'
import { type Pixel, PixelIcon } from '../ui/PixelIcon'
import { Writer, type WriterHandle } from '../ui/Writer'
import { START_NOW } from '../agentList'
import { filesInOrder, type Hot, hotKey, linesOf, type ViewItem, Viewer, type Zoom } from './Viewer'

const params = () => new URLSearchParams(location.hash.split('?')[1] ?? '')

/**
 * What the page does with what's in it: through kelve, or, in the example,
 * on the page alone.
 */
type Act = {
  decide: (n: number, choice: DecisionChoice | null, note?: string) => Promise<void>
  look: (n: number, question: string) => Promise<void>
  agreeRest: () => Promise<void>
  explain: (idea: string) => Promise<void>
  know: (idea: string) => Promise<void>
  teach: (t: { key: string; words: string; taught: boolean; redo: boolean; target: string | null }) => Promise<void>
  leave: (candidate: number, left: boolean) => Promise<void>
  takeBack: (key: string) => Promise<void>
  send: () => Promise<void>
  again: () => Promise<void>
}

export function Debrief({ id, example }: { id: string; example?: boolean }) {
  const local = example || id === 'example'
  const loaded = useLoad<DebriefView>(local ? null : `/api/debriefs/${id}`, ['debriefs', 'spec'])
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
        decide: async (n, choice, note) => setMock((m) => m && decideIn(m, n, choice, note)),
        look: async (n, q) => setMock((m) => m && lookIn(m, n, q)),
        agreeRest: async () => setMock((m) => m && agreeRestIn(m)),
        explain: async (idea) => setMock((m) => m && explainIn(m, idea)),
        know: async (idea) => setMock((m) => m && knowIn(m, idea)),
        teach: async (t) => setMock((m) => m && teachIn(m, t)),
        leave: async (c, left) => setMock((m) => m && leaveIn(m, c, left)),
        takeBack: async (key) => setMock((m) => m && takeBackIn(m, key)),
        send: async () => {
          setMock((m) => m && sendIn(m))
          setJustSent(true)
        },
        again: async () => {},
      }
    : {
        decide: (n, choice, note) => through('decide', { n, choice, note: note ?? null })(),
        look: (n, question) => through('look', { n, question })(),
        agreeRest: through('agree-rest'),
        explain: (idea) => through('explain', { idea })(),
        know: (idea) => through('know', { idea })(),
        teach: (t) => through('teach', t)(),
        leave: (candidate, left) => through('leave', { candidate, left })(),
        takeBack: (key) => through('take-back', { key })(),
        send: async () => {
          await through('send')()
          setJustSent(true)
        },
        again: through('again'),
      }

  if (!v) {
    if (loaded.error) return <Gone said={loaded.error} example={example} />
    return <div className="db" aria-busy="true" />
  }
  if (v.state === 'waiting' || v.state === 'writing') return <Writing v={v} example={example} />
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
      <div className="db-writing-char"><Character size={150} move={queued ? 'idle' : 'work'} /></div>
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
      <div className="db-writing-char"><Character size={150} move="idle" /></div>
      {toast}
    </div>
  )
}

// ---------------------------------------------------------------- sent

const TILE: Record<SendLine['kind'], Pixel> = { redo: 'debrief', skill: 'skill', newSkill: 'skill', research: 'small', open: 'small' }

/** All that was taught from a debrief, with where it's from. */
function allTaught(v: DebriefView): TeachingView[] {
  return [
    ...v.approach.flatMap((d) => (d.teaching ? [d.teaching] : [])),
    ...v.used.flatMap((u) => (u.teaching ? [u.teaching] : [])),
    ...v.caught.map((c) => c.teaching),
  ].filter((t) => t.taught)
}

function Sent({ v, act, example, back }: { v: DebriefView; act: Act; example?: boolean; back: () => void }) {
  const taught = allTaught(v)
  const list = useLoad<SkillsView>(example ? null : '/api/skills', ['skills'])
  const home = useLoad<HomeView>(example ? null : '/api/home', ['agent'])
  const bySkill = new Map<string, { skill: SkillTarget; words: TeachingView[] }>()
  for (const t of taught) {
    const at = bySkill.get(t.skill.name) ?? { skill: t.skill, words: [] }
    at.words.push(t)
    bySkill.set(t.skill.name, at)
  }
  const rows = v.onSend.filter((r) => !r.text.startsWith('Nothing goes into'))
  const headline = taught.length === 1
    ? 'You taught me 1 thing a standard agent was never told.'
    : taught.length > 1
      ? `You taught me ${taught.length} things a standard agent was never told.`
      : 'Sent. I’ve got it from here.'
  const mine = [...(list.data?.like ?? []), ...(list.data?.doing ?? []), ...(list.data?.project ?? [])]
  const parts = mine.reduce((n, s) => n + s.parts, 0)
  return (
    <div className="hm db-sent2">
      <section className="hm-me" aria-label="Your agent">
        <Character size={210} move="happy" />
        {home.data && <div className="hm-name"><h1>{home.data.name}</h1></div>}
        <span className="hm-status"><span className="hm-dot" aria-hidden="true" />Waiting for you</span>
      </section>
      <div className="hm-main">
        <section className="hm-bubble" aria-label="From your agent">
          <p className="hm-say">{headline}</p>
          <div className="hm-asks">
            {rows.map((r) => (
              <div key={r.text} className="hm-ask">
                <PixelIcon kind={TILE[r.kind]} />
                <div className="hm-ask-t">
                  <p>{r.text}</p>
                  {r.kind === 'research' && <p className="db-quiet">{START_NOW}</p>}
                  {r.action && r.to && (r.to === `debrief/${v.id}`
                    ? <button type="button" className="pa" onClick={back}>{r.action}</button>
                    : <a className="pa" href={hrefOf(r.to, example)}>{r.action}</a>)}
                </div>
              </div>
            ))}
          </div>
        </section>
        {[...bySkill.values()].map(({ skill, words }) => (
          <SentSkill key={skill.name} skill={skill} words={words} act={act} example={example} />
        ))}
        {taught.length > 0 && (
          <p className="db-sent-check">I can’t say these help yet. kelve can find out, by redoing a past task with and without them.</p>
        )}
        <div className="db-sent-acts">
          {taught.length > 0 && [...bySkill.values()].some((s) => !s.skill.new) && (
            <a className="btn btn-p" href={`${hrefOf(`skills/${[...bySkill.values()].find((s) => !s.skill.new)?.skill.name}`, example)}?ask=check`}>Check them on your past work</a>
          )}
          <a className="pa" href={hrefOf('', example)}>Back to home</a>
        </div>
        {parts > 0 && (
          <p className="db-sent-all">In all, you’ve taught me {parts === 1 ? '1 thing' : `${parts} things`}, across {mine.length === 1 ? '1 skill' : `${mine.length} skills`}. They’re plain files, and they’re yours.</p>
        )}
      </div>
    </div>
  )
}

/** A skill, with what's just gone in and what's in it already. */
function SentSkill({ skill, words, act, example }: { skill: SkillTarget; words: TeachingView[]; act: Act; example?: boolean }) {
  const had = useLoad<SkillView>(example || skill.new ? null : `/api/skills/${encodeURIComponent(skill.name)}`, ['skills'])
  const parts = had.data?.sections.flatMap((s) => s.parts) ?? []
  const shown = parts.slice(0, 4)
  return (
    <section className="db-sk">
      <div className="db-sk-h">
        <h2>{skill.name === 'new' ? 'A new skill' : `Your ${skill.title} skill`}</h2>
        {!skill.new && <a className="pa" href={hrefOf(`skills/${skill.name}`, example)}>See it</a>}
      </div>
      {shown.map((p) => (
        <div key={p.key} className="db-sk-r">
          <span className={`db-sk-w ${p.check}`}>{CHECK[p.check] ?? 'Not checked'}</span>
          <p>{p.heading}</p>
        </div>
      ))}
      {parts.length > shown.length && <p className="db-quiet">And {parts.length - shown.length} more {parts.length - shown.length === 1 ? 'part' : 'parts'}.</p>}
      {words.map((t) => (
        <div key={t.key} className="db-sk-r">
          <span className="db-sk-w new">New, not checked</span>
          <div>
            <Words text={t.words} />
            <button type="button" className="pa" onClick={() => void act.takeBack(t.key).catch(() => {})}>Take it back</button>
          </div>
        </div>
      ))}
    </section>
  )
}

const CHECK: Record<string, string> = {
  works: 'Works',
  noDifference: 'Makes no difference',
  notChecked: 'Not checked',
  failed: 'Didn’t work',
  checking: 'Checking now',
  waiting: 'Waiting to check',
}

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

type Item = ViewItem & { refs: Hot[] }

function itemFrom(id: string, title: string, n: number | undefined, lines: ItemLines[], texts: string[]): Item {
  const refs = texts.flatMap(phrasesIn)
  const view: ItemLines[] = [...lines, ...refs.map((r) => ({ path: r.path, ranges: [{ from: r.from, to: r.to }] }))]
  return { id, title, n, view, refs: [...refs, ...lines.flatMap((l) => l.ranges.map((r) => ({ path: l.path, from: r.from, to: r.to })))] }
}

/** Everything on the page the code can follow, in order. */
function itemsOf(v: DebriefView): Item[] {
  const out: Item[] = [itemFrom('top', 'The summary', undefined, [], [v.did])]
  v.parts.forEach((p, i) => out.push(itemFrom(`p${i}`, p.title, undefined, [], [p.how])))
  for (const d of v.decisions) out.push(itemFrom(`d${d.n}`, d.title, d.n, d.lines, [d.why]))
  for (const c of v.caught) out.push(itemFrom(`c${c.id}`, c.kind === 'edit' ? 'You changed this after I handed it over' : `You corrected me: ${c.heading}`, undefined, c.path ? [{ path: c.path, ranges: [] }] : [], [c.said]))
  for (const a of v.approach) out.push(itemFrom(`a${a.n}`, a.title, undefined, a.lines, [a.why]))
  if (v.used.length) out.push(itemFrom('skills', 'What I used from your skills', undefined, [], v.used.map((u) => u.how)))
  return out
}

/** What the page's working state is: what's being read, and how close the code is. */
type Page = {
  cur: string
  zoom: Zoom
  file: string | null
  full: boolean
  drawer: boolean
}

function firstPage(): Page {
  const q = params()
  const file = q.get('file')
  return { cur: q.get('at') ?? 'top', zoom: file ? 'file' : 'lines', file, full: q.has('wide'), drawer: false }
}

function Ready({ id, v, act, local, example }: { id: string; v: DebriefView; act: Act; local: boolean; example?: boolean }) {
  const sent = v.state === 'sent'
  const from = `/api/debriefs/${id}`
  const change = useLoad<DebriefChangeView>(local ? null : `${from}/change`, ['debriefs'])
  const whole = local ? exampleChange(id) : change.data
  const items = useMemo(() => itemsOf(v), [v])
  const byId = useMemo(() => new Map(items.map((i) => [i.id, i])), [items])
  const [page, setPage] = useState<Page>(firstPage)
  const set = useCallback((p: Partial<Page>) => setPage((was) => ({ ...was, ...p })), [])
  const [hover, setHover] = useState<Hot | null>(null)
  const [pin, setPin] = useState<Hot | null>(() => {
    const q = params()
    const m = /^(\d+)(?:-(\d+))?$/.exec(q.get('lines') ?? '')
    const file = q.get('file')
    return m && file ? { path: file, from: Number(m[1]), to: Number(m[2] ?? m[1]) } : null
  })
  const [peek, setPeek] = useState(false)
  const [pick, setPick] = useState<Hot | null>(null)
  const [copied, setCopied] = useState(false)
  const hot = hover ?? pin
  const item = page.cur === 'top' && !peek ? null : (byId.get(page.cur) ?? null)
  const lock = useRef<number | undefined>(undefined)
  const leaving = useRef(0)
  const threadRef = useRef<SVGSVGElement>(null)

  // Who's being written in: what the viewer's lines drop into.
  const [writing, setWriting] = useState<{ id: string; handle: RefObject<WriterHandle | null> } | null>(null)

  const go = useCallback((target: string) => {
    const el = document.querySelector(`[data-item="${target}"]`)
    const top = el ? Math.max(0, el.getBoundingClientRect().top + window.scrollY - window.innerHeight * 0.3) : window.scrollY
    lock.current = top
    set({ cur: target, zoom: 'lines' })
    setPeek(false)
    setHover(null)
    window.scrollTo({ top, behavior: 'smooth' })
  }, [set])

  // The item you're on follows your reading: the one about a third of the way down.
  useEffect(() => {
    let frame = 0
    const follow = () => {
      frame = 0
      setPage((was) => {
        if (was.full) return was
        if (lock.current !== undefined) {
          if (Math.abs(window.scrollY - lock.current) < 60) return was
          lock.current = undefined
        }
        const line = window.innerHeight * 0.36
        let best = 'top'
        document.querySelectorAll('[data-item]').forEach((n) => {
          if (n.getBoundingClientRect().top <= line) best = n.getAttribute('data-item') ?? best
        })
        if (best === was.cur) return was
        setPin(null)
        setPeek(false)
        return { ...was, cur: best, zoom: was.zoom === 'tree' ? 'lines' : was.zoom }
      })
    }
    const on = () => {
      if (!frame) frame = requestAnimationFrame(follow)
    }
    window.addEventListener('scroll', on, { passive: true })
    return () => window.removeEventListener('scroll', on)
  }, [])

  // On a whole file, moving to another item finds its lines there, if it has any.
  useEffect(() => {
    if (page.zoom !== 'file' || hover || pin) return
    const r = byId.get(page.cur)?.refs.find((x) => x.path === page.file)
    if (r) {
      const box = document.querySelector('.vw-s')
      const ln = box?.querySelector(`.ln[data-n="${r.from}"]:not(.del)`)
      if (box && ln) box.scrollTo({ top: box.scrollTop + ln.getBoundingClientRect().top - box.getBoundingClientRect().top - 80, behavior: 'smooth' })
    }
  }, [page.cur, page.zoom, page.file, hover, pin, byId])

  // Coming back to an address: to what it names.
  useEffect(() => {
    const at = params().get('at')
    if (!at) return
    const el = document.querySelector(`[data-item="${at}"]`)
    if (el) {
      const top = el.getBoundingClientRect().top + window.scrollY - window.innerHeight * 0.3
      lock.current = top
      window.scrollTo(0, top)
    }
    // Once, as the page opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  // The address names what you're looking at, so it can be reloaded and shared.
  const address = useMemo(() => {
    const bits = new URLSearchParams()
    const file = page.zoom === 'file' ? page.file : hot?.path
    if (file && page.zoom !== 'tree') bits.set('file', file)
    if (hot && hot.path === file) bits.set('lines', hot.from === hot.to ? String(hot.from) : `${hot.from}-${hot.to}`)
    if (page.cur !== 'top') bits.set('at', page.cur)
    if (page.full) bits.set('wide', '1')
    const q = bits.toString().replaceAll('%2F', '/')
    return `${hrefOf(`debrief/${id}`, example)}${q ? `?${q}` : ''}`
  }, [page, hot, id, example])
  useEffect(() => {
    history.replaceState(null, '', address)
  }, [address])

  const filesOrder = useMemo(() => filesInOrder(whole), [whole])
  const step = useCallback((by: number) => {
    if (page.zoom === 'file' || page.full) {
      const at = filesOrder.findIndex((f) => f.path === page.file)
      const next = filesOrder[(at + by + filesOrder.length) % filesOrder.length]
      if (next) set({ zoom: 'file', file: next.path })
      setPin(null)
      setHover(null)
      return
    }
    const ids = [...document.querySelectorAll('[data-item]')].map((n) => n.getAttribute('data-item') ?? '')
    const to = ids[Math.max(0, Math.min(ids.length - 1, ids.indexOf(page.cur) + by))]
    if (to) go(to)
  }, [page, filesOrder, go, set])
  const stepRef = useRef(step)
  stepRef.current = step
  const fullRef = useRef(page.full)
  fullRef.current = page.full
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && fullRef.current) return set({ full: false })
      if (e.key !== '[' && e.key !== ']') return
      // Cmd+[ is the browser's Back; a key that needs AltGr still counts.
      if (e.metaKey || (e.ctrlKey && !e.altKey) || e.defaultPrevented) return
      if (e.target instanceof Element && e.target.closest('input, textarea, select, [contenteditable="true"]')) return
      e.preventDefault()
      stepRef.current(e.key === '[' ? -1 : 1)
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [set])

  // Lines selected in the code can drop into what you're teaching.
  useEffect(() => {
    const on = (e: MouseEvent) => {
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
      if (x && y) setPick({ path, from: Math.min(x, y), to: Math.max(x, y) })
    }
    window.addEventListener('mouseup', on)
    return () => window.removeEventListener('mouseup', on)
  }, [])

  // The thread: from the words, across the gutter, to the lines.
  useEffect(() => {
    let frame = 0
    const draw = () => {
      frame = 0
      const svg = threadRef.current
      const path = svg?.querySelector('path')
      const circles = svg?.querySelectorAll('circle')
      if (!svg || !path || !circles) return
      const hide = () => {
        path.setAttribute('d', '')
        circles.forEach((c) => c.setAttribute('cx', '-20'))
      }
      if (!hot || page.full || window.innerWidth < 1000) return hide()
      const a = document.querySelector(`[data-ref="${CSS.escape(hotKey(hot))}"]`)
      const ln = document.querySelector('.vw-s .ln.hot')
      const box = document.querySelector('.vw-s')
      const col = document.querySelector('.read-in')
      if (!a || !ln || !box || !col) return hide()
      const rects = a.getClientRects()
      const r = rects[rects.length - 1]
      if (!r || r.top < 0 || r.bottom > window.innerHeight) return hide()
      const l = ln.getBoundingClientRect()
      const b = box.getBoundingClientRect()
      const lineY = l.top + 10.5
      if (lineY < b.top - 2 || lineY > b.bottom) return hide()
      const y0 = r.top + r.height / 2
      const x1 = col.getBoundingClientRect().right + 8
      const x2 = l.left + 2
      const mid = (x1 + x2) / 2
      path.setAttribute('d', `M${x1} ${y0} C${mid} ${y0} ${mid} ${lineY} ${x2} ${lineY}`)
      circles[0].setAttribute('cx', String(x1))
      circles[0].setAttribute('cy', String(y0))
      circles[1].setAttribute('cx', String(x2))
      circles[1].setAttribute('cy', String(lineY))
    }
    const on = () => {
      if (!frame) frame = requestAnimationFrame(draw)
    }
    on()
    const late = setTimeout(on, 240)
    window.addEventListener('scroll', on, { passive: true })
    window.addEventListener('resize', on)
    const box = document.querySelector('.vw-s')
    box?.addEventListener('scroll', on, { passive: true })
    return () => {
      clearTimeout(late)
      window.removeEventListener('scroll', on)
      window.removeEventListener('resize', on)
      box?.removeEventListener('scroll', on)
    }
  }, [hot, page.full, page.zoom, page.file, page.cur])

  const enter = (itemId: string, h: Hot) => {
    if (window.innerWidth < 1000) return
    clearTimeout(leaving.current)
    lock.current = window.scrollY
    setHover(h)
    setPeek(itemId === 'top')
    set({ cur: itemId, zoom: page.zoom === 'tree' ? 'lines' : page.zoom })
  }
  const leave = () => {
    clearTimeout(leaving.current)
    leaving.current = window.setTimeout(() => setHover(null), 260)
  }
  const pinIt = (itemId: string, h: Hot) => {
    lock.current = window.scrollY
    const same = pin && hotKey(pin) === hotKey(h)
    setPin(same && window.innerWidth >= 1000 ? null : h)
    setPeek(itemId === 'top')
    set({
      cur: itemId,
      drawer: true,
      zoom: page.zoom === 'tree' ? 'lines' : page.zoom,
      file: page.zoom === 'file' ? h.path : page.file,
    })
  }

  // The words of a part of the page, with its phrases and terms alive.
  const [explaining, setExplaining] = useState<Record<string, string>>({})
  const marking = (itemId: string): Marking => ({
    phrase: (target, words) => {
      const h = hotOf(target)
      if (!h) return words
      const key = hotKey(h)
      return (
        <a
          href="#code"
          className={`rf${hot && hotKey(hot) === key ? ' hot' : ''}`}
          data-ref={key}
          onMouseEnter={() => enter(itemId, h)}
          onMouseLeave={leave}
          onClick={(e) => {
            e.preventDefault()
            e.stopPropagation()
            pinIt(itemId, h)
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
        aria-expanded={explaining[itemId] === name}
        onClick={(e) => {
          e.stopPropagation()
          const open = explaining[itemId] === name
          setExplaining((was) => ({ ...was, [itemId]: open ? '' : name }))
          const idea = v.ideas.find((i) => i.name.toLowerCase() === name.toLowerCase())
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
  const inlineSaid = (itemId: string, text: string) => (
    <MarkingContext.Provider value={marking(itemId)}>
      {parse(text).map((n, i) => block(n, String(i), 'marked'))}
    </MarkingContext.Provider>
  )

  const select = (itemId: string) => {
    if (page.cur === itemId) return
    lock.current = window.scrollY
    setPeek(false)
    setPin(null)
    set({ cur: itemId, zoom: page.zoom === 'tree' ? 'lines' : page.zoom })
  }
  const cur = (itemId: string) => (page.cur === itemId ? ' cur' : '')
  const explanation = (itemId: string) => {
    const name = explaining[itemId]
    const idea = name ? v.ideas.find((i) => i.name.toLowerCase() === name.toLowerCase()) : undefined
    if (!name) return null
    return <Explained name={name} idea={idea} act={act} onShut={() => setExplaining((was) => ({ ...was, [itemId]: '' }))} />
  }

  // What adding lines would add, right now.
  const adding = writing ? (pick ?? hot ?? byId.get(writing.id)?.refs[0] ?? null) : null
  const addLabel = adding ? `Add ${adding.from === adding.to ? `line ${adding.from}` : `lines ${adding.from} to ${adding.to}`} to what you’re teaching` : null

  // Each decision and choice beside its first line, in the whole file.
  const note = (n: DiffNote) => {
    const d = (n.approach ? v.approach : v.decisions).find((x) => x.n === n.n)
    const itemId = `${n.approach ? 'a' : 'd'}${n.n}`
    const word = n.approach ? (d?.teaching?.taught ? 'Taught' : '') : d?.choice === 'agree' ? 'Accepted' : d?.choice === 'change' ? 'To redo' : ''
    return (
      <div className={`nt${cur(itemId)}`}>
        <button type="button" className="nt-t" onClick={() => go(itemId)}><span className="pixel" aria-hidden="true" />{n.approach ? '' : `${n.n}. `}{n.title}</button>
        {word && <span className="nt-w">{word}</span>}
        {!word && !sent && !n.approach && (
          <>
            <button type="button" className="tb" onClick={() => void act.decide(n.n, 'agree').catch(() => {})}>Accept</button>
            <button type="button" className="tb" onClick={() => go(itemId)}>Change</button>
          </>
        )}
        {!word && !sent && n.approach && <button type="button" className="tb" onClick={() => go(itemId)}>Teach your agent</button>}
      </div>
    )
  }

  const openDecisions = v.decisions.filter((d) => d.choice == null)
  const changes = v.decisions.filter((d) => d.choice === 'change')
  const [showAll, setShowAll] = useState(false)
  const rolled = !sent && v.decisions.length > 0 && openDecisions.length === 0 && !showAll
  const taughtCount = allTaught(v).length
  const choices = v.approach.length
  const groupOf = (title: string) => v.decisions.filter((d) => d.group === title)
  const ungrouped = v.decisions.filter((d) => !d.group || !v.parts.some((p) => p.title === d.group))
  const [sending, setSending] = useState(false)
  const jump = (at: string) => (e: React.MouseEvent) => {
    e.preventDefault()
    document.getElementById(at)?.scrollIntoView({ behavior: 'smooth', block: 'start' })
  }
  const decisionProps = { act, sent, cur, select, said, explanation, setWriting, writing }

  return (
    <div className={`dt${page.full ? ' wide' : ''}`}>
      <main className="rd">
        <div className="read-in">
          {v.example && <p className="db-example">An example to try. Nothing here changes your skills.</p>}
          <header data-item="top" onClick={() => select('top')}>
            <h1>{v.title}</h1>
            <div className="sum">{said('top', v.did)}</div>
            {!sent && (v.decisions.length > 0 || choices > 0) && (
              <div className="arrive">
                <Agent move="idle">
                  <p>
                    {v.decisions.length > 0 && choices > 0 && <>Two things for you: <a href="#job-1" className="lk" onClick={jump('job-1-at')}>{v.decisions.length === 1 ? '1 decision' : `${v.decisions.length} decisions`} to accept or change</a>, and <a href="#job-2" className="lk" onClick={jump('job-2-at')}>{choices === 1 ? '1 choice' : `${choices} choices`} worth a second look</a>.</>}
                    {v.decisions.length > 0 && choices === 0 && <><a href="#job-1" className="lk" onClick={jump('job-1-at')}>{v.decisions.length === 1 ? '1 decision' : `${v.decisions.length} decisions`} to accept or change</a>.</>}
                    {v.decisions.length === 0 && choices > 0 && <><a href="#job-2" className="lk" onClick={jump('job-2-at')}>{choices === 1 ? '1 choice' : `${choices} choices`} worth a second look</a>.</>}
                  </p>
                </Agent>
              </div>
            )}
          </header>

          {(v.decisions.length > 0 || v.parts.length > 0 || v.how) && (
            <section className="job" id="job-1-at" aria-labelledby="job-1">
              <div className="job-h">
                <h2 id="job-1">What I did</h2>
                {v.decisions.length > 0 && !sent && <p>Accept it, or change it. A change redoes this work, and that’s all.</p>}
                {!sent && openDecisions.length > 0 && v.decisions.length > 1 && (
                  <button type="button" className="pa strong" onClick={() => void act.agreeRest().catch(() => {})}>
                    {openDecisions.length === v.decisions.length ? `Accept all ${v.decisions.length}` : 'Accept the rest'}
                  </button>
                )}
              </div>
              {v.parts.length === 0 && v.how && <div className="pt" data-item="how-all"><div className="part-how">{said('top', v.how)}</div></div>}
              {rolled && (
                <div className="rolled">
                  <span>{changes.length ? `${v.decisions.length - changes.length} accepted, and ${changes.length} to redo.` : `All ${v.decisions.length} accepted.`}</span>
                  <button type="button" className="pa" onClick={() => setShowAll(true)}>Show them</button>
                </div>
              )}
              {v.parts.map((p, i) => (
                <div key={p.title}>
                  {!rolled && (
                    <div className={`pt${cur(`p${i}`)}`} data-item={`p${i}`} onClick={() => select(`p${i}`)}>
                      <span className="pip" aria-hidden="true" />
                      <h3>{p.title}</h3>
                      <div className="part-how">{inlineSaid(`p${i}`, p.how)}</div>
                    </div>
                  )}
                  {groupOf(p.title).filter((d) => !rolled || d.choice === 'change').map((d) => <DecisionItem key={d.n} d={d} {...decisionProps} />)}
                </div>
              ))}
              {ungrouped.filter((d) => !rolled || d.choice === 'change').map((d) => <DecisionItem key={d.n} d={d} {...decisionProps} />)}
            </section>
          )}

          {(v.approach.length > 0 || v.caught.length > 0 || v.used.length > 0) && (
            <section className="job" id="job-2-at" aria-labelledby="job-2">
              <div className="job-h">
                <h2 id="job-2">How I went about it</h2>
                {!sent && <p>What you teach me here, I keep. Leave any of them: nothing goes into a skill unless you teach it.</p>}
              </div>
              {v.caught.map((c) => <Caught key={c.id} c={c} skills={v.skills} act={act} sent={sent} cur={cur} select={select} said={said} setWriting={setWriting} writing={writing} />)}
              {v.approach.map((a) => <Approach key={a.n} a={a} skills={v.skills} act={act} sent={sent} cur={cur} select={select} said={said} explanation={explanation} setWriting={setWriting} writing={writing} />)}
              {v.used.length > 0 && (
                <section className={`skills${cur('skills')}`} data-item="skills" onClick={() => select('skills')}>
                  <span className="pip" aria-hidden="true" />
                  <h3>What I used from your skills</h3>
                  {v.used.map((u) => <Used key={`${u.skill.name}:${u.heading}`} u={u} skills={v.skills} act={act} sent={sent} said={said} setWriting={setWriting} writing={writing} />)}
                </section>
              )}
            </section>
          )}

          <section className="fin" id="fin" aria-labelledby="fin-h">
            <h2 id="fin-h">{sent ? 'Sent to your agent' : 'When you send this'}</h2>
            <Agent move={taughtCount ? 'happy' : 'idle'} className="fin-t">
              {v.onSend.map((o) => (
                <p key={o.text}>{o.text}{sent && o.action && o.to && o.to !== `debrief/${v.id}` && <> <a className="pa" href={hrefOf(o.to, example)}>{o.action}</a></>}</p>
              ))}
              {taughtCount > 0 && !sent && <p className="bd">Got it. That’s {taughtCount === 1 ? '1 thing' : `${taughtCount} things`} a standard agent was never told.</p>}
              {!sent && (
                <div className="btns">
                  <button
                    type="button"
                    className="btn btn-p"
                    disabled={sending}
                    onClick={() => {
                      setSending(true)
                      void act.send().catch(() => {}).finally(() => setSending(false))
                    }}
                  >
                    {openDecisions.length ? 'Accept the rest and send' : 'Send to your agent'}
                  </button>
                  <a className="pa" href={hrefOf('', example)}>Finish later</a>
                </div>
              )}
            </Agent>
          </section>
        </div>
      </main>

      <Viewer
        from={from}
        local={local}
        change={whole}
        item={item}
        hot={hot}
        refs={byId.get(page.cur)?.refs ?? []}
        spot={!!hover}
        zoom={page.zoom}
        file={page.file ?? (page.zoom === 'file' ? (hot?.path ?? item?.view[0]?.path ?? filesOrder[0]?.path ?? null) : null)}
        full={page.full}
        drawer={page.drawer}
        addLabel={addLabel}
        ideas={v.ideas}
        ideaActs={(i) => <IdeaAct i={i} act={act} sent={sent} />}
        back={page.cur !== 'top' && byId.get(page.cur) ? { label: `Back to ${byId.get(page.cur)?.n ? `${byId.get(page.cur)?.n}. ` : ''}${byId.get(page.cur)?.title}`, go: () => { set({ full: false }); go(page.cur) } } : null}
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
        onStep={step}
        onHover={(h) => {
          clearTimeout(leaving.current)
          if (h) setHover(h)
          else leave()
        }}
        onPin={(h) => pinIt(page.cur, h)}
        onAdd={() => {
          if (!adding || !writing) return
          void linesOf(from, local, adding).then((got) => {
            if (got) writing.handle.current?.insertCode(got.code, got.lang, got.label)
            setPick(null)
          })
        }}
        onCopy={() => {
          void navigator.clipboard?.writeText(location.href)
          setCopied(true)
          setTimeout(() => setCopied(false), 1600)
        }}
        copied={copied}
        note={note}
      />
      <svg id="thread" ref={threadRef} aria-hidden="true"><path /><circle r="2.5" cx="-20" cy="-20" /><circle r="2.5" cx="-20" cy="-20" /></svg>
    </div>
  )
}

/** Your agent's words: ordinary text, with the small character hanging in the margin. */
function Agent({ move, className, children }: { move: 'idle' | 'happy' | 'wave' | 'sleep'; className?: string; children: ReactNode }) {
  return (
    <div className="ag">
      <span className="ag-who"><Character size={32} move={move === 'sleep' ? 'idle' : move === 'wave' ? 'happy' : move} /></span>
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

type WritingProps = {
  setWriting: (w: { id: string; handle: RefObject<WriterHandle | null> } | null) => void
  writing: { id: string; handle: RefObject<WriterHandle | null> } | null
}

/** Teaching your agent, straight in the page: the caret is simply there. */
function Teach({ itemId, t, skills, act, placeholder, asIs, from, doneLine, ...w }: WritingProps & {
  itemId: string
  t: TeachingView
  skills: SkillTarget[]
  act: Act
  placeholder: string
  /** It may be taught as it stands: they're the person's own words. */
  asIs?: boolean
  /** Words offered to begin from, not theirs until they change them. */
  from?: string
  doneLine?: string
  onShut: () => void
}) {
  const [words, setWords] = useState(t.words)
  const [target, setTarget] = useState<string | null>(t.skill.name)
  const [menu, setMenu] = useState(false)
  const handle = useRef<WriterHandle | null>(null)
  const saving = useRef(0)
  const keep = (text: string, chosen: string | null) => {
    clearTimeout(saving.current)
    saving.current = window.setTimeout(() => {
      void act.teach({ key: t.key, words: text, taught: false, redo: false, target: chosen }).catch(() => {})
    }, 600)
  }
  useEffect(() => () => clearTimeout(saving.current), [])
  useEffect(() => {
    w.setWriting({ id: itemId, handle })
    return () => w.setWriting(null)
    // While it's open.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [itemId])
  const same = from != null && words.trim() === from.trim()
  const canTeach = (asIs || !same) && saysSomething(words)
  const hint = same && !asIs ? 'Change it to your own words to teach it.' : words.trim() && !saysSomething(words) ? 'Say what it should do with that code.' : ''
  const teachIt = () => {
    if (!canTeach) return
    clearTimeout(saving.current)
    void act.teach({ key: t.key, words: handle.current?.value() ?? words, taught: true, redo: false, target }).catch(() => {})
    w.onShut()
  }
  const name = skills.find((s) => s.name === target)?.title ?? (target === 'new' ? 'a new' : t.skill.title)
  const options = [...skills.map((s) => [s.name, s.title]), ...(skills.some((s) => s.name === t.skill.name) || t.skill.name === 'new' ? [] : [[t.skill.name, t.skill.title]]), ['new', 'A new skill']]
  return (
    <div className="writing">
      <Writer
        ref={handle}
        value={t.words}
        placeholder={placeholder}
        label="What you’re teaching your agent"
        autoFocus
        minLines={1}
        onChange={(text) => {
          setWords(text)
          keep(text, target)
        }}
        onCommit={teachIt}
        onLeave={w.onShut}
        onBlur={() => {
          if (!(handle.current?.value() ?? words).trim() && !t.words.trim()) w.onShut()
        }}
      />
      {words.trim() && (
        <div className="ed-row">
          {canTeach && <span className="ed-go"><button type="button" className="pa strong" onMouseDown={(e) => { e.preventDefault(); teachIt() }}>Teach it</button><span className="sc">Cmd+Enter</span></span>}
          {hint && <span className="ed-hint">{hint}</span>}
          <span className="goes">Goes in {target === 'new' ? '' : 'your '}<span className="goes-m">
            <button type="button" className="goes-n" aria-expanded={menu} onMouseDown={(e) => { e.preventDefault(); setMenu(!menu) }}>{name}</button>
            {menu && (
              <span className="slash menu" role="listbox">
                {options.map(([value, label]) => (
                  <button
                    key={value}
                    type="button"
                    role="option"
                    aria-selected={value === target}
                    className={`sl${value === target ? ' on' : ''}`}
                    onMouseDown={(e) => {
                      e.preventDefault()
                      setTarget(value)
                      setMenu(false)
                      keep(words, value)
                    }}
                  >
                    {label}
                  </button>
                ))}
              </span>
            )}
          </span> skill</span>
        </div>
      )}
      {doneLine}
    </div>
  )
}

/** What's been taught, reading back: click it to change it. */
function Taught({ t, act, sent, onEdit, redo }: { t: TeachingView; act: Act; sent: boolean; onEdit: () => void; redo: boolean }) {
  const where = t.skill.name === 'new' ? 'a new skill' : t.skill.new ? `a new ${t.skill.title} skill` : `your ${t.skill.title} skill`
  return (
    <div className="writing">
      <div onClick={sent ? undefined : onEdit} title={sent ? undefined : 'Click to change it'}><Words text={t.words} /></div>
      <p className="wnote">Goes in {where}{sent ? '.' : ' when you send this.'}</p>
      <Agent move="happy">
        <p>
          {t.redo ? 'I’ll do this from now on, and redo this work that way.' : 'I’ll do this from now on.'}
          {redo && !sent && <> <button type="button" className="pa" onClick={() => void act.teach({ key: t.key, words: t.words, taught: true, redo: !t.redo, target: t.skill.name }).catch(() => {})}>{t.redo ? 'Don’t redo it' : 'Redo this work this way'}</button></>}
        </p>
      </Agent>
    </div>
  )
}

function Tell({ children, onNever }: { children: ReactNode; onNever: () => void }) {
  const [copied, setCopied] = useState(false)
  return (
    <Agent move="sleep">
      {children}
      <div className="pacts">
        <button type="button" className="pa" onClick={() => { void navigator.clipboard?.writeText('Do kelve’s jobs'); setCopied(true) }}>{copied ? 'Copied' : 'Copy'}</button>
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
  return <Tell onNever={onShut}><p>I’ll explain {name} next time I work, from your own code. To start now, tell me <span className="say-cmd">Do kelve’s jobs</span>.</p></Tell>
}

function IdeaAct({ i, act, sent }: { i: IdeaView; act: Act; sent: boolean }) {
  if (i.explanation) return <span className="nt-w">{i.explanation.state === 'ready' ? 'Explained' : 'Asked'}</span>
  if (sent) return null
  return <button type="button" className="tb" onClick={() => void act.explain(i.name).catch(() => {})}>Explain</button>
}

type ItemProps = WritingProps & {
  act: Act
  sent: boolean
  cur: (id: string) => string
  select: (id: string) => void
  said: (id: string, text: string) => ReactNode
}

const couldHave = (list: string[]) => {
  if (!list.length) return ''
  const last = list[list.length - 1]
  const rest = list.slice(0, -1)
  return `I could have ${rest.length ? `${rest.join(', ')}, or ${last}` : last}.`
}

function DecisionItem({ d, act, sent, cur, select, said, explanation, setWriting, writing }: ItemProps & { d: DecisionView; explanation: (id: string) => ReactNode }) {
  const id = `d${d.n}`
  const [open, setOpen] = useState(false)
  const [note, setNote] = useState(d.note)
  const handle = useRef<WriterHandle | null>(null)
  const saving = useRef(0)
  useEffect(() => () => clearTimeout(saving.current), [])
  useEffect(() => {
    if (!open) return
    setWriting({ id, handle })
    return () => setWriting(null)
    // While it's open.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open])
  if (d.choice === 'agree') {
    return (
      <div className={`dn${cur(id)}`} data-item={id} onClick={() => select(id)}>
        <span className="pip" aria-hidden="true" style={{ top: 12 }} />
        <span className="t"><span className="n">{d.n}.</span> {d.title.replaceAll('`', '')}</span>
        {!sent && <button type="button" className="pa undo" onClick={(e) => { e.stopPropagation(); void act.decide(d.n, null).catch(() => {}) }}>Undo</button>}
      </div>
    )
  }
  const commit = () => {
    clearTimeout(saving.current)
    const text = handle.current?.value() ?? note
    if (text.trim()) void act.decide(d.n, 'change', text).catch(() => {})
    setOpen(false)
  }
  const leave = () => {
    clearTimeout(saving.current)
    if (!(handle.current?.value() ?? note).trim()) {
      if (d.choice === 'change') void act.decide(d.n, null).catch(() => {})
      setOpen(false)
    }
  }
  return (
    <article className={`dc${cur(id)}`} data-item={id} onClick={() => select(id)}>
      <span className="pip" aria-hidden="true" />
      <h4><span className="n">{d.n}.</span> <TitleWords text={d.title} /></h4>
      {said(id, d.why)}
      {d.couldHave.length > 0 && <p className="quiet">{couldHave(d.couldHave)}</p>}
      {explanation(id)}
      {!sent && !open && d.choice !== 'change' && (
        <div className="pacts">
          <button type="button" className="pa strong" onClick={() => void act.decide(d.n, 'agree').catch(() => {})}>Accept</button>
          <button type="button" className="pa" onClick={() => setOpen(true)}>Change</button>
        </div>
      )}
      {open && (
        <div className="writing" data-writing={writing?.id === id}>
          <Writer
            ref={handle}
            value={d.note}
            placeholder="What should it be instead?"
            label={`How you want it: ${d.title}`}
            autoFocus
            minLines={1}
            onChange={(text) => {
              setNote(text)
              clearTimeout(saving.current)
              saving.current = window.setTimeout(() => {
                if (text.trim()) void act.decide(d.n, 'change', text).catch(() => {})
              }, 600)
            }}
            onCommit={commit}
            onLeave={leave}
            onBlur={leave}
          />
          {note.trim() && <div className="ed-row"><span className="ed-go"><button type="button" className="pa strong" onMouseDown={(e) => { e.preventDefault(); commit() }}>Redo it this way</button><span className="sc">Cmd+Enter</span></span></div>}
        </div>
      )}
      {!open && d.choice === 'change' && (
        <div className="writing">
          <div onClick={sent ? undefined : () => { setNote(d.note); setOpen(true) }} title={sent ? undefined : 'Click to change it'}><Words text={d.note} /></div>
          <p className="wnote">I’ll redo this next time you message me.</p>
        </div>
      )}
    </article>
  )
}

/** A title, with its code spans. */
function TitleWords({ text }: { text: string }) {
  const nodes = useMemo(() => parse(text), [text])
  const first = nodes[0]
  if (first?.type !== 'paragraph') return <>{text}</>
  return <>{first.children.map((c, i) => (c.type === 'inlineCode' ? <code key={i} className="ic">{c.value}</code> : 'value' in c ? <span key={i}>{c.value}</span> : null))}</>
}

function Approach({ a, skills, act, sent, cur, select, said, explanation, setWriting, writing }: ItemProps & { a: DecisionView; skills: SkillTarget[]; explanation: (id: string) => ReactNode }) {
  const id = `a${a.n}`
  const t = a.teaching
  const [open, setOpen] = useState(() => !!t && !t.taught && !!t.words.trim() && !sent)
  const [foundShut, setFoundShut] = useState(false)
  const [start, setStart] = useState<string | undefined>()
  const r = a.research
  const asked = r?.state === 'asked'
  const back = r?.state === 'ready' && r.markdown
  const editing = open && !sent
  const taught = !!t?.taught && !editing
  return (
    <article className={`ap${cur(id)}`} data-item={id} onClick={() => select(id)}>
      <span className="pip" aria-hidden="true" />
      <h3><TitleWords text={a.title} /></h3>
      {said(id, a.why)}
      {a.couldHave.length > 0 && <p className="quiet">{couldHave(a.couldHave)}</p>}
      {explanation(id)}
      {asked && (
        <Tell onNever={() => void act.decide(a.n, null).catch(() => {})}>
          <p className="q">{a.question}</p>
          <p>I’ll look into it next time I work, and home will tell you when it’s back, so you can send the rest. To start now, tell me <span className="say-cmd">Do kelve’s jobs</span>.</p>
        </Tell>
      )}
      {r?.state === 'failed' && <Agent move="idle"><p>I couldn’t look into this. Ask me again with Look into it.</p></Agent>}
      {back && !foundShut && (
        <Agent move="happy">
          <p className="q">{a.question}</p>
          <Prose text={r.markdown ?? ''} links />
        </Agent>
      )}
      {back && foundShut && <div className="pacts"><button type="button" className="pa" onClick={() => setFoundShut(false)}>See what I found</button></div>}
      {!sent && !editing && !taught && t && (
        <div className="pacts">
          <button type="button" className="pa strong" onClick={() => { setStart(undefined); setOpen(true) }}>Teach your agent</button>
          {back && r?.suggests && (
            <button type="button" className="pa" onClick={() => {
              const words = r.suggests ?? ''
              setStart(words)
              void act.teach({ key: t.key, words, taught: false, redo: false, target: t.skill.name }).then(() => { setOpen(true); setFoundShut(true) }, () => {})
            }}>Start from what I’d do</button>
          )}
          {!r && <button type="button" className="pa" onClick={() => void act.look(a.n, a.question).catch(() => {})}>Look into it</button>}
        </div>
      )}
      {editing && t && (
        <Teach
          itemId={id}
          t={t}
          skills={skills}
          act={act}
          placeholder="Teach your agent: what should it do next time?"
          from={start}
          onShut={() => setOpen(false)}
          setWriting={setWriting}
          writing={writing}
        />
      )}
      {taught && t && <Taught t={t} act={act} sent={sent} redo={t.canRedo} onEdit={() => setOpen(true)} />}
    </article>
  )
}

function Caught({ c, skills, act, sent, cur, select, said, setWriting, writing }: Omit<ItemProps, 'explanation'> & { c: CaughtView; skills: SkillTarget[] }) {
  const id = `c${c.id}`
  const t = c.teaching
  const [open, setOpen] = useState(false)
  const title = c.kind === 'edit' ? 'You changed this after I handed it over.' : `You corrected me: ${c.heading.replace(/\.$/, '')}.`
  if (c.left) {
    return (
      <div className={`dn${cur(id)}`} data-item={id} onClick={() => select(id)}>
        <span className="pip" aria-hidden="true" style={{ top: 12 }} />
        <span className="t">{title}</span>
        {!sent && <button type="button" className="pa undo" onClick={(e) => { e.stopPropagation(); void act.leave(c.id, false).catch(() => {}) }}>Undo</button>}
      </div>
    )
  }
  const editing = open && !sent
  return (
    <article className={`ap${cur(id)}`} data-item={id} onClick={() => select(id)}>
      <span className="pip" aria-hidden="true" />
      <h3>{title}</h3>
      {c.said && said(id, c.said)}
      {!sent && !editing && !t.taught && (
        <div className="pacts">
          <button type="button" className="pa strong" onClick={() => setOpen(true)}>Teach your agent</button>
          <button type="button" className="pa" onClick={() => void act.leave(c.id, true).catch(() => {})}>Leave it</button>
        </div>
      )}
      {editing && (
        <Teach itemId={id} t={t} skills={skills} act={act} placeholder="Teach your agent: what should it do next time?" asIs onShut={() => setOpen(false)} setWriting={setWriting} writing={writing} />
      )}
      {t.taught && !editing && <Taught t={t} act={act} sent={sent} redo={false} onEdit={() => setOpen(true)} />}
    </article>
  )
}

function Used({ u, skills, act, sent, said, setWriting, writing }: { u: UsedPart; skills: SkillTarget[]; act: Act; sent: boolean; said: (id: string, text: string) => ReactNode } & WritingProps) {
  const [open, setOpen] = useState(false)
  const followed = u.followed === 'followed'
  const t = u.teaching
  const skipped = u.followed === 'didntApply'
  return (
    <div className="us">
      <span className={`w ${followed ? 'ok' : 'no'}`}>{followed ? 'Followed' : skipped ? 'Didn’t apply' : 'Didn’t follow'}</span>
      <p>{u.heading} <span className="of">{u.skill.title}.</span></p>
      {followed && u.how && <div className="of ofr">{said('skills', u.how)}</div>}
      {!followed && (
        <div className="more">
          {u.how && <div className="more-how">{said('skills', u.how)}</div>}
          {t && !sent && !open && !t.taught && <div className="pacts"><button type="button" className="pa strong" onClick={() => setOpen(true)}>Teach your agent</button></div>}
          {t && open && !sent && <Teach itemId="skills" t={t} skills={skills} act={act} placeholder="Teach your agent: what should it do next time?" onShut={() => setOpen(false)} setWriting={setWriting} writing={writing} />}
          {t?.taught && !open && <Taught t={t} act={act} sent={sent} redo={false} onEdit={() => setOpen(true)} />}
        </div>
      )}
    </div>
  )
}
