// The quarters (#/quarters): the person's agent, with the window to itself.
//
// The rail: its name, written in place; a switch for each coding agent it's
// in (on, kelve gives its lines there); a hairline; then what the quarters
// do: Who is it? (its character's file), Compare with standard (once it has
// learnt something), and Change look (naming it again).
//
// The page: its lines, grouped by the moment each is about, in the order
// work goes, each as a few words with how it's been used ("Followed 12 of
// 14 times", "Given 9 times", "Not given yet"). Opened, a line shows in
// full, with the person's own words in the editor's colours, where it was
// taught and when, Change (in their words: kelve reads it as a line and
// checks it before keeping it) and Take it out.

import { useEffect, useMemo, useState } from 'react'
import { changed, put } from '../api/client'
import type { LineView, PersonaView } from '../api/types'
import { lineHTML } from '../editor/editor'
import { namesIn, readLine } from '../editor/lex'
import { hrefOf, type PageProps } from '../routes'
import { Key } from '../ui/Key'
import { NOT_A_LOGIN } from '../ui/kit'
import { useScreenKeys } from '../ui/keys'
import { useLoad } from '../useLoad'
import { called } from '../words'
import { changeLine, takeOut } from './sandbox/data'
import { inFull } from './sandbox/Learnt'
import { dayMonth, originHref, shownInExample } from './rooms'

export function Quarters({ example }: PageProps) {
  // How each line has been used changes as the agent works: the log's changes are the quarters' too.
  const persona = useLoad<PersonaView>('/api/persona', ['persona', 'log'])
  const p = persona.data
  const [said, setSaid] = useState<string>()
  const [open, setOpen] = useState<number | null>(() => Number(shownInExample(example, 'open')) || null)
  /** Lines put in the person's own words here: each is a new line, kept in place of the old. */
  const [theirs, setTheirs] = useState<Set<number>>(() => new Set())
  useScreenKeys((k) => {
    if (k.key !== 'esc' || open === null || k.writing) return false
    setOpen(null)
    return true
  })
  if (!p) return <section className="pg" aria-label="Quarters" aria-busy="true" />
  const lines = p.areas.reduce((n, a) => n + a.lines.length, 0)
  const name = called(p.name)
  return (
    <section className="pg quarters" aria-label="Quarters">
      <header className="pg-rail">
        <h1 className="q-title">
          <Name
            name={p.name}
            keep={(n) =>
              put('/api/persona/name', { name: n }).then(
                () => {
                  changed('persona')
                  return true
                },
                (e: Error) => {
                  setSaid(e.message)
                  return false
                },
              )
            }
          />
        </h1>
        {p.agents.length ? (
          <div className="q-on" role="group" aria-label={`Where ${name} is on`}>
            {p.agents.map((a) => (
              <button
                key={a.agent}
                type="button"
                className="sw"
                role="switch"
                aria-checked={a.on}
                onClick={() => void put('/api/persona/agents', { agent: a.agent, on: !a.on }).then(() => changed('persona'), (e: Error) => setSaid(e.message))}
              >
                <i />
                {a.name}
              </button>
            ))}
          </div>
        ) : (
          <p className="q-on">
            Not on in any agent yet. <a href={hrefOf('settings/agents', example)}>Agents</a>
          </p>
        )}
        <nav className="q-acts" aria-label={name}>
          <a href={hrefOf('quarters/who', example)}>Who is {name}?</a>
          {lines > 0 && <a href={hrefOf('quarters/compare', example)}>Compare with standard</a>}
          <a href={hrefOf('quarters/look', example)}>Change look</a>
        </nav>
      </header>
      <div className="pg-body">
        {said && (
          <p className="q-said" role="alert">
            {said}
          </p>
        )}
        {lines === 0 ? (
          <p className="yet">
            Nothing learnt yet. <a href={hrefOf('sim', example)}>Sandbox</a>
          </p>
        ) : (
          <div className="traits">
            {p.areas.map((a) => (
              <div key={a.area} className="area-lines">
                <h2 className="how">{a.title}</h2>
                {a.lines.map((l) => (
                  <Trait
                    key={l.id}
                    line={l}
                    open={open === l.id}
                    theirs={theirs.has(l.id)}
                    toggle={() => setOpen(open === l.id ? null : l.id)}
                    changed={(id) => {
                      setTheirs((t) => new Set(t).add(id))
                      setOpen(id)
                    }}
                    example={example}
                  />
                ))}
              </div>
            ))}
          </div>
        )}
      </div>
    </section>
  )
}

/** Its name, written where it stands, kept as it's left. */
function Name({ name, keep }: { name: string; keep: (name: string) => Promise<boolean> }) {
  const [v, setV] = useState(name)
  useEffect(() => setV(name), [name])
  const done = async () => {
    const t = v.split(/\s+/).filter(Boolean).join(' ')
    if (!t || t === name) return setV(name)
    if (!(await keep(t))) setV(name)
  }
  return (
    <input
      {...NOT_A_LOGIN}
      className="q-name"
      type="text"
      aria-label="Its name"
      placeholder="Give it a name"
      spellCheck={false}
      maxLength={24}
      value={v}
      onChange={(e) => setV(e.target.value)}
      onBlur={() => void done()}
      onKeyDown={(e) => {
        if (e.key === 'Enter') e.currentTarget.blur()
        if (e.key === 'Escape') {
          e.preventDefault()
          e.stopPropagation()
          setV(name)
          requestAnimationFrame(() => (e.target as HTMLInputElement).blur())
        }
      }}
    />
  )
}

/** A line, as a few words and how it's been used; opened, in full, where it came from, Change and Take it out. */
function Trait({ line, open, theirs, toggle, changed, example }: {
  line: LineView
  open: boolean
  /** Put in the person's own words here. */
  theirs: boolean
  toggle: () => void
  /** Kept in their words, as the new line it now is. */
  changed: (id: number) => void
  example?: boolean
}) {
  const [editing, setEditing] = useState<string | null>(null)
  const [said, setSaid] = useState<string | null>(null)
  const names = useMemo(() => namesIn(line.said), [line.said])
  const href = originHref(line, example)
  const keep = () => {
    const v = (editing ?? '').trim()
    if (!v || v === inFull(line)) return setEditing(null)
    changeLine(line.id, v).then(
      (now) => {
        setEditing(null)
        setSaid(null)
        changed(now.id)
      },
      (e: Error) => setSaid(e.message),
    )
  }
  const stop = () => {
    setEditing(null)
    setSaid(null)
  }
  return (
    <div className={`trait${open ? ' open' : ''}`}>
      <button type="button" className="th" aria-expanded={open} onClick={toggle}>
        <span className="tw">{line.trait}</span>
        <span className="chev" aria-hidden="true">
          ›
        </span>
        <span className="cnt">{line.count}</span>
      </button>
      {open && (
        <div className="found">
          {theirs && <p className="cl-k theirs">In your words</p>}
          {editing === null ? (
            <p className="f-sentence">{inFull(line)}</p>
          ) : (
            <textarea
              {...NOT_A_LOGIN}
              className="cl-ed"
              aria-label="The line, in your words"
              value={editing}
              rows={Math.max(2, Math.ceil(editing.length / 64))}
              autoFocus
              onFocus={(e) => e.currentTarget.setSelectionRange(e.currentTarget.value.length, e.currentTarget.value.length)}
              onChange={(e) => setEditing(e.currentTarget.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.shiftKey && !e.altKey && !e.metaKey && !e.ctrlKey) {
                  e.preventDefault()
                  keep()
                }
                if (e.key === 'Escape') {
                  e.preventDefault()
                  e.stopPropagation()
                  stop()
                }
              }}
            />
          )}
          {said && (
            <p className="cl-said" role="alert">
              {said}
            </p>
          )}
          {line.said.length > 0 && editing === null && (
            <div className="codeb yours" aria-label="Your words">
              {line.said.map((s, i) => (
                <div key={i} className="cl" dangerouslySetInnerHTML={{ __html: lineHTML(s, readLine(s, names)) }} />
              ))}
            </div>
          )}
          <p className="f-where">
            <span>
              {href && line.place ? <a href={href}>{line.place}</a> : line.place}
              {line.place ? ', ' : ''}
              {dayMonth(line.made)}
            </span>
            <span className="f-acts">
              {editing === null ? (
                <>
                  <button type="button" className="lk" onClick={() => setEditing(inFull(line))}>
                    Change
                  </button>
                  <button type="button" className="lk" onClick={() => void takeOut(line.id).catch((e: Error) => setSaid(e.message))}>
                    Take it out
                  </button>
                </>
              ) : (
                <>
                  <button type="button" className="lk keep" onClick={keep}>
                    Keep
                    <Key k="↵" />
                  </button>
                  <button type="button" className="lk" onClick={stop}>
                    Never mind
                    <Key k="esc" />
                  </button>
                </>
              )}
            </span>
          </p>
        </div>
      )}
    </div>
  )
}
