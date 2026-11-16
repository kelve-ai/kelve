// Who is it? (#/quarters/who): the agent's character, written in the
// editor, from the quarters. Its keys are already there, each with an
// example, faint, while nothing's written after it; any can be filled in,
// the rest left. It's kept as it's written, and kept, kelve compiles it.
// Folded at the foot, what kelve tells the agent as a session starts,
// built from this file and every learnt line. Escape leaves, even from the
// file.

import { useEffect, useMemo, useRef, useState } from 'react'
import type { PersonaView, TaskView } from '../api/types'
import { Editor } from '../editor/editor'
import { lex, namesOf } from '../editor/lex'
import { Loading } from '../Loader'
import { hrefOf, type PageProps } from '../routes'
import { useLoad } from '../useLoad'
import { called } from '../words'
import { shownInExample } from './rooms'
import { usePageKeys } from './sandbox/Around'
import { CHARACTER, isFailing, onFailing, save, task as loadTask } from './sandbox/data'

export function WhoIs({ example }: PageProps) {
  const [t, setT] = useState<TaskView>()
  const [error, setError] = useState<string>()
  useEffect(() => {
    let live = true
    loadTask(CHARACTER, example).then(
      (v) => live && setT(v),
      (e: Error) => live && setError(e.message),
    )
    return () => {
      live = false
    }
  }, [example])
  usePageKeys({
    leave: () => {
      location.hash = hrefOf('quarters', example)
      return true
    },
  })
  if (error) return <Loading error={error} />
  if (!t) return <Loading />
  return <File t={t} example={example} />
}

function File({ t, example }: { t: TaskView; example?: boolean }) {
  const persona = useLoad<PersonaView>('/api/persona', ['persona']).data
  const name = called(persona?.name)
  const names = useMemo(() => namesOf(t), [t])
  const host = useRef<HTMLDivElement>(null)
  const [told, setTold] = useState(() => !!shownInExample(example, 'told'))
  const [unsaved, setUnsaved] = useState(isFailing)
  useEffect(() => onFailing(setUnsaved), [])

  useEffect(() => {
    if (!host.current) return
    const examples = new Map(t.prompts.map((p) => [p.prompt.toLowerCase(), p.answer]))
    const e = new Editor(host.current, {
      value: t.flow ?? t.start,
      label: `Who is ${name}?`,
      rows: 7,
      lex: (text) => lex(text, names),
      change: (text) => save(CHARACTER, text, example),
      faint: (raw) => {
        const m = /^\s*([^:#>]+):(\s*)$/.exec(raw)
        const eg = m && examples.get(m[1].trim().toLowerCase())
        return eg ? `${m[2] ? '' : ' '}${eg}` : ''
      },
    })
    if (!matchMedia('(hover: none)').matches && !example) e.line(0)
    return () => e.dispose()
    // The editor is made once for the file.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [t])

  return (
    <section className="pg who" aria-label={`Who is ${name}?`}>
      <header className="pg-rail">
        <h1>Who is {name}?</h1>
      </header>
      <div className="pg-body">
        <p className="intro">Write who {name} is. Fill in any, leave the rest.</p>
        <div className="who-ed" ref={host} />
        {unsaved && (
          <p className="unsaved-line" role="status">
            Not saved yet. Trying again.
          </p>
        )}
        <div className={`told${told ? ' open' : ''}`}>
          <button type="button" className="tq" aria-expanded={told} onClick={() => setTold(!told)}>
            What kelve tells {name}
            <span className="chev" aria-hidden="true">
              ›
            </span>
          </button>
          {told && <pre className="said">{persona?.start || 'Nothing yet.'}</pre>}
        </div>
      </div>
    </section>
  )
}
