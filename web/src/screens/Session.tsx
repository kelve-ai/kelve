// A session in the log (#/log/<session>), in the editor's look, read only:
// a line each, with its real number, kelve's lines on their tint, what came
// back at a step's end (a failure in red), and "your way" in green on each
// step that did what a line kelve gave said. The rail has what was asked,
// when, on which agent, how many reminders, and "Did it your way N times",
// which steps through those moments one at a time.
//
// What shows at first: what the person asked, each of kelve's lines with
// the step before and after it, every `say`, and every "your way". The rest
// folds into "⋯ 357 lines", which opens 300 at a time.
//
// Pointing at one of the agent's own lines shows a + in the gutter: what it
// should have done, written under it in a flow's words, kept with ⌘↵ (or
// left with escape). kelve makes a line of it (it needs the key, asked for
// there), and it shows under the step with its square and "kelve learnt
// this".

import { Fragment, useEffect, useMemo, useRef, useState } from 'react'
import { changed, post } from '../api/client'
import type { InsteadOffer, LineView, SessionLine, SessionView } from '../api/types'
import { Editor, lineHTML } from '../editor/editor'
import { lex, namesIn, readLine, type Names } from '../editor/lex'
import { Loading } from '../Loader'
import type { PageProps } from '../routes'
import { Key } from '../ui/Key'
import { NeedsKey, useHasKey } from '../ui/NeedsKey'
import { useLoad } from '../useLoad'
import { needsKey } from './sandbox/data'
import { TRY_KEY, usePageKeys } from './sandbox/Around'
import { clock, count, day, shownInExample, yourWay } from './rooms'

/** The agent's own lines: what it should have done instead can be written under each. */
const ITS_OWN = ['read', 'search', 'edit', 'run', 'hand', 'ask', 'plan', 'think', 'say']

/** How many folded lines open at a time. */
const AT_ONCE = 300

/** Which line the address asks for: `?line=7`. */
function lineAsked(): number | null {
  const n = Number(new URLSearchParams(location.hash.split('?')[1] ?? '').get('line'))
  return Number.isInteger(n) && n > 0 ? n : null
}

/** What came back, in a few words at the line's end: the end of a run's output, an edit's lines added and taken out, how long a file read was, the answer to a question. */
function result(l: SessionLine): string {
  const back = l.back?.trim()
  if (!back) return ''
  const lines = back.split('\n')
  if (l.kind === 'run') {
    const last = lines.filter((x) => x.trim() && !x.startsWith('$ ')).pop() ?? ''
    return last.length > 72 ? `${last.slice(0, 71)}…` : last
  }
  if (l.kind === 'edit') {
    const add = lines.filter((x) => x.startsWith('+ ')).length
    const del = lines.filter((x) => x.startsWith('- ')).length
    return add || del ? `+${add} −${del}` : ''
  }
  if (l.kind === 'read') return count(lines.length, 'line')
  if (l.kind === 'ask') {
    const said = lines.filter((x) => x.trim()).pop() ?? ''
    return said.length > 72 ? `${said.slice(0, 71)}…` : said
  }
  return ''
}

export function Session({ params, example }: PageProps) {
  const loaded = useLoad<SessionView>(`/api/sessions/${encodeURIComponent(params.session)}`, ['persona', 'log'])
  const s = loaded.data
  if (loaded.error && !s) return <Loading error={loaded.error} />
  if (!s) return <section className="pg ses" aria-label="A session" aria-busy="true" />
  return <Lines key={s.id} s={s} example={example} />
}

function Lines({ s, example }: { s: SessionView; example?: boolean }) {
  const L = s.lines
  const names = useMemo(() => namesIn(L.map((l) => l.text)), [L])
  const ways = useMemo(() => new Set(s.yourWay.map((w) => w.n)), [s.yourWay])
  const reminders = L.filter((l) => l.kind === 'kelve').length
  // What shows without opening anything: by index, from 0.
  const kept = useMemo(() => {
    const k = new Set<number>([L.length - 1])
    L.forEach((l, i) => {
      if (l.kind === 'you' || l.kind === 'say' || ways.has(l.n) || l.instead.length) k.add(i)
      if (l.kind === 'kelve') for (const j of [i - 1, i, i + 1]) if (j >= 0 && j < L.length) k.add(j)
    })
    const asked = lineAsked()
    if (asked) k.add(asked - 1)
    return k
  }, [L, ways])
  const [open, setOpen] = useState<Set<number>>(() => new Set())
  const [writing, setWriting] = useState<number | null>(() => {
    const n = Number(shownInExample(example, 'write'))
    return n ? n - 1 : null
  })
  const [mine, setMine] = useState<Map<number, LineView[]>>(() => new Map())
  const [step, setStep] = useState(-1)
  const [hit, setHit] = useState<number | null>(null)
  const box = useRef<HTMLDivElement>(null)
  const shown = (i: number) => kept.has(i) || open.has(i) || writing === i || mine.has(L[i].n)

  // The line the address asked for, in view.
  useEffect(() => {
    const n = lineAsked()
    if (n) box.current?.querySelector(`[data-n="${n}"]`)?.scrollIntoView({ block: 'center' })
  }, [])

  /** The next time it did it their way, into view, lit for a moment. */
  const nextWay = () => {
    if (!s.yourWay.length) return
    const i = (step + 1) % s.yourWay.length
    setStep(i)
    const n = s.yourWay[i].n
    setHit(n)
    window.setTimeout(() => setHit((h) => (h === n ? null : h)), 1400)
    requestAnimationFrame(() => box.current?.querySelector(`[data-n="${n}"]`)?.scrollIntoView({ block: 'center', behavior: 'smooth' }))
  }

  const fold = (a: number, b: number) => (
    <button
      key={`f${a}`}
      type="button"
      className="el fold"
      title={`Show ${Math.min(AT_ONCE, b - a + 1).toLocaleString('en-GB')} more`}
      onClick={() =>
        setOpen((was) => {
          const next = new Set(was)
          for (let x = a; x <= Math.min(b, a + AT_ONCE - 1); x++) next.add(x)
          return next
        })
      }
    >
      <span className="no" />
      <span className="tx">⋯ {(b - a + 1).toLocaleString('en-GB')} lines</span>
    </button>
  )

  const rows: React.ReactNode[] = []
  for (let i = 0; i < L.length; ) {
    if (shown(i)) {
      const at = i
      const l = L[at]
      const theirs = [...l.instead, ...(mine.get(l.n) ?? []).filter((x) => !l.instead.some((y) => y.id === x.id))]
      rows.push(
        <Fragment key={l.n}>
          <Row l={l} names={names} way={ways.has(l.n)} hit={hit === l.n} add={ITS_OWN.includes(l.kind) && writing === null ? () => setWriting(at) : undefined} />
          {theirs.map((x) => (
            <Theirs key={x.id} x={x} names={names} />
          ))}
          {writing === at && (
            <Instead
              s={s}
              l={l}
              names={names}
              example={example}
              done={(x) => {
                setWriting(null)
                if (x) setMine((m) => new Map(m).set(l.n, [...(m.get(l.n) ?? []), x]))
              }}
            />
          )}
        </Fragment>,
      )
      i++
      continue
    }
    let j = i
    while (j + 1 < L.length && !shown(j + 1)) j++
    if (j - i < 2) for (let x = i; x <= j; x++) rows.push(<Row key={L[x].n} l={L[x]} names={names} way={false} hit={false} add={ITS_OWN.includes(L[x].kind) && writing === null ? ((at) => () => setWriting(at))(x) : undefined} />)
    else rows.push(fold(i, j))
    i = j + 1
  }

  return (
    <section className="pg ses" aria-label={s.title}>
      <header className="pg-rail">
        <h1 className="sh">{s.title}</h1>
        <p className="sm">
          {day(s.started)}, {clock(s.started)}, {s.agent}, {count(reminders, 'reminder')}
        </p>
        {s.yourWay.length > 0 && (
          <button type="button" className="wayb" title="Go to the next one" onClick={nextWay}>
            {step < 0 ? yourWay(s.yourWay.length) : `Did it your way: ${step + 1} of ${s.yourWay.length}`}
          </button>
        )}
      </header>
      <div className="pg-body">
        <div className="ed ro log" ref={box}>
          {rows}
        </div>
      </div>
    </section>
  )
}

/** One line of the session: its number (a + over it, to write what it should have done), its words, coloured, and what came back. */
function Row({ l, names, way, hit, add }: { l: SessionLine; names: Names; way: boolean; hit: boolean; add?: () => void }) {
  const r = result(l)
  return (
    <div className={`el k-${l.kind}${l.failed ? ' bad' : ''}${hit ? ' hit' : ''}`} data-n={l.n}>
      <span className="no">{l.n}</span>
      {add && (
        <button type="button" className="add" aria-label={`Write what it should have done, after line ${l.n}`} onClick={add}>
          +
        </button>
      )}
      <span className="tx">
        {l.kind === 'you' || l.kind === 'kelve' ? (
          <>
            <span className={`t-${l.kind}`}>{l.kind}</span>
            <span className="t-punc">:</span> <span className={l.kind === 'kelve' ? 't-kt' : 't-said'}>{l.text}</span>
          </>
        ) : (
          <span dangerouslySetInnerHTML={{ __html: lineHTML(l.text, readLine(l.text, names)) }} />
        )}
        {r && <span className={`res${l.failed ? ' bad' : ''}`}>→ {r}</span>}
        {!r && l.failed && <span className="res bad">failed</span>}
        {way && <span className="res yw">your way</span>}
      </span>
    </div>
  )
}

/** What the person wrote it should have done, kept under the step: their words, with the square, and that kelve learnt it. */
function Theirs({ x, names }: { x: LineView; names: Names }) {
  const words = x.said.length ? x.said : [x.sentence]
  return (
    <>
      {words.map((w, k) => (
        <div key={k} className="el mine part" title={x.sentence}>
          <span className="no" />
          <i className="pk" />
          <span className="tx">
            <span dangerouslySetInnerHTML={{ __html: lineHTML(w, readLine(w, names)) }} />
            {k === 0 && <span className="res lrn">kelve learnt this</span>}
          </span>
        </div>
      ))}
    </>
  )
}

/**
 * What it should have done, written under a step in a flow's words. ⌘↵
 * keeps it, escape leaves it. With no key for kelve's model, kelve asks
 * for one here, and what was written waits for it.
 */
function Instead({ s, l, names, example, done }: { s: SessionView; l: SessionLine; names: Names; example?: boolean; done: (x: LineView | null) => void }) {
  const host = useRef<HTMLDivElement>(null)
  const ed = useRef<Editor | null>(null)
  const hasKey = useHasKey()
  const [busy, setBusy] = useState(false)
  const [asked, setAsked] = useState(false)
  const [said, setSaid] = useState<string>()
  /** Keeps it; `given`, a key was just given here, so kelve is asked whatever the page knew. */
  const keep = async (given = false) => {
    const wrote = ed.current?.value.trim() ?? ''
    if (!wrote) return done(null)
    if (busy) return
    if (example) return setSaid('The example can’t be changed: it’s there to look at.')
    // With no key for kelve's model, it's asked for here first, without asking kelve.
    if (hasKey === false && !given) return setAsked(true)
    setBusy(true)
    setSaid(undefined)
    try {
      const x = await post<LineView>(`/api/sessions/${encodeURIComponent(s.id)}/instead`, { line: l.n, wrote })
      changed('persona', 'log')
      done(x)
    } catch (e) {
      if (needsKey(e)) setAsked(true)
      else setSaid((e as Error).message)
    } finally {
      setBusy(false)
    }
  }
  const keepRef = useRef(keep)
  keepRef.current = keep
  useEffect(() => {
    if (!host.current) return
    const e = new Editor(host.current, {
      value: '',
      label: 'What it should have done',
      rows: 1,
      lex: (text) => lex(text, names),
      suggest: example ? undefined : async (_text, _n, before) => (await post<InsteadOffer>(`/api/sessions/${encodeURIComponent(s.id)}/offer`, { before })).offer,
      run: () => void keepRef.current(),
    })
    ed.current = e
    e.focus('end')
    host.current.scrollIntoView({ block: 'nearest' })
    return () => {
      e.dispose()
      ed.current = null
    }
    // Made once, for the line it's under.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])
  usePageKeys({
    tryIt: () => void keepRef.current(),
    leave: () => {
      done(null)
      return true
    },
  })
  return (
    <div className="el iw">
      <span className="no" />
      <div className="tx">
        <div ref={host} />
        <p className="iacts">
          <button type="button" className="keep" onClick={() => void keep()}>
            {busy ? 'Keeping it' : 'Keep'}
            <Key k={TRY_KEY} />
          </button>
          <button type="button" onClick={() => done(null)}>
            Never mind
            <Key k="esc" />
          </button>
        </p>
        {said && (
          <p className="iacts" role="alert">
            {said}
          </p>
        )}
        {asked && (
          <NeedsKey
            what="Keeping what it should have done"
            kept={() => {
              setAsked(false)
              void keep(true)
            }}
          />
        )}
      </div>
    </div>
  )
}
