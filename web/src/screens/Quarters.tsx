// The quarters: the person's agent's room, beside its picture. Its name,
// written in place (none, until they give it one); the agents it's in, each
// with a switch to turn it on or off there; "Change how it looks", one line
// that draws it with the person's key, tried on until it's kept; how it
// works, its lines' traits by area, each opening to the sentence, where it
// came from, their words and the date, and a way to take it out; the words
// kelve gives their agent as a session starts, exactly; and "Who is …?",
// the way to its character's file, which only the quarters open
// (#/quarters/who).

import { useEffect, useRef, useState } from 'react'
import { changed, post, put } from '../api/client'
import type { LineView, Look, PersonaView } from '../api/types'
import { hrefOf, type PageProps } from '../routes'
import { Key } from '../ui/Key'
import { NOT_A_LOGIN } from '../ui/kit'
import { useScreenKeys } from '../ui/keys'
import { NeedsKey, useHasKey } from '../ui/NeedsKey'
import { useLoad } from '../useLoad'
import { called } from '../words'
import { dayMonth, originHref } from './rooms'
import '../styles/rooms.css'

/** Their answers in the character's file, by prompt. */
function answersOf(file: string): Record<string, string> {
  const out: Record<string, string> = {}
  for (const raw of file.split('\n')) {
    const line = raw.replace(/\s+#.*$/, '').trim()
    if (line.startsWith('#')) continue
    const at = line.indexOf(':')
    if (at <= 0) continue
    const key = line.slice(0, at).trim().toLowerCase()
    const answer = line.slice(at + 1).trim()
    if (answer) out[key] = answer
  }
  return out
}

export function Quarters({ example }: PageProps) {
  const persona = useLoad<PersonaView>('/api/persona', ['persona'])
  const p = persona.data
  const [said, setSaid] = useState<string>()
  if (!p) return <section className="room-page" aria-label="Quarters" aria-busy="true" />
  /** A change, kept: the page shows what it is now. */
  const keep = async (path: string, body?: unknown, method: 'put' | 'post' = 'put') => {
    setSaid(undefined)
    try {
      await (method === 'put' ? put(path, body) : post(path, body))
      changed('persona')
      return true
    } catch (e) {
      setSaid((e as Error).message)
      return false
    }
  }
  const lines = p.areas.reduce((n, a) => n + a.lines.length, 0)
  return (
    <section className="room-page quarters" aria-label="Quarters">
      <Name name={p.name} keep={(name) => keep('/api/persona/name', { name })} />
      {p.agents.length ? (
        <div className="q-on" role="group" aria-label={`Where ${called(p.name)} is on`}>
          {p.agents.map((a) => (
            <button key={a.agent} type="button" className="sw" role="switch" aria-checked={a.on} onClick={() => void keep('/api/persona/agents', { agent: a.agent, on: !a.on })}>
              <i />
              {a.name}
            </button>
          ))}
        </div>
      ) : (
        <p className="q-on">
          Not on in any agent yet.{' '}
          <a className="go" href={hrefOf('settings/agents', example)}>
            Agents
          </a>
        </p>
      )}
      <Drawing name={p.name} look={p.look} />
      {said && (
        <p className="q-said" role="alert">
          {said}
        </p>
      )}
      <div className="traits">
        {lines === 0 ? (
          <p className="sub yet">
            Nothing learnt yet.{' '}
            <a className="go" href={hrefOf('sim', example)}>
              Sandbox
            </a>
          </p>
        ) : (
          p.areas.map((a) => (
            <div key={a.area} className="area-lines">
              <h2 className="how">{a.title}</h2>
              {a.lines.map((l) => (
                <Trait key={l.id} line={l} example={example} remove={() => keep(`/api/persona/lines/${l.id}/remove`, {}, 'post')} />
              ))}
            </div>
          ))
        )}
        {p.start && <Told start={p.start} />}
        <WhoIs name={p.name} character={p.character} example={example} />
      </div>
    </section>
  )
}

/** Its name, written where it stands, kept as it's left: until it has one, the page asks for it. */
function Name({ name, keep }: { name: string; keep: (name: string) => Promise<boolean> }) {
  const [v, setV] = useState(name)
  useEffect(() => setV(name), [name])
  const done = async () => {
    const t = v.trim()
    if (!t || t === name) return setV(name)
    if (!(await keep(t))) setV(name)
  }
  return (
    <h1 className="room-h q-title">
      <input
        {...NOT_A_LOGIN}
        className="q-name"
        type="text"
        aria-label="Its name"
        placeholder="Give it a name"
        spellCheck={false}
        maxLength={24}
        value={v}
        size={Math.max(2, (v || 'Give it a name').length)}
        onChange={(e) => setV(e.target.value)}
        onBlur={() => void done()}
        onKeyDown={(e) => {
          if (e.key === 'Enter') e.currentTarget.blur()
          if (e.key === 'Escape') {
            e.preventDefault()
            setV(name)
            requestAnimationFrame(() => (e.target as HTMLInputElement).blur())
          }
        }}
      />
    </h1>
  )
}

/**
 * "Change how it looks": one line that draws it with the person's key. A
 * drawing is only tried on until it's kept: every way of closing but "Keep
 * it" (escape, Close, a click outside, its own button again, "Put it back")
 * puts back the look it had.
 */
function Drawing({ name, look }: { name: string; look: Look | null }) {
  const hasKey = useHasKey()
  const [open, setOpen] = useState(false)
  const [what, setWhat] = useState('')
  const [drawing, setDrawing] = useState(false)
  const [asked, setAsked] = useState(false)
  const [said, setSaid] = useState<string>()
  /** The look it had before one was tried on, once one has been. */
  const [was, setWas] = useState<{ look: Look | null } | null>(null)
  const box = useRef<HTMLDivElement>(null)
  const button = useRef<HTMLButtonElement>(null)
  const field = useRef<HTMLInputElement>(null)
  const noKey = asked || hasKey === false

  const close = async (kept = false) => {
    if (!open) return
    setOpen(false)
    setWhat('')
    setSaid(undefined)
    setDrawing(false)
    const back = was
    setWas(null)
    if (back && !kept) {
      await put('/api/persona/look', { look: back.look, described: '' }).catch(() => {})
      changed('persona')
    }
    button.current?.focus({ preventScroll: true })
  }
  const draw = async () => {
    const description = what.trim()
    if (!description || drawing) return
    setSaid(undefined)
    setDrawing(true)
    const before = look
    try {
      await post('/api/persona/look', { description })
      if (!was) setWas({ look: before })
      setWhat('')
      changed('persona')
    } catch (e) {
      if ((e as { status?: number }).status === 428) setAsked(true)
      else setSaid((e as Error).message)
    } finally {
      setDrawing(false)
    }
  }
  // A click outside closes it.
  useEffect(() => {
    if (!open) return
    const outside = (e: PointerEvent) => {
      const t = e.target as Node
      if (box.current?.contains(t) || button.current?.contains(t)) return
      void close()
    }
    document.addEventListener('pointerdown', outside, true)
    return () => document.removeEventListener('pointerdown', outside, true)
  })
  useEffect(() => {
    if (open) field.current?.focus()
  }, [open, noKey])
  useScreenKeys((k) => {
    if (!open) return false
    if (k.key === 'esc') {
      void close()
      return true
    }
    if (k.key === '↵' && (!k.writing || k.event.target === field.current)) {
      if (what.trim()) void draw()
      else if (was) void close(true)
      else return false
      return true
    }
    return false
  })
  return (
    <>
      <p className="q-ctl">
        <button ref={button} type="button" className="q-btn" aria-expanded={open} onClick={() => (open ? void close() : setOpen(true))}>
          Change how {called(name)} looks
        </button>
      </p>
      {open && (
        <div className="dline" ref={box}>
          {noKey ? (
            <NeedsKey
              what={`Drawing ${called(name)}`}
              kept={() => {
                setAsked(false)
                void draw()
              }}
            />
          ) : (
            <input
              {...NOT_A_LOGIN}
              ref={field}
              className="d-what"
              type="text"
              aria-label="How it should look"
              placeholder="a green frog with sleepy eyes"
              spellCheck={false}
              value={what}
              onChange={(e) => setWhat(e.target.value)}
            />
          )}
          <span className="dacts">
            {was ? (
              <>
                <button type="button" className="act main" onClick={() => void close(true)}>
                  Keep it<Key k="↵" />
                </button>
                <button type="button" className="act" onClick={() => void close()}>
                  Put it back<Key k="esc" />
                </button>
              </>
            ) : (
              <button type="button" className="act" onClick={() => void close()}>
                Close<Key k="esc" />
              </button>
            )}
          </span>
          <p className="drew" aria-live="polite">
            {drawing ? (
              <>
                <i className="lit" />
                Drawing it
              </>
            ) : (
              said
            )}
          </p>
        </div>
      )}
    </>
  )
}

/** A line, as its trait: open, its sentence, where it came from, their words and the date, and taking it out. */
function Trait({ line, remove, example }: { line: LineView; remove: () => void; example?: boolean }) {
  const [open, setOpen] = useState(false)
  const href = originHref(line, example)
  return (
    <div className={`trait${open ? ' open' : ''}`}>
      <button type="button" className="th" aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className="tw">{line.trait}</span>
        <span className="chev" aria-hidden="true">
          ›
        </span>
      </button>
      {open && (
        <div className="found">
          <p className="f-sentence">{line.sentence}</p>
          {line.said.length > 0 && (
            <div className="codeb yours" aria-label="Your words">
              {line.said.map((s, i) => (
                <div key={i} className="cl">
                  {s}
                </div>
              ))}
            </div>
          )}
          <p className="f-where">
            <span>
              {href && line.place ? (
                <a className="where" href={href}>
                  {line.place}
                </a>
              ) : (
                line.place
              )}
              {line.place ? ', ' : ''}
              {dayMonth(line.made)}
            </span>
            <button type="button" className="act f-out" onClick={remove}>
              Take it out
            </button>
          </p>
        </div>
      )}
    </div>
  )
}

/** The words kelve gives the agent as a session starts, exactly. */
function Told({ start }: { start: string }) {
  const [open, setOpen] = useState(false)
  return (
    <div className={`told${open ? ' open' : ''}`}>
      <button type="button" className="tq" aria-expanded={open} onClick={() => setOpen(!open)}>
        The words kelve gives your agent
        <span className="chev" aria-hidden="true">
          ›
        </span>
      </button>
      {open && <pre className="said">{start}</pre>}
    </div>
  )
}

/** "Who is …?": the way to its character's file, and the voice it has now. */
function WhoIs({ name, character, example }: { name: string; character: string; example?: boolean }) {
  const kept = answersOf(character)
  const shown = [kept.voice, kept.humour].filter(Boolean).join('; ')
  return (
    <p className="whois">
      <a className="go" href={hrefOf('quarters/who', example)}>
        Who is {called(name)}?
      </a>
      {shown && <span className="w-was">{shown}</span>}
    </p>
  )
}
