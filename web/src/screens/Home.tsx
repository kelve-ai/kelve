// Home (board HomeBeside): your agent, small, with its name and status, and
// how far it's come beside it on the right; then the one thing to do next,
// written in the page as what you'd do, with ↵ to do it and x to put it off;
// then what happened, a day at a time, each line with its pixel icon. With
// nothing to do, there's no next line, the timeline moves up, and ↵ opens
// the latest debrief.

import { type ReactNode, useEffect, useState } from 'react'
import type { EarlierWork, FirstSkillChoice, HomeNext, HomeView, PartCheck, TeachWaiting, TimelineAct, TimelineItem } from '../api/types'
import { changed, post } from '../api/client'
import { exampleHome } from '../example/debriefs'
import { hrefOf } from '../routes'
import { useLoad } from '../useLoad'
import { Character } from '../ui/Character'
import { Key } from '../ui/keys'
import { NOT_A_LOGIN, useToast } from '../ui/kit'
import { type Pixel, PixelIcon } from '../ui/PixelIcon'

const ACT: Record<TimelineAct, string> = { undo: 'Undo', debriefIt: 'Debrief it', open: 'Open', tryItOn: 'Try it on', seeIt: 'See it' }

/** What to tell the agent, to start its jobs now. */
const DO_JOBS = 'Do kelve’s jobs'

/** Whether what has focus got it from a click or a tap, not the keyboard:
 *  kept from the start, as the click may be on another page, such as the
 *  Home tab from Skills. */
let focusByPointer = true
if (typeof window !== 'undefined') {
  window.addEventListener('pointerdown', () => { focusByPointer = true }, true)
  window.addEventListener('keydown', (e) => { if (e.key === 'Tab') focusByPointer = false }, true)
}

const asOf = () => new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')

/** Minutes and seconds since a time: 4:12. */
function since(from: string, now: number): string {
  const s = Math.max(0, Math.floor((now - new Date(from).getTime()) / 1000))
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`
}

/** A clock that ticks once a second while it's shown. */
function useNow(on: boolean): number {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    if (!on) return
    const t = window.setInterval(() => setNow(Date.now()), 1000)
    return () => window.clearInterval(t)
  }, [on])
  return now
}

const time = (at: string) => new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })

export function Home({ example }: { example?: boolean }) {
  const loaded = useLoad<HomeView>(example ? null : '/api/home', ['debriefs', 'asks', 'agent', 'settings'])
  const [mock, setMock] = useState<HomeView | null>(() => (example ? exampleHome(asOf()) : null))
  const home = example ? mock : loaded.data
  const [toast, say] = useToast(3200)
  const [fixed, setFixed] = useState(false)
  const [busy, setBusy] = useState<string | null>(null)
  const now = useNow(!!home?.workingSince)
  // Another pile, picked by its number: the next line is that pile.
  const [pile, setPile] = useState(0)
  const piles = home?.teach ?? []
  useEffect(() => {
    if (home?.next?.kind !== 'teach' || piles.length < 2) return
    const on = (e: KeyboardEvent) => {
      if (!homeKeys(e) || !/^[1-9]$/.test(e.key)) return
      const at = Number(e.key) - 1
      if (!piles[at]) return
      e.preventDefault()
      setPile(at)
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [home?.next?.kind, piles])

  if (!home) {
    if (loaded.error) return <p className="hm-error" role="alert">{loaded.error}</p>
    return <div className="hm" aria-busy="true" />
  }
  const shown = fixed && home.next?.kind === 'hook' ? null : home.next
  const next = shown?.kind === 'teach' && pile > 0 && piles[pile] ? pileNext(piles[pile], shown) : shown

  /** A debrief of the agent's earlier work, asked for here: its page says
   *  when the agent will write it. */
  const askEarlier = async (key: string) => {
    if (example) return say('In your own kelve, your agent writes this up.')
    const { id } = await post<{ id: string }>('/api/home/earlier', { key })
    // With a skill picked first, home says it's being written, then offers the skill.
    if (home?.firstSkill) loaded.reload()
    else location.hash = hrefOf(`debrief/${id}`)
  }

  /** Does the next thing, where kelve does it; in the example, only on the page. */
  const run = async (n: HomeNext) => {
    setBusy(n.id)
    try {
      if (n.kind === 'hook') {
        if (!example) await post('/api/settings', { hook: true })
        else setMock((m) => m && { ...m, next: null, state: 'normal', status: 'All set' })
        setFixed(true)
        say('Thanks. I can reach kelve again.')
      } else if (n.kind === 'stalled') {
        const id = n.id.replace(/^again:/, '')
        if (!example) await post(`/api/debriefs/${id}/again`)
        else setMock((m) => m && { ...m, next: null })
        say('I’ll write it up next time I work.')
      } else if (n.kind === 'earlier') {
        await askEarlier(n.id.replace(/^(offer|earlier):/, ''))
      } else if (n.kind === 'pick') {
        const p = home.pick
        const work = p?.suggested ?? p?.kinds[0]?.name
        if (work) await choose(work)
        return
      } else if (n.kind === 'jobs') {
        await navigator.clipboard.writeText(DO_JOBS).catch(() => {})
        say(`Copied “${DO_JOBS}”. Send it to your agent.`)
      }
      loaded.reload()
    } catch (e) {
      say((e as Error).message)
    } finally {
      setBusy(null)
    }
  }

  /** Picks what the agent gets better at first; someone new then gets their first debrief of it, from their latest work, at once. */
  const choose = async (work: string) => {
    setBusy('pick-first')
    try {
      if (example) {
        setMock(exampleHome('first-writing'))
        return
      }
      await post('/api/first-skill', { work })
      if (home.earlier[0]) await post('/api/home/earlier', { key: home.earlier[0].key })
      changed('settings')
      loaded.reload()
    } catch (e) {
      say((e as Error).message)
    } finally {
      setBusy(null)
    }
  }

  /** Takes back what was added to a skill, from the timeline. */
  const undo = async (item: TimelineItem) => {
    if (example) return say('In your own kelve, this takes it back out of the skill.')
    if (item.edit == null) return
    try {
      await post('/api/teach/undo', { edit: item.edit })
      say('Taken back. It waits to be taught again.')
      loaded.reload()
    } catch (e) {
      say((e as Error).message)
    }
  }

  /** Puts the next thing off: the one after it is next, until something new comes. */
  const putOff = async (n: HomeNext) => {
    setBusy(n.id)
    try {
      if (example) setMock((m) => m && { ...m, next: null, status: 'All set' })
      else await post('/api/home/later', { ask: n.id })
      if (n.kind === 'hook') say('I’ll ask again tomorrow.')
      loaded.reload()
    } catch (e) {
      say((e as Error).message)
    } finally {
      setBusy(null)
    }
  }

  /** The example, once opened, isn't offered again. */
  const seen = (n: HomeNext) => {
    if (example || n.id !== 'example') return
    void post('/api/settings', { hintSeen: 'example' }).then(() => changed('settings'), () => {})
  }


  const working = home.state === 'working'
  const status = fixed && home.state === 'attention' ? 'All set' : working && home.workingSince ? `Working, ${since(home.workingSince, now)}` : home.status
  const dot = status === 'All set' ? 'ok' : home.state === 'empty' ? 'new' : working ? 'live' : 'wait'
  const first = home.firstSkill
  return (
    <div className="hm">
      <div className="hm-top">
        <section className="hm-me" aria-label="Your agent">
          <a className="hm-char" href={hrefOf('agent', example)} aria-label={`${home.name}: its page`}>
            <Character size={72} lively move={fixed ? 'happy' : home.moving === 'still' ? 'idle' : home.moving} label={home.name} />
          </a>
          <div className="hm-who">
            <h1>{home.name}</h1>
            <span className="hm-status"><span className={`hm-dot ${dot}`} aria-hidden="true" />{status}</span>
          </div>
          {home.heldLine && <p className="hm-held"><a href={`${hrefOf('agent', example)}`}>{home.heldLine.replace(/\.$/, '')}</a></p>}
          {first && home.meter && (
            <a className="hm-meter" href={hrefOf('agent', example)}>
              <span className="hm-meter-h">
                <b>Better at {first.label}</b>
                {home.meterParts.length ? <PartBars parts={home.meterParts} /> : <PathBars done={first.done} />}
              </span>
              <span className="hm-meter-w">{home.meter}</span>
            </a>
          )}
        </section>

        {next && (
          <Next next={next} example={example} busy={busy === next.id} run={run} putOff={putOff} seen={seen}>
            {next.kind === 'earlier' && home.earlier.length > 1 && (
              <Earlier work={home.earlier} shown={next.id.replace(/^(offer|earlier):/, '')} ask={(key) => askEarlier(key).catch((e: Error) => say(e.message))} />
            )}
            {next.kind === 'pick' && home.pick && <Pick choice={home.pick} busy={busy === 'pick-first'} choose={(w) => void choose(w)} />}
            {next.kind === 'teach' && piles.length > 1 && (
              <p className="hm-also hm-piles">
                Also
                {piles.map((t, i) => i === pile ? null : (
                  <a key={t.skill.name} href={hrefOf(`teach/${t.skill.name}`, example)} onClick={(e) => { e.preventDefault(); setPile(i) }}>
                    {t.skill.new ? `Start ${t.skill.title}` : `${t.skill.title} ${t.count}`}<Key k={String(i + 1)} />
                  </a>
                ))}
              </p>
            )}
          </Next>
        )}
      </div>

      <section className="hm-tl" aria-label="What happened">
        {home.days.length === 0 && (
          <div className="hm-empty"><span className="hm-ghost" aria-hidden="true" />What your agent does shows up here.</div>
        )}
        {home.days.map((d) => (
          <div className="hm-grp" key={d.label}>
            <h2 className="hm-day">{d.label}</h2>
            <ul className="hm-rows">
              {d.items.map((e, i) => (
                <li className="hm-row" key={e.id} style={{ animationDelay: `${0.05 * i}s` }}>
                  <PixelIcon kind={e.kind as Pixel} />
                  <span className="hm-t">
                    {e.title}
                    {e.note && <span className="hm-for">{e.note}</span>}
                    {e.squares.length > 0 && (
                      <span className="hm-sq" role="img" aria-label={squaresSaid(e.squares)}>
                        {e.squares.map((q, j) => <i key={j} className={q} />)}
                      </span>
                    )}
                  </span>
                  {e.act === 'undo' && <button type="button" className="btn btn-g btn-sm" onClick={() => void undo(e)}>{ACT[e.act]}</button>}
                  {e.act && e.act !== 'undo' && e.to && <a className="btn btn-g btn-sm" href={hrefOf(e.to, example)}>{ACT[e.act]}</a>}
                  <time className="hm-when" dateTime={e.at}>{time(e.at)}</time>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </section>
      {toast}
    </div>
  )
}

/**
 * Whether a key pressed on home is home's: not one with a modifier, or
 * typed in a field. A button or link reached by keyboard does what it says;
 * one that only has focus because it was clicked, such as the Home tab,
 * doesn't hold the keys.
 */
function homeKeys(e: KeyboardEvent): boolean {
  if (e.metaKey || e.ctrlKey || e.altKey || e.defaultPrevented || e.repeat) return false
  const t = e.target instanceof Element ? e.target : null
  if (t?.closest('input, textarea, select, [contenteditable="true"]')) return false
  return !(t?.closest('button, a') && !focusByPointer)
}

/** The one thing to do next, written as what you'd do: ↵ does it, x puts it off. */
function Next({ next, example, busy, run, putOff, seen, children }: {
  next: HomeNext
  example?: boolean
  busy: boolean
  run: (n: HomeNext) => Promise<void>
  putOff: (n: HomeNext) => Promise<void>
  seen: (n: HomeNext) => void
  children?: ReactNode
}) {
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (!homeKeys(e)) return
      if (e.key === 'Enter') {
        e.preventDefault()
        if (next.id === 'writing-first') return
        if (next.to) {
          seen(next)
          location.hash = hrefOf(next.to, example)
        } else void run(next)
      } else if (e.key === 'x') {
        e.preventDefault()
        void putOff(next)
      }
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [next, example, run, putOff, seen])
  // Said, with nothing to do: the first debrief being written.
  const still = next.id === 'writing-first'
  const title = <><span className="hm-nx-tt">{next.title}</span>{!still && <Key k="↵" />}</>
  return (
    <section className="hm-next" aria-label="Next" key={next.id}>
      {still
        ? <h2 className="hm-nx hm-nx-still">{title}</h2>
        : next.to
          ? <a className="hm-nx" href={hrefOf(next.to, example)} onClick={() => seen(next)}>{title}</a>
          : <button type="button" className="hm-nx" disabled={busy} onClick={() => void run(next)}>{title}</button>}
      <p className="hm-nx-s">{still && <span className="spin" aria-hidden="true" />}{next.sub}</p>
      {children}
      {!still && <button type="button" className="hm-nx-alt" disabled={busy} onClick={() => void putOff(next)}>{next.alt}<Key k="x" /></button>}
    </section>
  )
}

/** What the agent gets better at first, picked on home (board DebriefPerSkill):
 *  the kinds of work kelve saw most, its pick marked; 1, 2 or 3 takes one, ↵
 *  takes its pick, or type another. */
function Pick({ choice, busy, choose }: { choice: FirstSkillChoice; busy: boolean; choose: (work: string) => void }) {
  const [typed, setTyped] = useState('')
  const top = [
    ...choice.kinds.filter((k) => k.name === choice.suggested),
    ...choice.kinds.filter((k) => k.name !== choice.suggested && k.common),
  ].slice(0, 3)
  const words = typed.trim().toLowerCase()
  const found = words ? choice.kinds.filter((k) => k.label.toLowerCase().includes(words) || k.name.includes(words)) : []
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (!homeKeys(e) || !/^[1-3]$/.test(e.key)) return
      const k = top[Number(e.key) - 1]
      if (!k) return
      e.preventDefault()
      choose(k.name)
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [top, choose])
  return (
    <div className="hm-pick">
      <ol className="hm-pick-l" aria-label="Kinds of work">
        {top.map((k, i) => (
          <li key={k.name}>
            <button type="button" className="hm-pick-r" disabled={busy} onClick={() => choose(k.name)}>
              <kbd aria-hidden="true">{i + 1}</kbd>
              <b>{k.label}</b>
              {k.name === choice.suggested && <span className="hm-pick-tag">My pick</span>}
            </button>
          </li>
        ))}
      </ol>
      <input
        {...NOT_A_LOGIN}
        className="hm-pick-in"
        aria-label="Another kind of work"
        placeholder="Or type another, such as Go, or SQL"
        value={typed}
        onChange={(e) => setTyped(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && found[0]) {
            e.preventDefault()
            choose(found[0].name)
          }
        }}
      />
      {words && (
        <ul className="hm-pick-f">
          {found.slice(0, 5).map((k) => (
            <li key={k.name}><button type="button" disabled={busy} onClick={() => choose(k.name)}>{k.label}</button></li>
          ))}
          {!found.length && <li className="hm-pick-none">I don’t know that kind of work yet. Pick the nearest.</li>}
        </ul>
      )}
    </div>
  )
}

/** The agent's other earlier work, to pick one to debrief instead: one
 *  line offers it, and the list opens under it. */
function Earlier({ work, shown, ask }: { work: EarlierWork[]; shown: string; ask: (key: string) => Promise<unknown> }) {
  const [open, setOpen] = useState(false)
  const others = work.filter((w) => w.key !== shown)
  if (!open)
    return (
      <p className="hm-also">
        Or <button type="button" onClick={() => setOpen(true)}>pick something else</button>.
      </p>
    )
  return (
    <ul className="hm-pk" aria-label="Earlier work">
      {others.map((w) => (
        <li key={w.key}>
          <button type="button" className="hm-pk-r" onClick={() => void ask(w.key)}>
            <span><b>{w.title}</b><small>{w.sub}, in {w.project}</small></span>
            <time dateTime={w.at}>{day(w.at)}</time>
          </button>
        </li>
      ))}
    </ul>
  )
}

/** A day as the list says it: "Today", or "Thu 5 Nov". */
function day(at: string): string {
  const d = new Date(at)
  if (d.toDateString() === new Date().toDateString()) return 'Today'
  return d.toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short' })
}

/** The next line for another pile, picked by its number: what ↵ opens. */
function pileNext(t: TeachWaiting, was: HomeNext): HomeNext {
  const n = t.count
  const choices = n === 1 ? '1 choice' : `${n} choices`
  return {
    ...was,
    id: `teach:${t.skill.name}:${n}`,
    title: t.skill.new ? `Start a ${t.skill.title} skill` : `Teach ${t.skill.title}`,
    sub: `${choices}. The first: ${t.first}`,
    to: `teach/${t.skill.name}`,
  }
}

/** Each part of the first skill, a bar in the colour of what its checks found. */
const STATE: Record<PartCheck, string> = { notChecked: 'unchecked', waiting: 'waiting', checking: 'checking', works: 'holds', held: 'holds', noDifference: 'not', failed: 'not' }
const SAID: Record<string, string> = { unchecked: 'not checked yet', waiting: 'waiting to be checked', checking: 'being checked', holds: 'holds', not: 'changed nothing' }
export function PartBars({ parts }: { parts: PartCheck[] }) {
  const shown = parts.slice(0, 12).map((p) => STATE[p])
  const said = Object.entries(SAID).map(([k, w]) => [shown.filter((s) => s === k).length, w] as const).filter(([n]) => n).map(([n, w]) => `${n} ${w}`).join(', ')
  return (
    <span className="bars parts" role="img" aria-label={said}>
      {shown.map((s, i) => <i key={i} className={`st-${s}`} />)}
    </span>
  )
}

/** How far along the four steps a first skill is. */
export function PathBars({ done }: { done: number }) {
  const word = (i: number) => (i < done ? 'Done' : i === done ? 'Now' : 'To come')
  return (
    <span className="bars" role="img" aria-label={`${done} of 4 steps done`}>
      {[0, 1, 2, 3].map((i) => <i key={i} className={i < done ? 'on' : i === done ? 'now' : ''} title={`Step ${i + 1}: ${word(i)}`} />)}
    </span>
  )
}

/** A score's squares, said: "10 better, 1 the same, 1 worse". */
function squaresSaid(squares: TimelineItem['squares']): string {
  const n = (k: string) => squares.filter((q) => q === k).length
  return [`${n('better')} better`, `${n('same')} the same`, `${n('worse')} worse`].join(', ')
}
