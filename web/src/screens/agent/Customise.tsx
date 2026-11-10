// Changing how your agent looks (board AgentEditorWardrobe): a wardrobe.
// Everything it could wear is on shelves, what your agent made first, then
// its colours, whole characters, and each of the robot's parts: click a
// thing and it's on, kept at once, with Undo in the corner. One line at
// the top asks your agent for something new: it draws three to choose
// from, which join the front of the shelf, marked New; put one on, and the
// line changes it in words. Beside the shelves, the character as it is now,
// its moods, and where others see it: its page, and a shared score. A focus
// moment: no header, only the way back to Your agent.

import { type KeyboardEvent as ReactKeyboardEvent, type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { changed, post } from '../../api/client'
import type { AgentLook, CharacterColours, CharacterMove, CharacterView, DrawingView, HostedView, MadeView, PartSlot, ScoreView } from '../../api/types'
import { exampleLook } from '../../example/agent'
import { Corner } from '../../Header'
import { hrefOf } from '../../routes'
import { Character, useMyCharacter } from '../../ui/Character'
import { Copyable, startCommand, useAgentKind, useJobsSession } from '../../ui/JobsSession'
import { MAC } from '../../ui/keys'
import { NOT_A_LOGIN, useToast } from '../../ui/kit'
import { defaultLook, drawPart, library, type Made, madeOf } from '../../ui/pixels'
import { useLoad } from '../../useLoad'
import { monthOf, pctOf, shortLink, useHosted } from '../hosted/common'
import { MOVES, useAgentLoad } from './looks'

/** The robot's parts, a shelf each, in the order the board has them: how large a pixel of each is drawn, and what's said when it's taken off. */
const SHELVES: Array<{ slot: PartSlot; label: string; scale: number; none?: string }> = [
  { slot: 'hat', label: 'Hats', scale: 6, none: 'No hat' },
  { slot: 'antenna', label: 'Antennas', scale: 6, none: 'No antenna' },
  { slot: 'eyes', label: 'Eyes', scale: 7 },
  { slot: 'mouth', label: 'Mouths', scale: 7, none: 'No mouth' },
  { slot: 'head', label: 'Heads', scale: 4 },
  { slot: 'ears', label: 'Ears', scale: 7, none: 'No ears' },
  { slot: 'body', label: 'Bodies', scale: 5 },
  { slot: 'chest', label: 'Chests', scale: 7, none: 'Nothing on its chest' },
  { slot: 'hands', label: 'Hands', scale: 8 },
  { slot: 'legs', label: 'Legs', scale: 6 },
]
const SCALE = Object.fromEntries(SHELVES.map((s) => [s.slot, s.scale])) as Record<PartSlot, number>

const COLOUR_ROWS = [
  { key: 'body', label: 'Body' },
  { key: 'light', label: 'Light' },
  { key: 'screen', label: 'Screen' },
  { key: 'eyes', label: 'Eyes' },
] as const

/** What the line offers to ask for, while there's nothing in it. */
const IDEAS = ['a wizard hat', 'a crab, for Rust', 'friendlier eyes']

const KEYS = { surprise: MAC ? '⌘J' : 'Ctrl+J', undo: MAC ? '⌘Z' : 'Ctrl+Z' }

/** A look with one part changed. */
function wearing(look: AgentLook, slot: PartSlot, key: string): AgentLook {
  return { ...look, character: 'robot', robot: { ...look.robot, parts: { ...look.robot.parts, [slot]: key } } }
}

/** Whether a look wears a part. */
const wears = (look: AgentLook, slot: PartSlot, key: string) => look.character === 'robot' && look.robot.parts[slot] === key

/** The ask made from this browser whose answer hasn't been looked at yet: a convenience, kept here only. */
const ASKED = 'kelve:look-asked'
function recall(): string | null {
  try {
    return localStorage.getItem(ASKED)
  } catch {
    return null
  }
}
function keep(id: string | null) {
  try {
    if (id) localStorage.setItem(ASKED, id)
    else localStorage.removeItem(ASKED)
  } catch {
    // Not kept: what it made is on the shelf all the same.
  }
}

/** One of a few, by chance; in the example always the same ones, so its pictures hold. */
function chooser(example?: boolean) {
  let seed = 7
  return <T,>(from: T[]): T => {
    if (!example) return from[Math.floor(Math.random() * from.length)]
    seed = (seed * 1103515245 + 12345) % 2147483648
    return from[seed % from.length]
  }
}

/** What a thing is, as a sentence has it: "Wizard hat, bent" is a "wizard hat". */
function inSentence(name: string) {
  const what = name.split(',')[0].trim() || name
  return what.charAt(0).toLowerCase() + what.slice(1)
}

/** One of the robot's parts on its own, as large as its shelf draws it: eyes and mouths on the screen they show on. */
function PartPic({ slot, k, made, colours }: { slot: PartSlot; k: string; made: Made; colours: CharacterColours }) {
  const d = useMemo(() => drawPart(slot, k, made, colours), [slot, k, made, colours])
  // Nothing to draw, as for no hat at all: an empty place.
  if (!d) return <span className="wd-nothing" />
  const [x, y, w, h] = d.box
  const scale = SCALE[slot]
  const svg = (
    <svg viewBox={`${x} ${y} ${w} ${h}`} width={w * scale} height={h * scale} shapeRendering="crispEdges" aria-hidden="true">
      {d.groups.flatMap((g) => g.paths.map((p) => <path key={`${g.classes}${p.d}`} d={p.d} fill={p.fill} opacity={p.opacity} />))}
    </svg>
  )
  return slot === 'eyes' || slot === 'mouth' ? <span className="wd-screen" style={{ background: colours.screen }}>{svg}</span> : svg
}

/** A thing on a shelf: its picture and what it's called, ringed when it's on. */
function Thing({ on, fresh, label, onClick, children }: { on: boolean; fresh?: boolean; label: string; onClick: () => void; children: ReactNode }) {
  return (
    <button type="button" className={`wd-it${fresh ? ' fresh' : ''}`} aria-pressed={on} onClick={onClick}>
      {fresh && <span className="wd-new">New</span>}
      <span className="wd-pic" aria-hidden="true">{children}</span>
      <span className="wd-name">{label}</span>
    </button>
  )
}

/** Where others see it: its page, and a shared score, each with the character as it is now. */
function Seen({ look, made, name, hosted, score }: { look: AgentLook; made: Made; name: string; hosted?: HostedView; score?: ScoreView }) {
  const address = hosted?.page ? shortLink(hosted.page) : null
  const live = !!(hosted?.public && hosted.page)
  const who = <Character size={78} move="idle" look={look} made={made} label={name} />
  return (
    <div className="wd-seen">
      <figure>
        <div className="wd-card">
          <div className="wd-bar" aria-hidden="true"><i /><i /><i />{address}</div>
          <div className="wd-in">
            {score ? (
              <div>
                <div className="n">{pctOf(score.percent)}</div>
                <div className="o">on verified {score.kindName} tasks</div>
                <div className="w">with {score.agentName} on {score.modelName}</div>
              </div>
            ) : (
              <div className="w none">Its verified scores go here.</div>
            )}
            <div className="wd-who">{who}<b>{name}</b>{hosted?.handle && <span>@{hosted.handle}’s agent</span>}</div>
          </div>
        </div>
        <figcaption>{live ? 'Its page' : 'Its page, once it has one'}</figcaption>
      </figure>
      {score && (
        <figure>
          <div className="wd-card">
            <div className="wd-in">
              <div>
                <div className="n">{pctOf(score.percent)}</div>
                <div className="o">on verified {score.kindName} tasks</div>
                <div className="w">with {score.agentName} on {score.modelName}, {monthOf(score.at)}</div>
              </div>
              <div className="wd-who">{who}<b>{name}</b></div>
            </div>
            <div className="wd-k"><i aria-hidden="true" />kelve{address && <span>{address}</span>}</div>
          </div>
          <figcaption>A shared score</figcaption>
        </figure>
      )}
    </div>
  )
}

/** What changed, and the look before it: what Undo goes back to. */
type Step = { said: string; before: AgentLook }

export function Customise({ example }: { example?: boolean }) {
  const as = example ? new URLSearchParams(location.hash.split('?')[1] ?? '').get('as') : null
  const sample = useMemo(() => (example ? exampleLook(as) : undefined), [example, as])
  const own = useMyCharacter(!!example)
  const mine: CharacterView | undefined = sample?.character ?? own
  const drawings = useAgentLoad<DrawingView[]>('/api/character/drawings', sample?.drawings, ['settings', 'asks'])
  const session = useJobsSession(sample ? sample.session : undefined)
  const agent = useAgentKind(example)
  const hosted = useHosted().data
  const scores = useLoad<ScoreView[]>(hosted?.signedIn ? '/api/hosted/scores' : null, ['settings'])
  const [look, setLook] = useState<AgentLook>()
  const [steps, setSteps] = useState<Step[]>([])
  // How many times something's gone on or come off: it steps up at each.
  const [changes, setChanges] = useState(0)
  const [move, setMove] = useState<CharacterMove>('idle')
  // What's being typed in the line; none while it shows what was asked.
  const [draft, setDraft] = useState<string | null>(null)
  // The ask sent just now, until the list has it.
  const [sent, setSent] = useState<DrawingView>()
  // The ask whose answer is still to look at: in the example, the one it shows.
  const [asked, setAsked] = useState<string | null>(() => (sample ? (sample.drawings[0]?.id ?? null) : recall()))
  // What the agent made that was put on last: the line is about that.
  const [justOn, setJustOn] = useState<string | null>(null)
  const [toast, say] = useToast()
  const line = useRef<HTMLInputElement>(null)
  const saving = useRef<Promise<unknown>>(Promise.resolve())
  const choose = useMemo(() => chooser(example), [example])

  // What it looks like now, until the person changes it.
  useEffect(() => {
    if (mine && !look) setLook(mine.look)
  }, [mine, look])
  // The line is where the page starts, where there's a keyboard to hand.
  useEffect(() => {
    if (typeof matchMedia === 'function' && matchMedia('(pointer: fine)').matches) line.current?.focus({ preventScroll: true })
  }, [])

  const made = useMemo(() => madeOf(mine?.made ?? []), [mine])
  const l = look ?? mine?.look ?? defaultLook()
  const name = mine?.name ?? 'Your agent'
  const shelf = mine?.made ?? []

  // The ask the line shows: the newest, while it's going, or until what came of it has been looked at.
  const list = useMemo(() => {
    const got = drawings.data ?? []
    return sent && !got.some((d) => d.id === sent.id) ? [sent, ...got] : got
  }, [drawings.data, sent])
  const newest = list[0]
  const going = newest?.state === 'waiting' || newest?.state === 'drawing'
  const current = newest && (going || newest.id === asked) ? newest : undefined
  const fresh = current?.state === 'done' ? current.made : []
  const text = draft ?? current?.asked ?? ''
  const about = justOn ? shelf.find((m) => m.key === justOn) : undefined

  /** Keeps a look, one change after another, in the order they were made. */
  const save = useCallback(
    (next: AgentLook) => {
      if (example) return
      saving.current = saving.current
        .then(() => post<CharacterView>('/api/character', { look: next }))
        .then(
          () => changed('settings'),
          (e: Error) => {
            // Not kept: said plainly, and back to how it is.
            say(e.message)
            setLook(undefined)
            setSteps([])
          },
        )
    },
    [example, say],
  )
  const put = useCallback(
    (next: AgentLook, said: string, from?: MadeView) => {
      setSteps((s) => [...s.slice(-49), { said, before: l }])
      setChanges((n) => n + 1)
      setLook(next)
      save(next)
      setJustOn(from?.key ?? null)
      // What was asked has been looked at: the line is free again.
      if (current && !going) {
        setAsked(null)
        if (!example) keep(null)
      }
    },
    [l, save, current, going, example],
  )
  const undo = useCallback(() => {
    const last = steps[steps.length - 1]
    if (!last) return
    setSteps(steps.slice(0, -1))
    setChanges((n) => n + 1)
    setLook(last.before)
    save(last.before)
    setJustOn(null)
  }, [steps, save])
  const surprise = useCallback(() => {
    const parts = { ...l.robot.parts }
    for (const s of library.robot.slots) {
      const drawn = shelf.filter((m) => m.slot === s.slot).map((m) => m.key)
      parts[s.slot] = choose([...s.options.map((o) => o.key), ...drawn])
    }
    const colours = { ...l.robot.colours }
    for (const row of COLOUR_ROWS) colours[row.key] = choose(library.colours[row.key])
    put({ ...l, character: 'robot', robot: { parts, colours } }, 'Surprised')
  }, [l, shelf, choose, put])

  const ask = useCallback(
    async (again?: DrawingView) => {
      const words = (again?.asked ?? text).trim()
      if (!words) return
      if (example) return say('The example can’t be changed. Ask your own agent in your own kelve.')
      // Asked again, it's about what it was about; a new line is about what was just put on.
      const of = again ? again.about : (about?.key ?? (current?.state === 'failed' ? current.about : null))
      try {
        const d = await post<DrawingView>('/api/character/draw', { asked: words, ...(of ? { about: of } : {}) })
        setSent(d)
        setAsked(d.id)
        keep(d.id)
        setDraft(null)
        setJustOn(null)
        drawings.reload()
      } catch (e) {
        say((e as Error).message)
      }
    },
    [text, example, about, current, drawings, say],
  )

  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      // Words typed anywhere go to the line: a thing was just clicked, and now it's changed in words.
      if (!e.metaKey && !e.ctrlKey && !e.altKey && e.key.length === 1 && e.key !== ' ' && !(e.target as HTMLElement).closest('input, textarea, select, [contenteditable]')) {
        line.current?.focus()
        return
      }
      if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || e.repeat) return
      const k = e.key.toLowerCase()
      if (k === 'j') {
        e.preventDefault()
        surprise()
      } else if (k === 'z') {
        // In the line, with something typed, it undoes the typing.
        if (e.target === line.current && draft) return
        e.preventDefault()
        undo()
      }
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [surprise, undo, draft])

  const inLine = (e: ReactKeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter') {
      e.preventDefault()
      // What's going is asked already.
      if (going && draft === null) return
      void ask(current?.state === 'failed' && draft === null ? current : undefined)
    } else if (e.key === 'Escape' && !draft) {
      // Nothing typed to lose: straight back, without leaving the line first.
      e.preventDefault()
      location.hash = hrefOf('agent', example)
    }
  }

  const last = steps[steps.length - 1]
  const { lead, command } = startCommand(agent)
  // The score others are likeliest to see: one that's shared, if any is, and of those the biggest gain.
  const score = (scores.data ?? []).filter((s) => s.verified).sort((a, b) => Number(b.shown) - Number(a.shown) || b.percent - a.percent)[0]

  let res: ReactNode
  if (current?.state === 'drawing') {
    res = <p className="wd-status" role="status"><i className="sd checking" aria-hidden="true" /><span>Your agent is drawing three to choose from</span></p>
  } else if (current?.state === 'waiting' && session?.active) {
    res = <p className="wd-status" role="status"><i className="sd waiting" aria-hidden="true" /><span>Waiting for your agent</span></p>
  } else if (current?.state === 'waiting') {
    res = (
      <>
        <p className="wd-status" role="status"><i className="sd waiting" aria-hidden="true" /><span>Waiting for your agent. Nothing is doing kelve’s jobs.</span></p>
        <p className="wd-status sub"><span>{lead} <Copyable command={command} /></span></p>
      </>
    )
  } else if (about && current?.state !== 'failed') {
    res = <p className="wd-said">About the {inSentence(about.name)} it’s wearing. Or describe something else.</p>
  } else if (draft !== null || !current) {
    res = (
      <p className="wd-egs">
        {IDEAS.map((idea) => (
          <button
            key={idea}
            type="button"
            onClick={() => {
              setDraft(idea)
              line.current?.focus()
            }}
          >
            {idea}
          </button>
        ))}
        <button type="button" className="sm" onClick={surprise}><span>Surprise me</span> <kbd aria-hidden="true">{KEYS.surprise}</kbd></button>
      </p>
    )
  } else if (current.state === 'failed') {
    res = (
      <>
        <p className="wd-status" role="status"><i className="sd unchecked" aria-hidden="true" /><span>{current.tooBig ? `That one didn’t fit: ${current.tooBig}.` : 'That one didn’t fit kelve’s grid.'}</span></p>
        <p className="wd-status sub"><span><button type="button" onClick={() => void ask(current)}><span>Ask again</span> <kbd aria-hidden="true">↵</kbd></button> or say it another way.</span></p>
      </>
    )
  } else {
    const n = current.made.length
    res = <p className="wd-said" role="status">{['', 'One', 'Two', 'Three'][n] ?? n} new on the shelf. Click {n === 1 ? 'it' : 'one'} to put it on.</p>
  }

  return (
    <div className="app">
      <Corner example={example} back={{ path: 'agent', label: 'Your agent' }}>
        {last && (
          <span className="fx-undo">
            <b role="status">{last.said}</b>
            <button type="button" onClick={undo}><span>Undo</span> <kbd aria-hidden="true">{KEYS.undo}</kbd></button>
          </span>
        )}
      </Corner>
      <main className="wdr">
        <h1 className="sr-only">Change how it looks</h1>
        <section className="wd-left" aria-label="How it looks now">
          {/* Drawn afresh at each change, so it steps up as the thing goes on. */}
          <div key={changes} className={changes ? 'wd-stage on' : 'wd-stage'}>
            <Character size={230} move={move} look={l} made={made} label={name} />
          </div>
          <div className="wd-moods" role="group" aria-label="See it move">
            {MOVES.map((m) => (
              <button key={m.key} type="button" data-label={m.label} aria-pressed={move === m.key} onClick={() => setMove(m.key)}>{m.label}</button>
            ))}
          </div>
          <Seen look={l} made={made} name={name} hosted={hosted} score={score} />
        </section>

        <section className="wd-right" aria-label="What it could wear">
          <div className="wd-asked">
            <input
              {...NOT_A_LOGIN}
              ref={line}
              type="text"
              className="wd-ask"
              aria-label="Describe something new for it"
              placeholder={about && !current ? 'Describe a change to it, or something new' : 'Describe something new for it'}
              value={text}
              maxLength={200}
              enterKeyHint="send"
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={inLine}
            />
            <div className="wd-res">{res}</div>
          </div>

          {(shelf.length > 0 || current?.state === 'drawing') && (
            <div className="wd-shelf" role="group" aria-label="Made by your agent">
              <h2>Made by your agent</h2>
              <div className="wd-row">
                {current?.state === 'drawing' &&
                  [0, 1, 2].map((i) => (
                    <span key={i} className="wd-it ghost" aria-hidden="true">
                      <span className="wd-pic" />
                      <span className="wd-name">&nbsp;</span>
                    </span>
                  ))}
                {shelf.map((m) => {
                  const slot = m.slot
                  return slot ? (
                    <Thing key={m.key} label={m.name} fresh={fresh.includes(m.key)} on={wears(l, slot, m.key)} onClick={() => put(wearing(l, slot, m.key), `${m.name} on`, m)}>
                      <PartPic slot={slot} k={m.key} made={made} colours={l.robot.colours} />
                    </Thing>
                  ) : (
                    <Thing key={m.key} label={m.name} fresh={fresh.includes(m.key)} on={l.character === m.key} onClick={() => put({ ...l, character: m.key }, `${m.name} on`, m)}>
                      <Character size={58} move="still" look={{ ...l, character: m.key }} made={made} label={m.name} />
                    </Thing>
                  )
                })}
              </div>
            </div>
          )}

          <div className="wd-shelf">
            <h2>Colours</h2>
            <div className="wd-colours">
              {COLOUR_ROWS.map((row) => (
                <div key={row.key} className="wd-sws" role="group" aria-label={`${row.label} colour`}>
                  <span>{row.label}</span>
                  <span className="wd-sw">
                    {library.colours[row.key].map((c, i) => (
                      <button
                        key={c}
                        type="button"
                        aria-label={`${row.label} ${i + 1}`}
                        aria-pressed={l.robot.colours[row.key] === c}
                        style={{ background: c }}
                        onClick={() => put({ ...l, robot: { ...l.robot, colours: { ...l.robot.colours, [row.key]: c } } }, `${row.label} colour changed`)}
                      />
                    ))}
                  </span>
                </div>
              ))}
            </div>
          </div>

          <div className="wd-shelf" role="group" aria-label="Whole characters">
            <h2>Whole characters</h2>
            <div className="wd-row">
              <Thing label={library.robot.label} on={l.character === 'robot'} onClick={() => put({ ...l, character: 'robot' }, `${library.robot.label} on`)}>
                <Character size={58} move="still" look={{ ...l, character: 'robot' }} made={made} label={library.robot.label} />
              </Thing>
              {library.characters.map((c) => {
                const whole = { ...l, character: c.key, robot: { ...l.robot, colours: { ...c.colours } } }
                return (
                  <Thing key={c.key} label={c.label} on={l.character === c.key} onClick={() => put(whole, `${c.label} on`)}>
                    <Character size={58} move="still" look={whole} made={made} label={c.label} />
                  </Thing>
                )
              })}
            </div>
          </div>

          {SHELVES.map((s) => {
            const options = library.robot.slots.find((x) => x.slot === s.slot)?.options ?? []
            return (
              <div key={s.slot} className="wd-shelf" role="group" aria-label={s.label}>
                <h2>{s.label}</h2>
                <div className="wd-row">
                  {options.map((o) => (
                    <Thing key={o.key} label={o.label} on={wears(l, s.slot, o.key)} onClick={() => put(wearing(l, s.slot, o.key), o.key === 'none' && s.none ? s.none : `${o.label} on`)}>
                      <PartPic slot={s.slot} k={o.key} made={made} colours={l.robot.colours} />
                    </Thing>
                  ))}
                </div>
              </div>
            )
          })}
        </section>
      </main>
      {toast}
    </div>
  )
}
