// Try it (#/sim/<task>/try): what the flow taught first, in the bar; then
// a new situation of the same kind; then the person's own coding agent on
// it twice, side by side, each as it arrives: "Without kelve", and with
// kelve, named with its model ("Claude Code, Opus 5.5"). Where the run
// with kelve does what the person's flow does at the same moment, its step
// is marked, with the line of theirs it follows. Nothing says which is
// better. While each part is being written, it says so, in the editor's
// look; a pair made already for the same flow and lines comes at once.
// What kelve couldn't do, or did instead (their model, in kelve's own
// agent), it says plainly.

import { useEffect, useMemo, useRef, useState } from 'react'
import { get, onChange } from '../../api/client'
import type { TaskView, TryRun, TryView } from '../../api/types'
import { lineHTML } from '../../editor/editor'
import { namesIn, readLine } from '../../editor/lex'
import { hrefOf } from '../../routes'
import { Bar, FIRST, nextHref, TaskHead, useAround, useName, usePageKeys } from './Around'
import { aTry, frameNow, task as loadTask } from './data'
import { Learnt } from './Learnt'
import { remember } from './Task'

/** How often a try is asked after, besides what the server says as it changes. */
const EVERY = 2500

/** A run's flow, read only, in the editor's look: kelve's lines on their tint, and steps that follow the person's flow marked. */
function Run({ run, theirs }: { run: TryRun; theirs: string[] }) {
  const names = useMemo(() => namesIn(run.lines.map((l) => l.text)), [run.lines])
  return (
    <div className="ed ro tryed">
      <div className="ed-hl">
        {run.lines.map((l, i) => {
          const mine = l.theirs !== null && l.kind !== 'you' && l.kind !== 'kelve'
          const from = mine && l.theirs !== null ? theirs[l.theirs - 1]?.trim() : ''
          return (
            <div key={i} className={`el k-${l.kind}${mine ? ' part' : ''}`} title={mine ? `From your flow, line ${l.theirs}${from ? `: ${from}` : ''}` : undefined}>
              <i className="pk" />
              <span className="no">{i + 1}</span>
              <span className="tx">
                {l.kind === 'you' || l.kind === 'kelve' ? (
                  <>
                    <span className={`t-${l.kind}`}>{l.kind}:</span> <span className={l.kind === 'you' ? 't-yous' : 't-said'}>{l.text}</span>
                  </>
                ) : (
                  <span dangerouslySetInnerHTML={{ __html: lineHTML(l.text, readLine(l.text, names)) }} />
                )}
                {l.failed && <span className="t-bad">{'   '}failed</span>}
              </span>
            </div>
          )
        })}
      </div>
    </div>
  )
}

/** What kelve says of a try, with Settings a way there: to let it start the agent, or to give a key. */
function Said({ text, example }: { text: string; example?: boolean }) {
  const at = text.indexOf('Settings')
  if (at < 0) return <>{text}</>
  const to = /\bkey\b/.test(text) ? 'settings/model' : 'settings/agents'
  return (
    <>
      {text.slice(0, at)}
      <a href={hrefOf(to, example)}>Settings</a>
      {text.slice(at + 'Settings'.length)}
    </>
  )
}

/** What's still being written, in the editor's look. */
function Writing() {
  return (
    <div className="ed ro tryed writing">
      <div className="ed-hl">
        <div className="el">
          <i className="pk" />
          <span className="no">1</span>
          <span className="tx">writing…</span>
        </div>
      </div>
    </div>
  )
}

/** A try, followed as it goes: asked for again as the server says it changed, and every few seconds until it's done. */
export function useTry(tryId: string | undefined, example?: boolean, seen?: (v: TryView) => void): { view: TryView | null; missing: string | null } {
  const [view, setView] = useState<TryView | null>(null)
  const [missing, setMissing] = useState<string | null>(null)
  const told = useRef(seen)
  told.current = seen
  useEffect(() => {
    setView(null)
    setMissing(null)
    if (!tryId) return
    let on = true
    let timer = 0
    const load = () =>
      (example ? get<TryView>(`/api/tries/${tryId}`) : aTry(tryId)).then(
        (v) => {
          if (!on) return
          setView(v)
          told.current?.(v)
          window.clearTimeout(timer)
          if (!example && v.state !== 'done' && v.state !== 'failed') timer = window.setTimeout(load, EVERY)
        },
        (e: Error) => on && setMissing(e.message),
      )
    void load()
    const off = example ? undefined : onChange(['try'], (ev) => ev?.type === 'try' && ev.id === tryId && void load())
    return () => {
      on = false
      window.clearTimeout(timer)
      off?.()
    }
  }, [tryId, example])
  return { view, missing }
}

/**
 * The pair, as it arrives: the situation, then the run without kelve and
 * the one with it, side by side, the steps of the one with kelve that do
 * what the person's flow (`theirs`, its lines) does marked.
 */
export function Pair({ view, theirs, name, example }: { view: TryView | null; theirs: string[]; name: string; example?: boolean }) {
  const state = view?.state ?? 'learning'
  const failed = state === 'failed'
  const marked = view?.with?.lines.some((l) => l.theirs !== null && l.kind !== 'you' && l.kind !== 'kelve') ?? false
  const runs = !failed || view?.without || view?.with
  return (
    <>
      {view?.situation ? (
        <p className="intro">A new situation of the same kind. {view.situation.text}</p>
      ) : (
        !failed && <p className="intro writing">{state === 'learning' ? 'Learning from your flow…' : 'Writing a new situation of the same kind…'}</p>
      )}
      {view?.said && (
        <p className="try-said" role={failed ? 'alert' : undefined}>
          <Said text={view.said} example={example} />
        </p>
      )}
      {failed && !view?.said && <p className="try-said">This try stopped. Try it again.</p>}
      {runs && (
        <div className="two">
          <section aria-label="Without kelve">
            <h2>
              Without kelve{view?.agent && <span>{view.agent}</span>}
            </h2>
            {view?.without ? <Run run={view.without} theirs={[]} /> : !failed && <Writing />}
            {view?.without?.error && <p className="run-said">{view.without.error}</p>}
          </section>
          <section aria-label={`${name}, with kelve`}>
            <h2>
              {name === 'your agent' ? 'With kelve' : `${name}, with kelve`}
              {view?.agent && <span>{view.agent}</span>}
            </h2>
            {view?.with ? <Run run={view.with} theirs={theirs} /> : !failed && <Writing />}
            {view?.with?.error && <p className="run-said">{view.with.error}</p>}
          </section>
        </div>
      )}
      {state === 'done' && view?.with && (
        <p className="tkey">
          {marked ? (
            <>
              <i className="sq" />
              Marked: where {name} does what your flow does, at the same moment.
            </>
          ) : (
            `${name[0].toUpperCase()}${name.slice(1)} has nothing of yours for this yet.`
          )}
        </p>
      )}
    </>
  )
}

export function TryPage({ id, example }: { id: string; example?: boolean }) {
  const around = useAround(id, example)
  const name = useName()
  const [t, setT] = useState<TaskView>()
  const [panel, setPanel] = useState(false)
  const tryId = example ? 'example' : frameNow().tries[id]
  const { view, missing } = useTry(tryId, example, (v) => v.learnt && remember(id, v.learnt))

  useEffect(() => {
    void loadTask(id, example).then(setT, () => {})
  }, [id, example])

  usePageKeys({
    next: () => {
      location.hash = nextHref(around, example)
      return true
    },
    leave: () => false,
  })

  const theirs = (t?.flow ?? t?.start ?? '').split('\n')
  const state = view?.state ?? 'learning'
  const failed = state === 'failed'
  const first = id === FIRST && Object.keys(frameNow().tries).length <= 1
  const back = hrefOf(`sim/${encodeURIComponent(id)}`, example)

  return (
    <article className="pg full" aria-label="Try it">
      <TaskHead around={around} example={example} />
      <div className="pg-body">
        {!tryId && !example ? (
          <p className="intro">
            This task hasn’t been tried here yet. <a href={back}>Go back to your flow</a> and Try it.
          </p>
        ) : missing ? (
          <p className="intro">
            {missing} <a href={back}>Go back to your flow</a> and Try it again.
          </p>
        ) : (
          <Pair view={view} theirs={theirs} name={name} example={example} />
        )}
      </div>
      <Bar
        learnt={view?.learnt ?? null}
        nothing={!!view?.learnt && view.learnt.added + view.learnt.updated === 0}
        name={name}
        hint={state === 'learning' ? 'Learning from your flow…' : first && !failed ? `Where ${name}’s steps come from yours, they’ll be marked. Esc goes back to your flow.` : null}
        next={{ href: nextHref(around, example), last: !around?.next }}
        open={() => setPanel(true)}
      />
      {panel && view?.learnt && <Learnt view={view.learnt} name={name} light={() => {}} onClose={() => setPanel(false)} />}
    </article>
  )
}
