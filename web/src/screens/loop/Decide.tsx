// A persona's page (board DecideA), opened from home: the rules your agent is
// given, a sentence each, under the headings kelve writes; those not grouped
// yet together at the end, with none. Its name is the title, typed over to
// rename it (K from the first rule reaches it); one quiet action, O, turns it
// on when it isn't. ↵ opens a rule to the person's own
// words that made it, and nothing else. Typing over a rule changes it, A
// adds one, ⌫ removes one, asked once in the page. A rule that isn't working
// says so in one red line. After a change, one grey line says what their
// agent is now told. Empty, one line offers to bring over what they've
// already taught. At the end, one quiet line leads to comparing.

import { useEffect, useMemo, useRef, useState } from 'react'
import { flushSync } from 'react-dom'
import { post } from '../../api/client'
import type { CompareTasks, PersonaBroughtView, PersonaEditedView, PersonaRecordView, PersonasView, PersonaView } from '../../api/types'
import { exampleCompareTasks, examplePersona } from '../../example/persona'
import { count, times } from '../../loop'
import { useLoad } from '../../useLoad'
import { useScreenKeys } from '../../ui/keys'
import { asOf, Coded, hrefTo, Write } from './Bits'
import '../../styles/persona.css'

/** The rule being written: one of theirs, by id, or a new one. */
type Editing = { id: number | 'new'; text: string }

/** The way into comparing, in one quiet line, as comparing stands. */
function compareLine(t: CompareTasks | undefined): string | null {
  if (!t) return null
  const c = t.comparisons[0]
  if (c && (c.state === 'ready')) return 'Your comparison is ready to pick from'
  if (c && c.state === 'finished') return 'See how your comparison came out'
  if (c && c.state !== 'failed') return 'Your comparison is running'
  if (t.tasks.length === 0) return null
  return 'See what difference it makes, on a past task'
}

/** The rules, active, in their groups: kelve's headings first, as the first rule in each came, and those with none at the end. */
function grouped(records: PersonaRecordView[]): Array<{ group: string; rules: PersonaRecordView[] }> {
  // A rule changed keeps the place of the one it replaced: the first of its line.
  const first = new Map<number, number>()
  const rootOf = (id: number): number => {
    const known = first.get(id)
    if (known !== undefined) return known
    first.set(id, id)
    const before = records.find((r) => r.state.kind === 'superseded' && r.state.by === id)
    const root = before ? Math.min(id, rootOf(before.id)) : id
    first.set(id, root)
    return root
  }
  const active = records.filter((r) => r.state.kind === 'active').sort((a, b) => rootOf(a.id) - rootOf(b.id))
  const groups: Array<{ group: string; rules: PersonaRecordView[] }> = []
  for (const r of active) {
    const g = r.group.trim()
    let at = groups.find((x) => x.group === g)
    if (!at) {
      at = { group: g, rules: [] }
      groups.push(at)
    }
    at.rules.push(r)
  }
  return [...groups.filter((g) => g.group), ...groups.filter((g) => !g.group)]
}

/** Where to start, from the address: a rule to open, `?rule=12`. */
const ruleAsked = () => Number(new URLSearchParams(location.hash.split('?')[1] ?? '').get('rule')) || null

/** The persona's name, as the cursor's place above its first rule. */
const TITLE = -1

/** A persona's page: `which` is the one opened from home, or none for the one that's on. */
export function Decide({ example, which = null }: { example?: boolean; which?: number | null }) {
  const as = example ? asOf() : null
  const loaded = useLoad<PersonaView>(example ? null : `/api/persona${which ? `?persona=${which}` : ''}`, ['persona'])
  const comparing = useLoad<CompareTasks>(example ? null : '/api/comparisons', ['comparisons'])
  const fixture = useMemo(() => (example ? { persona: examplePersona(as, which), compare: exampleCompareTasks(as) } : null), [example, as, which])
  // What the person changed here, in the example, where nothing is kept.
  const [local, setLocal] = useState<PersonaRecordView[] | null>(null)
  const [localName, setLocalName] = useState<string | null>(null)
  const [localOn, setLocalOn] = useState(false)
  const shown = fixture ? { ...fixture.persona, records: local ?? fixture.persona.records } : loaded.data
  const persona = shown && fixture ? { ...shown, name: localName ?? shown.name, on: shown.on || localOn } : shown
  const groups = useMemo(() => grouped(persona?.records ?? []), [persona?.records])
  const rules = groups.flatMap((g) => g.rules)

  const asked = as === 'one' ? 2 : as === 'threeof' ? 3 : as === 'again' ? 6 : example ? null : ruleAsked()
  const [cur, setCur] = useState<number | null>(asked)
  const [open, setOpen] = useState(as === 'one' || as === 'threeof' || (!example && asked != null))
  const [editing, setEditing] = useState<Editing | null>(
    as === 'typing' ? { id: 6, text: 'Never say the tests pass unless you ran them, and name the command.' } : as === 'adding' ? { id: 'new', text: 'Prefer deleting code to adding a setting.' } : null,
  )
  const [removing, setRemoving] = useState<number | null>(null)
  const [told, setTold] = useState<{ id: number; text: string } | null>(null)
  const [said, setSaid] = useState<string | null>(null)
  const [brought, setBrought] = useState<string | null>(null)
  const [bringing, setBringing] = useState(false)
  // The name, being typed over: renaming it.
  const [naming, setNaming] = useState<string | null>(as === 'naming' ? 'Side projects' : null)
  const named = persona?.id != null
  const at = cur === TITLE && named ? TITLE : Math.max(0, rules.findIndex((r) => r.id === cur))
  const here = at === TITLE ? undefined : (rules[at] as PersonaRecordView | undefined)
  const onTitle = at === TITLE
  const writer = useRef<HTMLTextAreaElement>(null)
  const namer = useRef<HTMLTextAreaElement>(null)

  useEffect(() => {
    if (here) document.querySelector(`[data-rule="${here.id}"]`)?.scrollIntoView({ block: 'nearest' })
  }, [here?.id])

  const settle = () => {
    setEditing(null)
    setNaming(null)
    setRemoving(null)
    setSaid(null)
    ;(document.activeElement as HTMLElement | null)?.blur()
  }
  const move = (by: number) => {
    // Above the first rule is the name.
    const to = Math.min(rules.length - 1, Math.max(named ? TITLE : 0, at + by))
    const next = to === TITLE ? TITLE : rules[to]?.id
    if (next === undefined) return
    settle()
    setCur(next)
    setOpen(false)
    setTold(null)
  }
  const kept = (e: PersonaEditedView, replaces: number | null) => {
    if (fixture) setLocal((l) => [...(l ?? fixture.persona.records).filter((r) => r.id !== replaces), e.record])
    setCur(e.record.id)
    setTold({ id: e.record.id, text: e.told })
    setEditing(null)
    setOpen(false)
    ;(document.activeElement as HTMLElement | null)?.blur()
  }
  const save = async () => {
    if (!editing) return
    const rule = editing.text.trim()
    const was = editing.id === 'new' ? null : rules.find((r) => r.id === editing.id)
    if (!rule || rule === was?.rule) {
      settle()
      return
    }
    setSaid(null)
    if (fixture) {
      const id = editing.id === 'new' ? 100 + rules.length : editing.id
      const base = was ?? { ...rules[0], id, group: '', inputs: [], saidAgain: 0 }
      kept({ record: { ...base, id, rule, whose: 'person' }, told: `${was ? 'Updated' : 'Added'}. Your agent is told this at the start of each session, from its next session.` }, was?.id ?? null)
      return
    }
    try {
      const e = editing.id === 'new'
        ? await post<PersonaEditedView>(`/api/persona/rules${persona?.id ? `?persona=${persona.id}` : ''}`, { rule })
        : await post<PersonaEditedView>(`/api/persona/records/${editing.id}/reword`, { rule })
      kept(e, was?.id ?? null)
    } catch (e) {
      setSaid((e as Error).message)
    }
  }
  const remove = async (id: number) => {
    const i = rules.findIndex((r) => r.id === id)
    if (fixture) setLocal((l) => (l ?? fixture.persona.records).filter((r) => r.id !== id))
    else {
      try {
        await post(`/api/persona/records/${id}/retire`)
      } catch (e) {
        setSaid((e as Error).message)
        return
      }
    }
    setRemoving(null)
    setOpen(false)
    setTold(null)
    const next = rules[i + 1] ?? rules[i - 1]
    setCur(next?.id ?? null)
  }
  const add = () => {
    setRemoving(null)
    setTold(null)
    setEditing({ id: 'new', text: '' })
  }
  const bring = async () => {
    if (bringing || example) return
    setBringing(true)
    try {
      const b = await post<PersonaBroughtView>('/api/persona/bring')
      setBrought(
        b.took > 0
          ? `Brought over ${count(b.took)} of your answers. kelve is writing them down as rules.`
          : b.already > 0 ? 'What you’ve taught is here already.' : 'There was nothing to bring over yet.',
      )
    } catch (e) {
      setBrought((e as Error).message)
    } finally {
      setBringing(false)
    }
  }
  const rename = async () => {
    const name = naming?.trim() ?? ''
    if (!name || name === persona?.name || persona?.id == null) {
      settle()
      return
    }
    if (fixture) setLocalName(name)
    else {
      try {
        await post<PersonasView>(`/api/persona/personas/${persona.id}/rename`, { name })
      } catch (e) {
        setSaid((e as Error).message)
        return
      }
    }
    settle()
  }
  const turnOn = async () => {
    if (persona?.id == null || persona.on) return
    if (fixture) setLocalOn(true)
    else {
      try {
        await post<PersonasView>(`/api/persona/personas/${persona.id}/on`)
      } catch (e) {
        setSaid((e as Error).message)
      }
    }
  }

  useScreenKeys((k) => {
    if (k.key === 'esc') {
      if (editing || removing != null || naming !== null) {
        settle()
        return true
      }
      if (open) {
        setOpen(false)
        return true
      }
      return false
    }
    if (k.key === '↵') {
      if (naming !== null) {
        void rename()
        return true
      }
      if (onTitle && !k.writing) {
        startNaming(persona?.name ?? '')
        return true
      }
      if (editing) {
        void save()
        return true
      }
      if (removing != null) {
        void remove(removing)
        return true
      }
      if (k.writing) return false
      if (!here) {
        void bring()
        return true
      }
      setOpen((o) => !o)
      return true
    }
    if ((k.key === '↓' || k.key === '↑') && k.writing) return false
    if (k.key === 'j' || k.key === '↓') {
      move(1)
      return true
    }
    if (k.key === 'k' || k.key === '↑') {
      move(-1)
      return true
    }
    if (k.writing) return false
    if (k.key === 'a') {
      add()
      return true
    }
    if (k.key === '⌫' && here) {
      setRemoving(here.id)
      return true
    }
    if (k.key === 'o' && persona && !persona.on && named) {
      void turnOn()
      return true
    }
    return false
  })
  const startNaming = (text: string) => {
    flushSync(() => {
      setRemoving(null)
      setTold(null)
      setNaming(text)
    })
    const w = namer.current
    w?.focus({ preventScroll: true })
    w?.setSelectionRange(w.value.length, w.value.length)
  }

  // Typing over the rule in focus changes it: the first letter starts the new words.
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || e.defaultPrevented || e.key.length !== 1 || e.key === ' ') return
      if (editing || naming !== null || (!here && !onTitle)) return
      const t = e.target instanceof HTMLElement ? e.target : null
      if (t?.closest('input, textarea, select, button, a, [contenteditable="true"]')) return
      if (/^[jka]$/.test(e.key) || (e.key === 'o' && persona && !persona.on)) return
      e.preventDefault()
      // Typing over the name renames it.
      if (onTitle) {
        startNaming(e.key)
        return
      }
      if (!here) return
      // At once, so the next letters land in it too.
      flushSync(() => {
        setRemoving(null)
        setTold(null)
        setEditing({ id: here!.id, text: e.key })
      })
      const w = writer.current
      w?.focus({ preventScroll: true })
      w?.setSelectionRange(w.value.length, w.value.length)
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  })

  if (!persona) {
    if (loaded.error) return <div className="s"><p className="s-quiet" role="alert">{loaded.error}</p></div>
    return <div className="s" aria-busy="true" />
  }

  const pick = (r: PersonaRecordView) => {
    if (editing?.id === r.id) return
    settle()
    if (r.id === here?.id) setOpen((o) => !o)
    else {
      setCur(r.id)
      setOpen(true)
      setTold(null)
    }
  }
  const line = compareLine(fixture ? fixture.compare : comparing.data)

  return (
    <div className="s">
      <div className={`s-title${onTitle ? ' cur' : ''}`} onClick={() => { if (named && naming === null) { setCur(TITLE); startNaming(persona.name) } }}>
        {naming !== null ? (
          <div className="s-h"><Write ref={namer} value={naming} onChange={setNaming} placeholder="Its name" label="Its name" autoFocus /></div>
        ) : (
          <h1 className="s-h">{persona.name}</h1>
        )}
        {onTitle && naming !== null && said && <p className="s-bad" role="alert">{said}</p>}
      </div>
      {named && !persona.on && (
        <p style={{ margin: '10px 0 0' }}><button type="button" className="s-add" onClick={() => void turnOn()}>Turn it on<span className="s-k">O</span></button></p>
      )}

      {rules.length === 0 && !editing && persona.on && (
        <section className="s-grp">
          <p>
            <button type="button" className="s-go" onClick={() => void bring()} disabled={bringing}>
              Bring over what you’ve already taught your agent<span className="s-k" aria-hidden="true">↵</span>
            </button>
          </p>
          {(brought || bringing) && <p className="s-follow" role="status">{bringing ? 'Bringing it over.' : brought}</p>}
        </section>
      )}

      {groups.map((g) => (
        <section className="s-grp" key={g.group || 'none'} aria-label={g.group || 'Not grouped yet'}>
          {g.group && <h2>{g.group}</h2>}
          {g.rules.map((r) => {
            const isCur = r.id === here?.id
            const isOpen = isCur && open
            const writing = editing?.id === r.id
            return (
              <div key={r.id} data-rule={r.id} className={`s-rule${isCur ? ' cur' : ''}`} onClick={() => pick(r)} aria-expanded={isOpen}>
                {writing ? (
                  <Write ref={writer} value={editing.text} onChange={(text) => setEditing({ id: r.id, text })} placeholder="Write the rule in a sentence." label="The rule" autoFocus />
                ) : (
                  <p><Coded text={r.rule} />{isCur && !isOpen && removing !== r.id && <span className="s-k" aria-hidden="true">↵</span>}</p>
                )}
                {r.notWorking ? <p className="s-bad">{r.notWorking}</p> : r.saidAgain > 0 && <p className="s-bad">You’ve had to say this again{r.saidAgain > 1 ? ` ${times(r.saidAgain)}` : ''}.</p>}
                {isOpen && !writing && r.inputs.map((i) => <p key={i.id} className="s-from">“<Coded text={i.said} />”</p>)}
                {isOpen && !writing && removing !== r.id && (
                  <p className="s-from"><button type="button" className="s-add" onClick={(e) => { e.stopPropagation(); setRemoving(r.id) }}>Remove it<span className="s-k">⌫</span></button></p>
                )}
                {removing === r.id && (
                  <p className="s-bad" role="alert">
                    Remove this rule?{' '}
                    <button type="button" className="s-ql" onClick={(e) => { e.stopPropagation(); void remove(r.id) }}>Remove it</button>
                    <span className="s-k">↵</span>{'  '}
                    <button type="button" className="s-add" style={{ marginLeft: 16 }} onClick={(e) => { e.stopPropagation(); settle() }}>Keep it</button>
                    <span className="s-k">Esc</span>
                  </p>
                )}
                {told?.id === r.id && <p className="s-follow" role="status"><Coded text={told.text} /></p>}
                {isCur && said && <p className="s-bad" role="alert">{said}</p>}
              </div>
            )
          })}
        </section>
      ))}

      {editing?.id === 'new' && (
        <section className="s-grp">
          <div className="s-rule cur">
            <Write ref={writer} value={editing.text} onChange={(text) => setEditing({ id: 'new', text })} placeholder="Write the rule in a sentence." label="A new rule" autoFocus />
            {said && <p className="s-bad" role="alert">{said}</p>}
          </div>
        </section>
      )}

      <div className="s-end">
        {!editing && <p><button type="button" className="s-add" onClick={add}>Add a rule<span className="s-k">A</span></button></p>}
        {line && rules.length > 0 && persona.on && <p><a className="s-go s-quiet" href={hrefTo('compare', example)}>{line}</a></p>}
      </div>
    </div>
  )
}
