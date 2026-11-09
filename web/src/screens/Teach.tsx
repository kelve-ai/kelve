// Teaching a skill, a choice at a time (board DebriefPerSkill): one page per
// skill, added to as your agent works. Above, small and plain: what I did
// since you last taught it, one line that opens; my question, a line of why,
// and my ways, one line each, with their keys. Below, the sheet: the skill's
// own page, its section and last parts, then what's new. Everything new on
// the sheet goes into the skill as it is, your words and what you asked me
// to write. ⌘↵ adds it, and the page turns to the next. Code links open the
// code beside.

import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { post, postLeaving } from '../api/client'
import type { DebriefChangeView, Direction, SectionKind, TeachItem, TeachView } from '../api/types'
import { exampleChange } from '../example/debriefs'
import { exampleTeach, laterIn, lookIn, addIn } from '../example/teach'
import { hrefOf } from '../routes'
import { useLoad } from '../useLoad'
import { Key, keyOf, MAC } from '../ui/keys'
import { useToast } from '../ui/kit'
import { type Marking, MarkingContext, Prose } from '../ui/markdown'
import type { WriterHandle } from '../ui/Writer'
import { NotePage } from './Notebook'
import { type Hot, hotKey, Viewer, type Zoom } from './Viewer'
import '../styles/teach.css'

const COMMIT = MAC ? '⌘↵' : 'Ctrl+↵'
const SECTIONS: Array<{ kind: SectionKind; title: string }> = [
  { kind: 'watchOutFor', title: 'Watch out for' },
  { kind: 'howYouLikeIt', title: 'How you like it' },
  { kind: 'steps', title: 'Steps' },
]
const titleOf = (k: SectionKind) => SECTIONS.find((s) => s.kind === k)?.title ?? 'How you like it'

/** A code link's target, as the viewer marks it: `src/a.rs:4-9`. */
function hotOf(target: string): Hot | null {
  const m = /^(.+):(\d+)(?:-(\d+))?$/.exec(target)
  if (!m) return null
  return { path: m[1], from: Number(m[2]), to: Number(m[3] ?? m[2]) }
}

/** A way, as it starts what you write: its words as a sentence, and the why left for you. */
export function starterOf(w: Direction): string {
  const t = w.text.trim().replace(/[.;:,]+$/, '')
  return `${t.charAt(0).toUpperCase()}${t.slice(1)}, because `
}

/** The question a choice asks, as the page heads it. */
export function questionOf(i: TeachItem): string {
  if (i.caught) return i.caught.heading
  return i.choice?.ask ?? i.choice?.title ?? ''
}

export function Teach({ skill, example }: { skill: string; example?: boolean }) {
  const path = `/api/teach/${skill}`
  const loaded = useLoad<TeachView>(example ? null : path, ['debriefs', 'skills', 'asks'])
  const [mine, setMine] = useState<TeachView | null>(() => (example ? exampleTeach(skill, new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')) : null))
  // What the server said last, as an action answered: kept through a reload
  // of the same skill, which adding sets off, until the next action.
  useEffect(() => {
    const d = loaded.data
    if (!example && d) setMine((m) => (m?.last && !d.last && m.skill.name === d.skill.name ? { ...d, last: m.last } : d))
  }, [loaded.data, example])
  const v = mine
  const [toast, say] = useToast(3600)
  if (!v) {
    if (loaded.error) return <p className="tc-error" role="alert">{loaded.error}</p>
    return <div className="tc" aria-busy="true" />
  }
  const item = v.items[0]
  if (!item) return <Done v={v} example={example} />
  return (
    <>
      <Sheet key={`${item.debrief}:${item.key}`} v={v} item={item} skill={skill} example={example} set={setMine} say={say} />
      {toast}
    </>
  )
}

/** One choice: the brief above, the sheet below. */
function Sheet({ v, item, skill, example, set, say }: {
  v: TeachView
  item: TeachItem
  skill: string
  example?: boolean
  set: (v: TeachView) => void
  say: (t: string) => void
}) {
  const a = item.choice
  const ways = a?.ways ?? []
  const [open, setOpen] = useState(false)
  const [took, setTook] = useState<number | null>(null)
  const [section, setSection] = useState<SectionKind>(item.section)
  const [picking, setPicking] = useState(false)
  const [heading, setHeading] = useState(item.heading)
  const [busy, setBusy] = useState(false)
  const [hot, setHot] = useState<Hot | null>(null)
  const [zoom, setZoom] = useState<Zoom>('lines')
  const [file, setFile] = useState<string | null>(null)
  const [full, setFull] = useState(false)
  const handle = useRef<WriterHandle | null>(null)
  const text = useRef(item.sheet)
  const placed = useRef(new Set<number>((a?.questions ?? []).filter((q) => q.placed).map((q) => q.id)))
  const from = `/api/debriefs/${item.debrief}`
  const local = !!example
  const change = useLoad<DebriefChangeView>(!local && hot ? `${from}/change` : null, ['debriefs'])
  const whole = local ? exampleChange(String(item.debrief)) : change.data

  // ---- keeping the sheet as you write
  const where = useRef({ section, heading })
  where.current = { section, heading }
  const saving = useRef<number | null>(null)
  const save = useCallback((leaving = false) => {
    if (saving.current) window.clearTimeout(saving.current)
    saving.current = null
    if (local) return
    const body = { debrief: item.debrief, key: item.key, markdown: text.current, section: where.current.section, heading: where.current.heading, placed: [...placed.current] }
    if (leaving) postLeaving(`/api/teach/${skill}/sheet`, body)
    else void post(`/api/teach/${skill}/sheet`, body).catch(() => {})
  }, [item.debrief, item.key, skill, local])
  const keep = useCallback(() => {
    if (saving.current) window.clearTimeout(saving.current)
    saving.current = window.setTimeout(() => save(), 600)
  }, [save])
  useEffect(() => {
    const away = () => save(true)
    window.addEventListener('pagehide', away)
    return () => {
      window.removeEventListener('pagehide', away)
      if (saving.current) save(true)
    }
  }, [save])

  // ---- taking a way, and the rest of the keys
  const take = useCallback((n: number, tries = 0) => {
    const w = ways[n]
    if (!w) return
    const view = handle.current?.view()
    // The editor comes in a moment after the page: the way waits for it.
    if (!view) {
      if (tries < 100) window.setTimeout(() => take(n, tries + 1), 50)
      return
    }
    const words = starterOf(w)
    const was = view.state.doc.toString()
    const at = was.trim() ? `${was.trimEnd()}\n\n` : ''
    view.dispatch({ changes: { from: 0, to: was.length, insert: at + words }, selection: { anchor: at.length + words.length }, userEvent: 'input' })
    view.focus()
    setTook(n)
  }, [ways])
  const add = useCallback(async () => {
    if (busy) return
    const markdown = handle.current?.value() ?? text.current
    if (!markdown.trim()) return say('There’s nothing on the sheet yet. Take a way, or write what I should do next time.')
    setBusy(true)
    // What's added is the sheet as it is: a save still waiting would find the choice gone.
    if (saving.current) window.clearTimeout(saving.current)
    saving.current = null
    try {
      const body = { debrief: item.debrief, key: item.key, markdown, section, heading, placed: [...placed.current] }
      const next = local ? addIn(v, item, body) : await post<TeachView>(`/api/teach/${skill}/add`, body)
      set(next)
    } catch (e) {
      keep()
      say((e as Error).message)
    } finally {
      setBusy(false)
    }
  }, [busy, item, section, heading, skill, local, v, set, say, keep])
  const later = useCallback(async () => {
    try {
      save()
      set(local ? laterIn(v, item) : await post<TeachView>(`/api/teach/${skill}/later`, { debrief: item.debrief, key: item.key }))
    } catch (e) {
      say((e as Error).message)
    }
  }, [item, skill, local, v, set, say, save])
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
        e.preventDefault()
        void add()
        return
      }
      if (e.key === 'Escape') {
        if (picking) setPicking(false)
        else if (hot) setHot(null)
        return
      }
      const typing = e.target instanceof Element && !!e.target.closest('input, textarea, select, [contenteditable="true"]')
      const { key, held } = keyOf(e)
      if (e.metaKey || e.ctrlKey) return
      if (!typing && !held && /^[1-3]$/.test(key) && took === null && ways[Number(key) - 1]) {
        e.preventDefault()
        take(Number(key) - 1)
      } else if ((held || !typing) && key === 'z' && took !== null) {
        e.preventDefault()
        setTook(null)
      } else if (held && key === 'l') {
        e.preventDefault()
        void later()
      }
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [add, later, take, took, ways, hot, picking])

  // ---- code links open the code beside
  const marking = useMemo<Marking>(() => ({
    phrase: (target, words) => {
      const h = hotOf(target)
      if (!h) return words
      const on = !!hot && hotKey(hot) === hotKey(h)
      return (
        <a className={`rf${on ? ' hot' : ''}`} href={`#${target}`} onClick={(e) => {
          e.preventDefault()
          setZoom('lines')
          setHot(h)
        }}>{words}</a>
      )
    },
    term: (name) => name,
  }), [hot])
  // In the sheet, a phrase that leads to code does the same.
  const onSheet = (e: React.MouseEvent) => {
    const r = (e.target as Element).closest?.('[data-ref]')
    const h = r && hotOf(r.getAttribute('data-ref') ?? '')
    if (h) setHot(h)
  }

  const n = v.added + 1
  const isNew = v.skill.new
  const works = v.works
  const viewItem = a ? { id: item.key, title: a.title, view: a.lines } : null
  return (
    <div className={`dt tc${hot ? ' tc-code' : ''}`}>
      <main className="tc-page">
        <MarkingContext.Provider value={marking}>
          <section className="tc-brief" aria-label="My question">
            <header className="tc-skh">
              <b>{v.skill.title}</b>
              {isNew && <span className="tc-new">New</span>}
              <span className="tc-of">{n} of {v.of}</span>
            </header>
            {v.last && (
              <p className="tc-turn" role="status">
                <span className="tc-tick" aria-hidden="true" />
                <b>{v.last.said}</b> <a href={hrefOf(`skills/${v.last.skill}`, example)}>See it</a>
              </p>
            )}
            <p className="tc-since">
              <b>{isNew && works.length <= 1 ? 'From your latest work:' : `Since you last taught ${v.skill.title}:`}</b>{' '}
              {works.length === 1 ? works[0].title : `${works.length} pieces of work`}.{' '}
              <button type="button" className="tc-tog" aria-expanded={open} onClick={() => setOpen(!open)}>{open ? 'Hide' : 'Show'}</button>
            </p>
            {open && (
              <ul className="tc-works">
                {works.map((w) => (
                  <li key={w.debrief}>
                    <time dateTime={w.at}>{new Date(w.at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })}</time>
                    <div>
                      <b>{w.title}</b>
                      <Prose text={w.did} links="marked" />
                    </div>
                  </li>
                ))}
              </ul>
            )}
            <h2>{questionOf(item)}</h2>
            {item.caught ? (
              <p className="tc-why">{item.caught.kind === 'message' ? `You told me: “${item.caught.said}”` : `You changed it after I handed over: ${item.caught.said}`}</p>
            ) : (
              a && <div className="tc-why"><Prose text={a.why} links="marked" /></div>
            )}
            {ways.length > 0 && (took === null ? (
              <ol className="tc-ways" aria-label="Ways into a rule">
                {ways.map((w, i) => (
                  <li key={i}>
                    <button type="button" className="tc-way" onClick={() => take(i)}>
                      <kbd className="tc-n" aria-hidden="true">{i + 1}</kbd>
                      <span className="tc-wt"><Prose text={w.text} /></span>
                      {i === 0 && <span className="tc-tag">What I did</span>}
                    </button>
                    {w.here && <span className="tc-here"><Prose text={w.here} links="marked" /></span>}
                  </li>
                ))}
              </ol>
            ) : (
              <p className="tc-took">
                You took <b>{ways[took]?.text}</b>
                <button type="button" className="tc-again" onClick={() => setTook(null)}>Choose again<Key k="z" /></button>
              </p>
            ))}
          </section>

          <section className="tc-sheet" aria-label={`What goes into ${v.skill.title}`} onClick={onSheet}>
            <div className="tc-shd">
              <span className="tc-fn">{v.file}</span>
              {isNew && <span className="tc-new">New skill</span>}
              <span className="tc-goes">{isNew ? 'Made when you add this' : `Goes into ${v.skill.title} when you add it`}</span>
            </div>
            {isNew && (
              <>
                <h1 className="tc-skname">{v.title}</h1>
                {v.about && <p className="tc-skdesc">{v.about}</p>}
              </>
            )}
            <h3 className="tc-sec">
              <button type="button" className="tc-secp" aria-haspopup="menu" aria-expanded={picking} onClick={() => setPicking(!picking)}>
                {titleOf(section)} <i aria-hidden="true">▾</i>
              </button>
              {picking && (
                <span className="tc-menu" role="menu">
                  {SECTIONS.map((s) => (
                    <button key={s.kind} type="button" role="menuitemradio" aria-checked={s.kind === section} className={s.kind === section ? 'on' : ''} onClick={() => {
                      setSection(s.kind)
                      setPicking(false)
                      keep()
                    }}>{s.title}</button>
                  ))}
                </span>
              )}
            </h3>
            <ul className="tc-was">
              {(v.sections.find((s) => s.kind === section)?.last ?? []).map((h) => <li key={h}>{h}</li>)}
            </ul>
            <input
              className="tc-head"
              aria-label="The part’s heading"
              value={heading}
              placeholder="A few words for the habit"
              onChange={(e) => {
                setHeading(e.target.value)
                keep()
              }}
            />
            <div className="tc-doc">
              <NotePage
                a={a ?? null}
                ask={a ? (a.ask ?? a.title) : undefined}
                placed={placed.current}
                title={questionOf(item)}
                value={item.sheet}
                placeholder={`Take a way, or write here. Everything on this sheet goes into ${v.skill.title}.`}
                acts={{
                  ask: async (_n, question) => {
                    const next = local ? lookIn(v, item, question) : await post<TeachView>(`/api/teach/${skill}/look`, { debrief: item.debrief, key: item.key, question })
                    set(next)
                  },
                  forget: async (_n, research) => {
                    if (!local) set(await post<TeachView>(`/api/teach/${skill}/forget`, { debrief: item.debrief, key: item.key, research }))
                  },
                  explain: async () => {},
                  know: async () => {},
                }}
                handle={handle}
                autoFocus={false}
                onChange={(t) => {
                  text.current = t
                  keep()
                }}
                onCommit={() => void add()}
                onLeave={() => handle.current?.view()?.contentDOM.blur()}
                ideas={[]}
              />
            </div>
          </section>
        </MarkingContext.Provider>
        <div className="tc-foot">
          <button type="button" className="tc-main" disabled={busy} onClick={() => void add()}>{isNew ? `Start ${v.skill.title}` : `Add to ${v.skill.title}`}<kbd aria-hidden="true">{COMMIT}</kbd></button>
          <button type="button" onClick={() => void later()}>Not now<kbd aria-hidden="true">{MAC ? '⌥L' : 'Alt+L'}</kbd></button>
        </div>
      </main>
      {hot && (
        <Viewer
          from={from}
          local={local}
          change={whole}
          item={viewItem}
          hot={hot}
          refs={[]}
          zoom={zoom}
          file={file ?? hot.path}
          full={full}
          drawer={false}
          back={zoom === 'file' ? { label: 'Back to these lines', go: () => setZoom('lines') } : null}
          head={<button type="button" className="tc-close" onClick={() => setHot(null)}>Close<kbd aria-hidden="true">esc</kbd></button>}
          onZoom={setZoom}
          onFile={(p, line) => {
            setZoom('file')
            setFile(p)
            if (line) setHot({ path: p, from: line, to: line })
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

/** Nothing left for this skill: what was added, and the next skill. */
function Done({ v, example }: { v: TeachView; example?: boolean }) {
  const next = v.others[0]
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.key !== 'Enter' || e.metaKey || e.ctrlKey || e.altKey) return
      if (e.target instanceof Element && e.target.closest('input, textarea, button, a, [contenteditable="true"]')) return
      e.preventDefault()
      location.hash = hrefOf(next ? `teach/${next.skill.name}` : '', example)
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [next, example])
  const added = v.added
  const said: ReactNode = added === 0
    ? 'Nothing to teach it from for now.'
    : `${added === 1 ? 'One part' : `${added} parts`} added today. I’ll follow ${added === 1 ? 'it' : 'them'} from now on.`
  return (
    <div className="tc">
      <main className="tc-page">
        <section className="tc-done">
          {v.last && <p className="tc-turn" role="status"><span className="tc-tick" aria-hidden="true" /><b>{v.last.said}</b></p>}
          <h1>That’s {v.skill.title} for now.</h1>
          <p>{said}</p>
          {next ? (
            <p className="tc-also">
              <a href={hrefOf(`teach/${next.skill.name}`, example)}><b>{next.skill.new ? `Start a ${next.skill.title} skill` : `Teach ${next.skill.title}`}</b><Key k="↵" /></a>{' '}
              <span>{next.count === 1 ? 'One choice.' : `${next.count} choices.`}</span>
            </p>
          ) : (
            <p className="tc-also"><a href={hrefOf('', example)}><b>Back to home</b><Key k="↵" /></a></p>
          )}
          <p className="tc-also"><a href={hrefOf(`skills/${v.skill.name}`, example)}>See {v.skill.title}</a></p>
        </section>
      </main>
    </div>
  )
}
