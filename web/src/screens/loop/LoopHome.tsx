// Home, while kelve's own model has a key (board Ways): the work your agent
// handed over last, "Look over what it decided" (↵) and "or answer its three
// questions" (Q). Once, quietly, how often it followed your rules. While the
// log is being found, it says so; with nothing handed over yet, it says what
// will show up here. Under it, the personas, a line each: its name, how many
// rules, and which is on. 1 to 9 open one, and N makes a new one, named in
// place. Home is the one page: a persona opens from here, and Esc comes back.

import { useMemo, useRef, useState } from 'react'
import { flushSync } from 'react-dom'
import { post } from '../../api/client'
import type { LogView, PersonasView } from '../../api/types'
import { exampleLog, examplePersonas } from '../../example/persona'
import { count, inSentence, times } from '../../loop'
import { useLoad } from '../../useLoad'
import { useScreenKeys } from '../../ui/keys'
import { asOf, hrefTo, Write } from './Bits'
import '../../styles/persona.css'

/** In the example: the work as `as=loop…` draws it, or nothing handed over. */
function exampleLatest(as: string | null): LogView | null {
  if (as === 'loop-empty') return null
  return exampleLog(as === 'loop-reading' ? 'reading' : as === 'loop-rules' ? 'rules' : null)
}

export function LoopHome({ example }: { example?: boolean }) {
  const as = example ? asOf() : null
  const loaded = useLoad<LogView | null>(example ? null : '/api/log', ['debriefs', 'opened', 'asks', 'persona'])
  const fixture = useMemo(() => (example ? exampleLatest(as) : undefined), [example, as])
  const log = example ? fixture : loaded.data
  const ready = !!log && log.state === 'ready'
  const questions = log?.questions ?? 0
  const sets = useLoad<PersonasView>(example ? null : '/api/persona/personas', ['persona'])
  const shownSets = useMemo(() => (example ? examplePersonas(as) : undefined), [example, as])
  const [made, setMade] = useState<PersonasView | null>(null)
  const personas = (made ?? shownSets ?? sets.data)?.personas.filter((p) => p.kind !== 'placebo')
  const [naming, setNaming] = useState<string | null>(as === 'loop-naming' ? 'Side projects' : null)
  const [said, setSaid] = useState<string | null>(null)
  const namer = useRef<HTMLTextAreaElement>(null)
  const go = (path: string) => {
    location.hash = hrefTo(path, example)
  }
  /** A persona's page, by its place in the list: before there are any, the one that will be made. */
  const pathOf = (i: number) => (personas && personas.length > 0 ? `persona/${personas[i].id}` : 'decide')
  const startNaming = () => {
    flushSync(() => {
      setSaid(null)
      setNaming('')
    })
    namer.current?.focus({ preventScroll: true })
  }
  const make = async () => {
    const name = naming?.trim() ?? ''
    if (!name) {
      setNaming(null)
      return
    }
    if (example) {
      const was = personas ?? []
      setMade({ personas: [...was, { id: 10 + was.length, name, kind: 'fun', on: false, rules: 0, givenIn: [] }] })
    } else {
      try {
        setMade(null)
        await post<PersonasView>('/api/persona/personas', { name })
        sets.reload()
      } catch (e) {
        setSaid((e as Error).message)
        return
      }
    }
    setNaming(null)
    ;(document.activeElement as HTMLElement | null)?.blur()
  }
  useScreenKeys((k) => {
    if (naming !== null) {
      if (k.key === '↵') {
        void make()
        return true
      }
      if (k.key === 'esc') {
        setNaming(null)
        setSaid(null)
        ;(document.activeElement as HTMLElement | null)?.blur()
        return true
      }
      return false
    }
    if (k.writing) return false
    if (k.key === 'n') {
      startNaming()
      return true
    }
    const n = /^[1-9]$/.test(k.key) ? Number(k.key) : 0
    // Until the personas have come, a digit opens nothing: it could open the wrong one.
    if (n > 0 && personas && n <= Math.max(1, personas.length)) {
      go(pathOf(n - 1))
      return true
    }
    if (!log || !ready) return false
    if (k.key === '↵') {
      go(`log/${log.handover}`)
      return true
    }
    if (k.key === 'q' && questions > 0) {
      go(`log/${log.handover}/questions`)
      return true
    }
    return false
  })

  if (log === undefined) {
    if (loaded.error) return <div className="s"><p className="s-quiet" role="alert">{loaded.error}</p></div>
    return <div className="s" aria-busy="true" />
  }
  const list = (
    <section className="s-ps" aria-label="Personas">
      <h2>Personas</h2>
      {(!personas ? [] : personas.length > 0 ? personas : [{ id: 0, name: 'Work', rules: 0, on: true }]).map((p, i) => (
        <p key={p.id}>
          <a href={hrefTo(pathOf(i), example)} aria-keyshortcuts={i < 9 ? String(i + 1) : undefined}>{p.name}</a>
          <span className="s-faint">{p.rules === 0 ? 'no rules yet' : `${p.rules} ${p.rules === 1 ? 'rule' : 'rules'}`}{p.on ? ', on' : ''}</span>
          {i < 9 && <span className="s-k" aria-hidden="true">{i + 1}</span>}
        </p>
      ))}
      {naming !== null ? (
        <div className="s-wline">
          <Write ref={namer} value={naming} onChange={setNaming} placeholder="Its name" label="The new persona’s name" autoFocus />
          {naming.trim() && <span className="s-k" aria-hidden="true">↵</span>}
        </div>
      ) : (
        <p><button type="button" className="s-add" onClick={startNaming}>New persona<span className="s-k">N</span></button></p>
      )}
      {said && <p className="s-bad" role="alert">{said}</p>}
    </section>
  )
  if (log === null) {
    return (
      <div className="s" style={{ paddingTop: 160 }}>
        <h1 className="s-h">Nothing handed over yet</h1>
        <p className="s-quiet" style={{ margin: '18px 0 0' }}>When your agent hands work over, what it decided shows up here.</p>
        {list}
      </div>
    )
  }
  const rules = log.requests.flatMap((r) => r.steps).filter((s) => s.step === 'decision' && s.fromRecord != null).length
  return (
    <div className="s" style={{ paddingTop: 72 }}>
      <h1 className="s-h">Your agent handed over {inSentence(log.title)}</h1>
      {!ready ? (
        <p className={log.said ? 's-quiet' : 's-faint'} style={{ margin: '22px 0 0' }} role="status">{log.said ?? 'Reading what your agent did.'}</p>
      ) : (
        <>
          {rules > 0 && <p className="s-quiet" style={{ margin: '10px 0 0' }}>It followed your rules {times(rules)}.</p>}
          <p style={{ margin: '22px 0 0' }}>
            <a className="s-go" href={hrefTo(`log/${log.handover}`, example)}>Look over what it decided<span className="s-k" aria-hidden="true">↵</span></a>
          </p>
          {questions > 0 && (
            <p style={{ margin: '6px 0 0' }}>
              <a className="s-go s-quiet" href={hrefTo(`log/${log.handover}/questions`, example)} aria-keyshortcuts="Q">or answer its {questions === 1 ? 'one question' : `${count(questions)} questions`}<span className="s-k" aria-hidden="true">Q</span></a>
            </p>
          )}
        </>
      )}
      {list}
    </div>
  )
}
