// Your skills (boards Skills, SkillsEmpty, SkillSuggested, CheckConfirm and
// CheckRunning): the list down the side, by name, and one skill beside it,
// always editable in place as live markdown, its title and what it's for
// included, saved as you type. Beside each part's `###` line, in the margin,
// its state and what its check found. What needs you, such as clearer
// wording a check found, is above it. One Check, for the skill's new parts;
// checks run as settings say: when you agree, with what they take in front
// of you, or by themselves; never past the week's runs, and not at all when
// they're off, which the page says where a check would be offered.

import { type ReactNode, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { ApiError, post } from '../api/client'
import type { CheckRun, PartAskView, PartCheck, PartVerdict, SkillChanged, SkillItem, SkillPartView, SkillSaved, SkillView, SkillsView, SuggestedSkill } from '../api/types'
import { Wait } from './SkillsWait'
import { hrefOf, type Route } from '../routes'
import { Btn, Dialog, NOT_A_LOGIN, Toast } from '../ui/kit'
import { Markdown } from '../ui/markdown'
import { Writer, type WriterHandle } from '../ui/Writer'
import { useLoad } from '../useLoad'
import { JobsNow } from '../ui/AsTheyCome'
import { PART_WORDS, VERDICT_COLOUR } from '../ui/partWords'

export type SkillsRoute = Extract<Route, { screen: 'skills' | 'skill' | 'skill-new' | 'skill-suggested' }>

const OWN: Route['screen'][] = ['skills', 'skill', 'skill-new', 'skill-suggested']

/** Whether a screen is one of these. */
export const isSkillsRoute = (route: Route): route is SkillsRoute => OWN.includes(route.screen)

export function SkillsScreens({ route, example }: { route: SkillsRoute; example?: boolean }) {
  return <SkillsPage route={route} example={example} />
}

/** Whether the address asks for something: `?check` opens the check's dialog. */
function asked(name: string): boolean {
  return new URLSearchParams(location.hash.split('?')[1] ?? '').has(name)
}

/** The words an error says, or a plain apology. */
const said = (e: unknown) => (e instanceof ApiError ? e.message : 'Something went wrong. Try again in a moment.')

/** A toast, with Undo when there's a way back; it goes by itself. */
type Said = { text: string; undo?: () => Promise<unknown> }

function useSaid(): [ReactNode, (s: Said | null) => void] {
  const [now, setNow] = useState<Said | null>(null)
  useEffect(() => {
    if (!now) return
    const t = window.setTimeout(() => setNow(null), 8000)
    return () => window.clearTimeout(t)
  }, [now])
  const node = now ? (
    <Toast
      action={
        now.undo
          ? {
              label: 'Undo',
              run: () => {
                const undo = now.undo
                setNow(null)
                void undo?.().catch((e) => setNow({ text: said(e) }))
              },
            }
          : undefined
      }
    >
      {now.text}
    </Toast>
  ) : null
  return [node, setNow]
}

function SkillsPage({ route, example }: { route: SkillsRoute; example?: boolean }) {
  const list = useLoad<SkillsView>('/api/skills', ['skills', 'asks'])
  if (!list.data) return <Wait error={list.error} example={example} />
  const all = list.data.skills
  if (route.screen === 'skills' && all.length === 0 && list.data.suggested.length === 0) return <Empty example={example} />
  // The skills page opens on your first skill, or what kelve suggests.
  const suggested = route.screen === 'skill-suggested' ? route.id : route.screen === 'skills' && all.length === 0 ? list.data.suggested[0]?.id : undefined
  const current = route.screen === 'skill' ? route.name : route.screen === 'skill-new' ? 'new' : suggested ? `suggested/${suggested}` : (all[0]?.id ?? '')
  return (
    <div className="sk">
      <Side list={list.data} current={current} example={example} />
      {suggested ? (
        <Suggested key={suggested} id={suggested} example={example} />
      ) : route.screen === 'skill-new' ? (
        <SkillDoc key="new" names={all.map((s) => s.name)} example={example} />
      ) : (
        <SkillDoc key={current} id={current} example={example} />
      )}
    </div>
  )
}

/** No skills yet: where they come from. */
function Empty({ example }: { example?: boolean }) {
  return (
    <div className="sk-empty">
      <h1>No skills yet</h1>
      <p>Teach your agent something in a debrief, and it goes into a skill.</p>
      <div className="sk-acts">
        <Btn kind="primary" size="large" href={hrefOf('', example)}>Read your first debrief</Btn>
        <Btn kind="quiet" size="large" href={hrefOf('skills/new', example)}>Write one yourself</Btn>
      </div>
    </div>
  )
}

/** A skill's state in the list, in a few words, when it has one worth saying. */
function metaOf(s: SkillItem): ReactNode {
  if (s.checking) return <span className="sk-meta sk-busy"><i className="sk-dot sk-dot-spin" aria-hidden="true" />Checking</span>
  if (s.waiting) return <span className="sk-meta">Waiting</span>
  if (s.toChoose > 0) return <span className="sk-meta red">{s.toChoose} to choose</span>
  if (s.failed > 0) return <span className="sk-meta red">{s.failed} to rewrite</span>
  if (s.followed) return <span className="sk-meta sk-fol">Followed</span>
  return null
}

/** Your skills down the side: what kelve suggests, then each by name. */
function Side({ list, current, example }: { list: SkillsView; current: string; example?: boolean }) {
  return (
    <nav className="sk-side" aria-label="Your skills">
      <div className="sk-group">
        {list.suggested.map((s) => (
          <a key={s.id} className="sk-item" href={hrefOf(`skills/suggested/${s.id}`, example)} aria-current={current === `suggested/${s.id}` ? 'page' : undefined}>
            <span>{s.title}</span>
            <span className="sk-meta red">New</span>
          </a>
        ))}
        {list.skills.map((s) => (
          <a key={s.id} className={`sk-item${s.kind === 'project' ? ' mono' : ''}`} href={hrefOf(`skills/${s.id}`, example)} aria-current={current === s.id ? 'page' : undefined}>
            <span>{s.title}</span>
            {metaOf(s)}
          </a>
        ))}
      </div>
      <Btn kind="quiet" size="small" href={hrefOf('skills/new', example)}>New skill</Btn>
    </nav>
  )
}

/** A part's state: a dot, and its word. */
export function PartState({ check, hide }: { check: PartCheck; hide?: boolean }) {
  return (
    <span className={`sk-st ${check}`}>
      <i className={`sk-dot${check === 'checking' ? ' sk-dot-spin' : ''}`} aria-hidden="true" />
      <span className={hide ? 'sk-stw' : undefined}>{PART_WORDS[check]}</span>
    </span>
  )
}

/** A part's verdict, once a check has found one: a dot in its state colour, and the verdict in your words. */
export function VerdictState({ verdict, hide }: { verdict: PartVerdict; hide?: boolean }) {
  return (
    <span className={`sk-st ${VERDICT_COLOUR[verdict.verdict]}`}>
      <i className="sk-dot" aria-hidden="true" />
      <span className={hide ? 'sk-stw' : undefined}>{verdict.words}</span>
    </span>
  )
}

/** Whether a part shows its verdict: it has one, and isn't being checked again. */
const showsVerdict = (part: SkillPartView): part is SkillPartView & { verdict: PartVerdict } =>
  part.verdict !== null && part.check !== 'waiting' && part.check !== 'checking'

/** The line under a part's state: what its check found. While it's checked, the line at the top says how far. */
function hintOf(part: SkillPartView): string {
  if (part.check === 'waiting' || part.check === 'checking') return ''
  if (part.check === 'noDifference' && part.kept) return 'You kept it anyway'
  if (part.verdict) return part.verdict.line
  return part.hint
}

/** A skill's file in three: its front matter's lines, its `#` title, and the rest. */
type Sheet = { front: string[]; title: string; body: string }

function sheetOf(markdown: string): Sheet {
  let rest = markdown
  let front: string[] = []
  const m = rest.match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n?/)
  if (m) {
    front = m[1].split(/\r?\n/)
    rest = rest.slice(m[0].length)
  }
  rest = rest.replace(/^\s*\n/, '')
  const t = rest.match(/^# (.*)(\r?\n|$)/)
  const title = t ? t[1].trim() : ''
  if (t) rest = rest.slice(t[0].length)
  return { front, title, body: rest.replace(/^(\s*\n)+/, '') }
}

/** A front matter value, by its key. */
const valueOf = (front: string[], key: string) => front.find((l) => l.startsWith(`${key}:`))?.slice(key.length + 1).trim() ?? ''

function withValue(front: string[], key: string, value: string): string[] {
  const line = `${key}: ${value}`
  return front.some((l) => l.startsWith(`${key}:`)) ? front.map((l) => (l.startsWith(`${key}:`) ? line : l)) : [...front, line]
}

function markdownOf(s: Sheet): string {
  const body = s.body.replace(/\s+$/, '')
  return `---\n${s.front.join('\n')}\n---\n\n# ${s.title}\n${body ? `\n${body}\n` : ''}`
}

/** A name for a new skill from its title: lowercase words joined by hyphens, and not one you have. */
function nameFor(title: string, taken: string[]): string {
  const base =
    title
      .toLowerCase()
      .normalize('NFKD')
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '')
      .slice(0, 60)
      .replace(/-+$/, '') || 'my-skill'
  let name = base
  for (let n = 2; taken.includes(name); n++) name = `${base}-${n}`
  return name
}

/** A heading as a part's `###` line has it, to find the line again. */
const headingKey = (h: string) => h.trim().replace(/\s+/g, ' ').toLowerCase()

/**
 * Puts each part's note beside its `###` line in the editor: as far down as
 * its line, and never over the note above.
 */
function placeNotes(view: ReturnType<WriterHandle['view']>, margin: HTMLElement | null, above: HTMLElement | null) {
  if (!view || !margin) return
  const doc = view.state.doc
  const lines = new Map<string, number>()
  let code = false
  for (let i = 1; i <= doc.lines; i++) {
    const l = doc.line(i)
    if (/^\s*(```|~~~)/.test(l.text)) code = !code
    const h = !code && /^###\s+(.*)$/.exec(l.text)
    if (h && !lines.has(headingKey(h[1]))) lines.set(headingKey(h[1]), l.from)
  }
  const base = margin.getBoundingClientRect().top
  const notes = [...margin.querySelectorAll<HTMLElement>('[data-heading]')]
    .map((el) => ({ el, at: lines.get(el.dataset.heading ?? '') }))
    .sort((a, b) => (a.at ?? 0) - (b.at ?? 0))
  // Below what sits above the margin and runs down into it: a check's line.
  let bottom = above ? above.getBoundingClientRect().bottom - base : -Infinity
  for (const { el, at } of notes) {
    if (at === undefined) {
      el.hidden = true
      continue
    }
    el.hidden = false
    // Where the line is drawn, when it is; else where the editor reckons it is.
    const node = view.domAtPos(at).node
    const line = (node instanceof Element ? node : node.parentElement)?.closest('.cm-line')
    const drawn = line && line.textContent?.trim() ? line.getBoundingClientRect().top : view.lineBlockAt(at).top + view.documentTop
    const top = Math.max(drawn - base, bottom + 12)
    el.style.top = `${top}px`
    el.dataset.at = ''
    bottom = top + el.offsetHeight
  }
  margin.style.minHeight = bottom > 0 ? `${bottom}px` : ''
}

// ---------------------------------------------------------------- one question under a part

/**
 * The one question under a part (board PartHintsAsk): kelve's question in
 * italics, never saved, and the agent's draft faint under it. Tab takes the
 * draft, typing writes your own, ↵ ends it and Esc lets the question go.
 */
function PartAsk({ ask, onAnswer, onDismiss }: { ask: PartAskView; onAnswer: (text: string) => Promise<void>; onDismiss: () => Promise<void> }) {
  const [text, setText] = useState('')
  const [taken, setTaken] = useState(false)
  const [busy, setBusy] = useState(false)
  const box = useRef<HTMLTextAreaElement>(null)
  const fit = () => {
    const t = box.current
    if (!t) return
    t.style.height = 'auto'
    t.style.height = `${t.scrollHeight}px`
  }
  useLayoutEffect(fit, [text])
  const go = async (what: () => Promise<void>) => {
    if (busy) return
    setBusy(true)
    box.current?.blur()
    try {
      await what()
    } finally {
      setBusy(false)
    }
  }
  const ink = !text ? '' : taken && text === ask.draft ? ' taken' : ' mine'
  return (
    <div className="sk-qa">
      <p className="sk-q">{ask.question}</p>
      {!ask.draft && !text && <p className={`sk-coming ${ask.drafting ? 'drafting' : 'waiting'}`}>{ask.drafting ? 'Your agent is drafting an answer.' : 'Waiting for your agent to draft an answer.'}</p>}
      <div className={`sk-a${ink}${!text && ask.draft ? ' drafted' : ''}`}>
        {!text && ask.draft && <div className="sk-draft" aria-hidden="true"><Markdown text={ask.draft} size="small" /></div>}
        <textarea
          ref={box}
          rows={1}
          value={text}
          aria-label={ask.question}
          spellCheck
          disabled={busy}
          {...NOT_A_LOGIN}
          onChange={(e) => {
            setText(e.target.value)
            if (!e.target.value) setTaken(false)
          }}
          onKeyDown={(e) => {
            if (e.key === 'Tab' && !text && ask.draft) {
              e.preventDefault()
              setText(ask.draft)
              setTaken(true)
            } else if (e.key === 'Enter' && !e.shiftKey && !(text.split(/^\s*```/m).length % 2 === 0)) {
              e.preventDefault()
              if (text.trim()) void go(() => onAnswer(text))
            } else if (e.key === 'Escape') {
              e.preventDefault()
              e.stopPropagation()
              void go(onDismiss)
            }
          }}
        />
        <span className="sk-ks" aria-hidden="true">{!text && ask.draft ? <kbd>Tab</kbd> : <kbd>↵</kbd>}<kbd>Esc</kbd></span>
      </div>
    </div>
  )
}

/** A new skill, before it's named: nothing's written until it has a title. */
const NEW = markdownOf({ front: ['name: ', 'description: '], title: '', body: '' })

function SkillDoc({ id, names, example }: { id?: string; names?: string[]; example?: boolean }) {
  const [made, setMade] = useState<string | null>(null)
  const at = `/api/skills/${encodeURIComponent(made ?? id ?? '')}`
  const skill = useLoad<SkillView>(id || made ? at : null, ['skills', 'asks'])
  const [confirm, setConfirm] = useState(() => asked('check'))
  const [toast, say] = useSaid()
  const [draft, setDraft] = useState<string | null>(null)
  const [problems, setProblems] = useState<string[]>([])
  // What was last saved: the server's text, as long as it's still that, is ours.
  const saved = useRef<string | null>(null)
  const writer = useRef<WriterHandle>(null)
  const margin = useRef<HTMLDivElement>(null)
  const named = useRef<HTMLTextAreaElement>(null)
  const what = useRef<HTMLTextAreaElement>(null)
  const aside = useRef<HTMLDivElement>(null)
  // Where each question under a part sits in the editor, as it draws them.
  const [slots, setSlots] = useState<Record<number, HTMLElement>>({})
  const findSlots = useCallback(() => {
    const found: Record<number, HTMLElement> = {}
    for (const el of writer.current?.view()?.dom.querySelectorAll<HTMLElement>('[data-ask]') ?? []) found[Number(el.dataset.ask)] = el
    setSlots((was) => (Object.keys(found).length === Object.keys(was).length && Object.entries(found).every(([k, el]) => was[Number(k)] === el) ? was : found))
  }, [])
  const place = useCallback(() => {
    findSlots()
    // Its title and what it's for wrap, as tall as their words.
    for (const w of [named.current, what.current]) {
      if (!w) continue
      w.style.height = 'auto'
      w.style.height = `${w.scrollHeight}px`
    }
    placeNotes(writer.current?.view() ?? null, margin.current, aside.current?.firstElementChild instanceof HTMLElement ? aside.current.firstElementChild : null)
  }, [])
  // The notes follow the editor as it changes and grows.
  const follow = useCallback(() => window.setTimeout(place, 0), [place])
  useLayoutEffect(place)
  useEffect(() => {
    window.addEventListener('resize', place)
    return () => window.removeEventListener('resize', place)
  }, [place])

  const s = skill.data
  const server = s?.markdown ?? null
  // The skill changed by something else, such as clearer wording, while
  // nothing of yours is waiting to be saved: it shows as it is now.
  useEffect(() => {
    if (server !== null && draft !== null && draft === saved.current && server !== draft) setDraft(null)
  }, [server, draft])

  // The questions under parts, as the editor places them: once it's there, and as they change.
  const [answeredHere, setAnsweredHere] = useState<number[]>([])
  const asks = useMemo<Array<{ heading: string; id: number }>>(
    () => (s?.sections ?? []).flatMap((sec) => sec.parts).filter((p) => p.ask && !answeredHere.includes(p.ask.id)).map((p) => ({ heading: p.heading, id: p.ask?.id ?? 0 })),
    [s, answeredHere],
  )
  const asksKey = asks.map((a) => `${a.id}:${a.heading}`).join('|')
  // Opened at a part, as home's lines open it (`?part=<id>`, or its key):
  // the page goes to it once, with its note beside it, and its one question
  // has the caret.
  const wanted = useRef(new URLSearchParams(location.hash.split('?')[1] ?? '').get('part'))
  useEffect(() => {
    const w = wanted.current
    const part = w ? (s?.sections ?? []).flatMap((sec) => sec.parts).find((p) => String(p.id) === w || p.key === w) : undefined
    if (!part) return
    wanted.current = null
    let tries = 0
    let t = 0
    const go = () => {
      const note = margin.current?.querySelector<HTMLElement>(`[data-heading="${CSS.escape(headingKey(part.heading))}"]`)
      if (note && !note.hidden) note.scrollIntoView({ block: 'center' })
      const field = part.ask ? document.querySelector<HTMLTextAreaElement>(`[data-ask="${part.ask.id}"] textarea`) : null
      if (field) field.focus({ preventScroll: true })
      else if ((part.ask || !note || note.hidden) && tries++ < 40) t = window.setTimeout(go, 75)
    }
    go()
    return () => window.clearTimeout(t)
  }, [s])
  useEffect(() => {
    let tries = 0
    let t = 0
    const give = () => {
      const v = writer.current?.view()
      if (!v) {
        if (tries++ < 100) t = window.setTimeout(give, 50)
        return
      }
      void import('../ui/writerParts').then((m) => {
        m.showAsks(v, asks)
        window.setTimeout(findSlots, 0)
      })
    }
    give()
    return () => window.clearTimeout(t)
    // `asks` follows `asksKey`.
  }, [asksKey, findSlots])

  const text = draft ?? server ?? NEW
  const sheet = sheetOf(text)
  const isNew = !id && !made

  // Saved as you type, once it's said nothing for a moment. A new skill is
  // made once it has a title; it keeps the name its title gave it.
  useEffect(() => {
    if (draft === null || draft === server || example) return
    const t = window.setTimeout(() => {
      void (async () => {
        try {
          let r: SkillSaved
          let markdown = draft
          if (isNew) {
            if (!sheet.title.trim()) return
            markdown = markdownOf({ ...sheet, front: withValue(sheet.front, 'name', nameFor(sheet.title, names ?? [])) })
            r = await post<SkillSaved>('/api/skills', { markdown })
          } else {
            r = await post<SkillSaved>(at, { markdown })
          }
          setProblems(r.saved ? [] : r.problems)
          if (!r.saved) return
          saved.current = markdown
          if (isNew) {
            setDraft(markdown)
            setMade(r.id)
            // The address follows, without opening the skill again under the person's caret.
            history.replaceState(null, '', hrefOf(`skills/${r.id}`, example))
          } else skill.reload()
        } catch (e) {
          setProblems([said(e)])
        }
      })()
    }, 700)
    return () => window.clearTimeout(t)
    // `sheet` and `names` follow `draft`.
  }, [draft, server, example, isNew, at])

  if (id === '') return <Wait error="There’s no skill here." example={example} />
  if (!isNew && !s) return <Wait error={skill.error} example={example} />
  const parts = s ? s.sections.flatMap((sec) => sec.parts).sort((a, b) => a.line - b.line) : []
  const edit = (next: Partial<Sheet>) => setDraft(markdownOf({ ...sheet, ...next }))
  // The answer is the part's next paragraph: the part turns grey, not checked yet, and Check is there again.
  const answerAsk = async (part: SkillPartView, ask: PartAskView, how: 'answer' | 'dismiss', words = '') => {
    try {
      if (example) {
        if (how === 'answer') {
          const at = text.indexOf(part.markdown)
          if (at >= 0) setDraft(`${text.slice(0, at + part.markdown.length)}\n\n${words}${text.slice(at + part.markdown.length)}`)
        }
      } else {
        await post(`/api/teach/part/${how}`, { id: ask.id, answer: words })
      }
      setAnsweredHere((a) => [...a, ask.id])
      if (!example) skill.reload()
    } catch (e) {
      say({ text: said(e) })
    }
  }

  const run = async (go: () => Promise<Said>) => {
    try {
      say(await go())
    } catch (e) {
      say({ text: said(e) })
    }
    skill.reload()
  }
  const undoOf = (c: SkillChanged): Said['undo'] =>
    c.before != null && c.after != null ? () => post(`${at}/undo`, { before: c.before, after: c.after }).then(() => skill.reload()) : undefined
  const reword = (part: SkillPartView) =>
    run(async () => {
      const c = await post<SkillChanged>(`${at}/part`, { key: part.key, act: 'wording' })
      return { text: c.said, undo: undoOf(c) }
    })
  const settle = (candidate: number, what: 'use' | 'keep') =>
    run(async () => {
      await post<SkillView>(`${at}/waiting`, { candidate, act: what })
      return { text: what === 'use' ? 'It’s in the skill.' : 'The skill stays as it was.' }
    })
  const stop = () => run(async () => ({ text: (await post<SkillChanged>(`${at}/check/stop`)).said }))

  // What needs you, above the skill: what goes against a part, what wouldn't
  // fit, and clearer wording for a part your agent still didn't follow.
  const needs: ReactNode[] = []
  for (const w of s?.waiting ?? []) {
    needs.push(
      <div key={`w${w.id}`} className="sk-need">
        <p>{w.against ? `You taught something that goes against “${w.against}”:` : 'This wouldn’t fit: the skill is at its limit. Take out a part, then add it.'}</p>
        <Markdown text={w.against ? w.markdown.replace(/^###[^\n]*\n/, '') : w.markdown} />
        <div className="pacts">
          <button type="button" className="pa strong" onClick={() => void settle(w.id, 'use')}>{w.against ? 'Use what you taught' : 'Add it'}</button>
          <button type="button" className="pa" onClick={() => void settle(w.id, 'keep')}>{w.against ? 'Keep this' : 'Leave it out'}</button>
        </div>
      </div>,
    )
  }
  for (const part of parts) {
    if (part.check !== 'failed' || !part.failed) continue
    needs.push(
      <div key={`f${part.key}`} className="sk-need">
        <p>“{part.heading}”</p>
        <Markdown text={part.failed.what} size="small" />
        <Markdown text={part.failed.wording} />
        <div className="pacts">
          <button type="button" className="pa strong" onClick={() => void reword(part)}>Use this wording</button>
        </div>
      </div>,
    )
  }

  const unchecked = s?.offer.parts.length ?? 0
  const label = isNew ? 'A new skill' : sheet.title || s?.title || ''
  return (
    <div className="sk-doc">
      <div className="sk-row sk-head">
        <div>
          <h1 className={s?.kind === 'project' ? 'mono' : undefined}>
            <textarea
              ref={named}
              className="sk-title"
              rows={1}
              value={sheet.title}
              placeholder="Name it"
              aria-label="Title"
              spellCheck
              onChange={(e) => edit({ title: e.target.value.replace(/\s*\n\s*/g, ' ') })}
              onKeyDown={(e) => e.key === 'Enter' && e.preventDefault()}
              autoFocus={isNew && !example}
              {...NOT_A_LOGIN}
            />
          </h1>
          <textarea
            ref={what}
            className="sk-what"
            rows={1}
            value={valueOf(sheet.front, 'description')}
            placeholder="What it’s for, and when to use it"
            aria-label="What it’s for"
            spellCheck
            onChange={(e) => edit({ front: withValue(sheet.front, 'description', e.target.value.replace(/\s*\n\s*/g, ' ')) })}
            onKeyDown={(e) => e.key === 'Enter' && e.preventDefault()}
            {...NOT_A_LOGIN}
          />
          {problems.length > 0 && <p className="sk-error" role="alert">{problems.join(' ')}</p>}
          {s?.offer.held && (
            <p className="sk-held" role="note">
              {s.offer.held} <a href={hrefOf('settings/checks', example)}>Open settings</a>
            </p>
          )}
        </div>
        <div className="sk-aside" ref={aside}>
          {s?.running ? (
            <Running run={s.running} onStop={stop} />
          ) : unchecked > 0 ? (
            <Btn size="small" onClick={() => setConfirm(true)}>{unchecked === 1 ? 'Check the new part' : `Check ${unchecked} new parts`}</Btn>
          ) : null}
        </div>
      </div>

      {s && s.problems.length > 0 && problems.length === 0 && (
        <div className="sk-problems" role="note">
          <p>kelve can’t check this skill as it is:</p>
          <ul>
            {s.problems.map((p) => <li key={p}>{p}</li>)}
          </ul>
        </div>
      )}

      {needs.length > 0 && <div className="sk-needs">{needs}</div>}

      <div className="sk-row sk-sheet">
        <Writer
          ref={writer}
          value={sheet.body}
          placeholder="What should your agent do? A part is a ### heading that says the rule, and a sentence or two on why."
          label={`${label}, as you’d edit it`}
          minLines={6}
          onChange={(body) => edit({ body })}
          onLayout={follow}
        />
        {parts.map((part) => {
          const ask = part.ask
          const slot = ask && !answeredHere.includes(ask.id) ? slots[ask.id] : undefined
          return ask && slot ? createPortal(
            <PartAsk ask={ask} onAnswer={(w) => answerAsk(part, ask, 'answer', w)} onDismiss={() => answerAsk(part, ask, 'dismiss')} />,
            slot,
            `ask${ask.id}`,
          ) : null
        })}
        <div className="sk-margin" ref={margin}>
          {parts.map((part) => (
            <div key={part.key} className="sk-note" data-heading={headingKey(part.markdown.split('\n')[0].replace(/^###\s+/, ''))}>
              {showsVerdict(part) ? <VerdictState verdict={part.verdict} /> : <PartState check={part.check} />}
              {hintOf(part) && <span className="sk-hint">{hintOf(part)}</span>}
              {showsVerdict(part) && part.verdict.used && <span className="sk-hint">{part.verdict.used}</span>}
              {showsVerdict(part) && part.verdict.partial && <span className="sk-hint">{part.verdict.partial}</span>}
              {!part.sent && <span className="sk-notsent">Not sent to your agent: it changed nothing twice. Rewrite it, or delete it.</span>}
              {part.uncheckable && part.check === 'notChecked' && <span className="sk-hint">{part.uncheckable}</span>}
              {part.real && (
                <span className={`sk-real${part.real.missed ? ' missed' : ''}`}>
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                    <path d={part.real.missed ? 'M5 12h14' : 'M4 12.5l5 5 11-11'} />
                  </svg>
                  {part.real.line}
                </span>
              )}
              {/* How a part that changed nothing might be rewritten goes here, under what its check found (designs to come). */}
            </div>
          ))}
        </div>
      </div>

      {confirm && s && <CheckDialog skill={s} onClose={() => setConfirm(false)} onDone={(r) => { setConfirm(false); skill.reload(); say(r) }} at={at} />}
      {toast}
    </div>
  )
}

/** A check under way, or only asked for, beside the skill's title: one line that moves, as the agent says how far it's got. */
function Running({ run, onStop }: { run: CheckRun; onStop: () => void }) {
  const runs = `${run.done} of ${run.runs} runs done`
  const line =
    run.stage === 'checking' ? `Your agent is checking, ${runs}` : run.stage === 'comparing' ? 'Runs done, your agent is comparing them' : run.done > 0 ? `Waiting for your agent, ${runs}` : 'Waiting for your agent'
  return (
    <div className="sk-note sk-running">
      <span className={`sk-st ${run.stage === 'waiting' ? 'waiting' : 'checking'}`} role="status">
        <i className={`sk-dot${run.stage === 'waiting' ? '' : ' sk-dot-spin'}`} aria-hidden="true" />
        {line}
      </span>
      {run.stage === 'waiting' && (
        <span className="sk-hint">
          {run.quiet ? 'Your agent went quiet, so it’s waiting again. ' : ''}
          {run.agent
            ? <JobsNow later="It starts next time your agent does kelve’s jobs." soon="Your agent is doing kelve’s jobs as they come, so it starts in a moment." />
            : 'No agent is connected, so nothing’s started. Connect one in Settings, and it starts when it does kelve’s jobs.'}
        </span>
      )}
      <button type="button" className="pa" onClick={onStop}>Stop the check</button>
    </div>
  )
}

/** Checking a skill's new parts: what it takes, before it starts. */
function CheckDialog({ skill, at, onClose, onDone }: { skill: SkillView; at: string; onClose: () => void; onDone: (s: Said) => void }) {
  const [error, setError] = useState('')
  const { parts, tasks, runs, held, when } = skill.offer
  if (parts.length === 0 && held)
    return (
      <Dialog title={when === 'never' ? 'Checks are off' : 'This week’s check runs are used'} onClose={onClose} actions={<Btn kind="primary" onClick={onClose}>Close</Btn>}>
        <p>{held}</p>
      </Dialog>
    )
  if (parts.length === 0)
    return (
      <Dialog title="Every part is checked" onClose={onClose} actions={<Btn kind="primary" onClick={onClose}>Close</Btn>}>
        <p>Change a part, or add one, and kelve can check it.</p>
      </Dialog>
    )
  if (tasks === 0)
    return (
      <Dialog title="No past work to check on yet" onClose={onClose} actions={<Btn kind="primary" onClick={onClose}>Close</Btn>}>
        <p>Once your agent hands over work and you keep it, kelve can check each part on it.</p>
      </Dialog>
    )
  const one = parts.length === 1
  const start = async () => {
    try {
      await post(`${at}/check`, {})
      onDone({ text: one ? 'Asked. Your agent checks it next time it does kelve’s jobs.' : 'Asked. Your agent checks them next time it does kelve’s jobs.' })
    } catch (e) {
      setError(said(e))
    }
  }
  return (
    <Dialog
      title={one ? `Check a new part of ${skill.title}?` : `Check ${parts.length} new parts of ${skill.title}?`}
      onClose={onClose}
      actions={
        <>
          <Btn kind="quiet" onClick={onClose}>Not now</Btn>
          <Btn kind="primary" onClick={() => void start()}>{one ? 'Check it' : 'Check them'}</Btn>
        </>
      }
    >
      <p>
        Your agent redoes past tasks where {one ? 'the part applies' : 'each part applies'}, once with it and once without, each in a fresh copy of your project, until it’s clear whether it changes what your agent does.
      </p>
      <ul className="sk-offer">
        {parts.map((p) => (
          <li key={p.key}>
            <i className="sk-dot" aria-hidden="true" />
            {p.heading}
          </li>
        ))}
      </ul>
      <p>At most {runs} runs of your agent, often fewer. Your own work isn’t touched.</p>
      {held && <p>{held}</p>}
      {error && <p className="sk-error" role="alert">{error}</p>}
    </Dialog>
  )
}

/** A piece of a skill's text: a part, or what's between parts, shown but never checked. */
type Chunk = { part?: SkillPartView; text: string }

/**
 * A skill's body cut into its parts and what's between them, by the lines
 * each part is on. Its front matter, title and the lines under it are left
 * out: the page's heading shows them.
 */
export function chunks(markdown: string, parts: SkillPartView[]): Chunk[] {
  const lines = markdown.split('\n')
  let at = 0
  if (lines[0]?.trim() === '---') {
    const end = lines.findIndex((l, i) => i > 0 && l.trim() === '---')
    at = end < 0 ? 0 : end + 1
  }
  let code = false
  for (; at < lines.length; at++) {
    if (/^\s*(```|~~~)/.test(lines[at])) code = !code
    if (!code && /^#{2,3}\s/.test(lines[at])) break
  }
  const out: Chunk[] = []
  const other = (from: number, to: number) => {
    const text = lines.slice(from, to).join('\n')
    if (text.trim()) out.push({ text })
  }
  for (const part of [...parts].sort((a, b) => a.line - b.line)) {
    const start = part.line - 1
    if (start < at) continue
    other(at, start)
    out.push({ part, text: part.markdown })
    at = start + part.markdown.split('\n').length
  }
  other(at, lines.length)
  return out
}

/** A skill kelve suggests: in full, made only if you say so. */
function Suggested({ id, example }: { id: string; example?: boolean }) {
  const s = useLoad<SuggestedSkill>(`/api/suggested/${encodeURIComponent(id)}`, ['skills'])
  const [error, setError] = useState('')
  const [problems, setProblems] = useState<string[]>([])
  if (!s.data) return <Wait error={s.error} example={example} />
  const d = s.data
  const decide = async (act: 'create' | 'add' | 'not_now') => {
    try {
      const r = await post<SkillSaved>(`/api/suggested/${encodeURIComponent(id)}`, { act, to: act === 'add' ? d.closeTo?.id : undefined })
      if (!r.saved) return setProblems(r.problems)
      location.hash = hrefOf(r.id ? `skills/${r.id}` : 'skills', example)
    } catch (e) {
      setError(said(e))
    }
  }
  return (
    <div className="sk-doc">
      <div className="sk-row sk-head">
        <div>
          <h1>{d.title}</h1>
          <p className="sk-intro">{d.why ? `${d.why} ` : ''}Nothing changes until you choose.</p>
          <div className="sk-acts">
            <Btn kind="primary" onClick={() => void decide('create')}>Create the skill</Btn>
            {d.closeTo && <button type="button" className="pa" onClick={() => void decide('add')}>Add to {d.closeTo.title} instead</button>}
            <button type="button" className="pa" onClick={() => void decide('not_now')}>Not now</button>
          </div>
          {error && <p className="sk-error" role="alert">{error}</p>}
          {problems.length > 0 && (
            <ul className="sk-error" role="alert">
              {problems.map((p) => <li key={p}>{p}</li>)}
            </ul>
          )}
        </div>
        <div />
      </div>
      <div className="sk-body">
        {chunks(d.markdown, d.sections.flatMap((sec) => sec.parts)).map((c, i) =>
          c.part ? (
            <div key={c.part.key} className="sk-row sk-part">
              <Markdown text={c.text} />
              <div className="sk-note">
                <PartState check="notChecked" />
              </div>
            </div>
          ) : (
            <div key={i} className="sk-row">
              <Markdown text={c.text} />
              <div />
            </div>
          ),
        )}
      </div>
    </div>
  )
}
