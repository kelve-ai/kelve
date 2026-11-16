// A task (#/sim/<task>): a short paragraph, the situation and the context,
// then the flow, starting as Standard Co.'s, to make the person's own.
// Nothing sits under the flow, and nothing says whether it's right:
// whatever they write is. The gutter marks each line they've changed from
// the flow the task opened with, a square before its number.
//
// The files named in the paragraph open, read only, under it. Try it
// (⌘↵, or the top bar's) has kelve learn from the flow, then shows it
// beside a situation of the same kind (Try.tsx). The slim bar under the
// page says what the flow taught ("3 lines added to Pip, 1 updated ›",
// which opens What Pip learnt), the first task's hint, and Next once it's
// been tried. Language (?) opens the flow language, and the keys work
// wherever focus is.

import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import type { LearntView, TaskView } from '../../api/types'
import { Editor } from '../../editor/editor'
import { lex, namesOf } from '../../editor/lex'
import { Loading } from '../../Loader'
import { hrefOf } from '../../routes'
import { Key } from '../../ui/Key'
import { NeedsKey, useHasKey } from '../../ui/NeedsKey'
import { InTop } from '../../ui/TopBar'
import { Bar, FIRST, nextHref, TaskHead, TRY_KEY, useAround, useName, usePageKeys } from './Around'
import { changed as askChanged, exampleState, isFailing, keep, keptFor, learnt as loadLearnt, needsKey, offer as askOffer, onFailing, save, startTry, task as loadTask, triedHere } from './data'
import { FileLines } from './Format'
import { Language } from './Language'
import { Learnt } from './Learnt'

const touch = () => typeof matchMedia === 'function' && matchMedia('(hover: none)').matches

/** In the example, what its address asks for: a state of the flow (`as`), and a panel open (`panel`). */
function asked(example?: boolean): { as: string | null; panel: string | null } {
  if (!example) return { as: null, panel: null }
  const q = new URLSearchParams(location.hash.split('?')[1] ?? '')
  return { as: q.get('as'), panel: q.get('panel') }
}

/** The last thing Try it said here, by task, while kelve is open in this tab: what it taught, or that it taught nothing. */
const lastTry = new Map<string, LearntView>()

/** Keeps what a try taught, for the task's page to say when it's back. */
export function remember(task: string, l: LearntView) {
  lastTry.set(task, l)
}

export function TaskPage({ id, example }: { id: string; example?: boolean }) {
  const [t, setT] = useState<TaskView>()
  const [error, setError] = useState<string>()
  useEffect(() => {
    let live = true
    const { as } = asked(example)
    loadTask(id, example)
      .then(async (v) => {
        const state = example ? await exampleState(id, as) : null
        if (!live) return
        if (state) keep(v.id, { ...keptFor(v), flow: state.flow })
        else keptFor(v)
        setT(v)
      })
      .catch((e: Error) => live && setError(e.message))
    return () => {
      live = false
    }
  }, [id, example])
  if (error) return <Loading error={error} />
  if (!t) return <Loading />
  return <Task t={t} example={example} />
}

/** The paragraph: the situation, the files as names to open, and what to do. */
function intro(t: TaskView, open: string | null, toggle: (f: string) => void): ReactNode[] {
  let text = t.brief.trim()
  const unsaid = t.files.filter((f) => !text.includes(f.name)).map((f) => f.name)
  if (unsaid.length) text += ` The file${unsaid.length > 1 ? 's' : ''}: ${unsaid.join(', ')}.`
  text += ' Below is how Standard Co.’s agent would handle it. Change it to how your agent should.'
  const names = t.files.map((f) => f.name).sort((a, b) => b.length - a.length)
  if (!names.length) return [text]
  const re = new RegExp(`(${names.map((n) => n.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})`, 'g')
  return text.split(re).map((part, i) =>
    names.includes(part) ? (
      <button key={i} type="button" className="fln" aria-expanded={open === part} onClick={() => toggle(part)}>
        {part}
      </button>
    ) : (
      part
    ),
  )
}

function Task({ t, example }: { t: TaskView; example?: boolean }) {
  const names = useMemo(() => namesOf(t), [t])
  const host = useRef<HTMLDivElement>(null)
  const ed = useRef<Editor | null>(null)
  const around = useAround(t.id, example)
  const name = useName()
  const hasKey = useHasKey()
  const [fileOpen, setFileOpen] = useState<string | null>(null)
  const [panel, setPanel] = useState<'language' | 'learnt' | null>(() => asked(example).panel as 'language' | 'learnt' | null)
  const [learnt, setLearnt] = useState<LearntView | null>(() => lastTry.get(t.id) ?? null)
  const [tried, setTried] = useState(() => triedHere(t.id))
  const [trying, setTrying] = useState<{ key: boolean } | { said: string } | 'going' | null>(null)
  const [unsaved, setUnsaved] = useState(isFailing)
  useEffect(() => onFailing(setUnsaved), [])
  const live = useRef({ asking: 0, asked: 0 })
  const first = t.id === FIRST

  // What the flow taught, as it's kept, if it's been tried as it is.
  useEffect(() => {
    let on = true
    loadLearnt(t.id).then(
      (v) => {
        if (!on) return
        if (v.lines.length) {
          setLearnt(v)
          if (example) setTried(true)
        }
      },
      () => {},
    )
    return () => {
      on = false
    }
  }, [t.id, example])

  /** The lines changed from the flow the task opened with: a moment after it changes. */
  const marks = (text: string) => {
    const my = ++live.current.asked
    askChanged(t.id, { flow: text, met: [], ended: false }, example).then(
      (r) => my === live.current.asked && ed.current?.parts({ lines: new Set(r.changed.map((n) => n - 1)), heads: new Set(), note: '' }),
      () => {},
    )
  }

  // ---------------------------------------------------------------- Try it

  const tryIt = () => {
    setPanel(null)
    if (example || trying === 'going') return
    // With no key for kelve's model, it's asked for here first, without asking kelve.
    if (hasKey === false) return setTrying({ key: true })
    go()
  }
  const go = () => {
    setTrying('going')
    startTry(t.id).then(
      () => {
        setTried(true)
        location.hash = hrefOf(`sim/${encodeURIComponent(t.id)}/try`)
      },
      (e: Error) => setTrying(needsKey(e) ? { key: true } : { said: e.message }),
    )
  }
  const tryRef = useRef(tryIt)
  tryRef.current = tryIt

  // ---------------------------------------------------------------- the editor

  useEffect(() => {
    if (!host.current) return
    const e = new Editor(host.current, {
      value: keptFor(t).flow,
      label: 'Your flow',
      rows: 8,
      lex: (text) => lex(text, names),
      suggest: async (text, n, before) => (await askOffer(t.id, { flow: text, line: n + 1, before }, example)).offer,
      // A flow with nothing in it shows what a first line looks like at once; after that, offers wait for a pause.
      pause: (text, empty) => (!empty ? 700 : text.trim() ? 2000 : 0),
      eager: (text) => !text.trim(),
      run: () => tryRef.current(),
      change: (text) => {
        keep(t.id, { flow: text })
        save(t.id, text, example)
        window.clearTimeout(live.current.asking)
        live.current.asking = window.setTimeout(() => marks(text), 450)
      },
    })
    ed.current = e
    marks(e.value)
    if (!touch() && !triedHere(t.id) && !example) e.focus('end')
    return () => {
      window.clearTimeout(live.current.asking)
      e.dispose()
      ed.current = null
    }
    // The editor is made once for the task; what it calls reads the latest through refs.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [t.id])

  const light = (from: number[] | null) => ed.current?.lit(new Set((from ?? []).map((n) => n - 1)))

  // ---------------------------------------------------------------- the keys

  usePageKeys({
    tryIt: () => tryRef.current(),
    next: () => {
      if (!tried) return false
      location.hash = nextHref(around, example)
      return true
    },
    leave: () => {
      if (fileOpen) {
        setFileOpen(null)
        return true
      }
      if (ed.current?.offered()) return false
      location.hash = hrefOf('sim', example)
      return true
    },
    language: () => setPanel('language'),
  })

  // ---------------------------------------------------------------- the page

  const file = t.files.find((f) => f.name === fileOpen)
  const hint = first ? (
    tried ? (
      'Change a line, or add one, and Try it again.'
    ) : (
      <>
        <b>Start here.</b> This is a flow: one step a line, from the top. It’s how Standard Co.’s agent would do it. Make it how yours should, then Try it <Key k={TRY_KEY} />
      </>
    )
  ) : null
  return (
    <article className="pg full" aria-label={t.title}>
      <TaskHead around={around} example={example} />
      <InTop at="acts">
        <button type="button" className="hd-act main" onMouseDown={(e) => e.preventDefault()} onClick={tryIt} aria-keyshortcuts="Meta+Enter Control+Enter">
          {trying === 'going' ? 'Trying it' : 'Try it'}
          <Key k={TRY_KEY} />
        </button>
        <button type="button" className="hd-act" onMouseDown={(e) => e.preventDefault()} onClick={() => setPanel('language')} title="The flow language">
          Language
          <Key k="?" />
        </button>
      </InTop>
      <div className="pg-body">
        <p className="intro">{intro(t, fileOpen, (f) => setFileOpen(fileOpen === f ? null : f))}</p>
        {file && (
          <div className="fv" aria-label={file.name}>
            <FileLines text={file.lines.join('\n') || ' '} />
          </div>
        )}
        <div
          className="task-ed"
          ref={host}
          onClick={(e) => {
            // Under the flow is blank page: a click there puts the caret at the end.
            if (e.target === e.currentTarget) ed.current?.focus('end')
          }}
        />
        {unsaved && (
          <p className="unsaved-line" role="status">
            Not saved yet. Trying again.
          </p>
        )}
      </div>
      <Bar
        learnt={learnt}
        nothing={!!learnt && learnt.added + learnt.updated === 0 && lastTry.has(t.id)}
        name={name}
        hint={hint}
        next={tried ? { href: nextHref(around, example), last: !around?.next } : null}
        open={() => setPanel('learnt')}
      >
        {trying !== null && trying !== 'going' ? (
          'key' in trying ? (
            <NeedsKey what="Try it" kept={go} />
          ) : (
            <span className="bar-h" role="alert">
              {trying.said}
            </span>
          )
        ) : null}
      </Bar>
      {panel === 'language' && <Language onClose={() => setPanel(null)} />}
      {panel === 'learnt' && learnt && <Learnt view={learnt} name={name} light={light} onClose={() => setPanel(null)} />}
    </article>
  )
}
