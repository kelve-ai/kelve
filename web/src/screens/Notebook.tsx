// What you write on each choice in a debrief (boards OneDown, DebriefMdInk): one
// document for each, straight in the page, in live markdown. On a choice it starts
// with your agent's question, why and ways into a rule, in its ink (choicePage.ts).
// A line starting with ? asks your agent, and what it finds lands under it as text.
// What you teach is what's yours, or the words you select: the rest stays on the
// page, and no job or service ever sees it.

import { useEffect, useMemo, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { type Extension, RangeSetBuilder, StateEffect, StateField } from '@codemirror/state'
import { Decoration, type DecorationSet, EditorView, keymap, ViewPlugin, WidgetType } from '@codemirror/view'
import { agentLines, isAgents, withResearch } from './choicePage'
import type { AskedView, DecisionView, IdeaView, TeachingView } from '../api/types'
import { JobsNow } from '../ui/AsTheyCome'
import { Prose } from '../ui/markdown'
import { Writer, type WriterHandle } from '../ui/Writer'
import '../styles/notebook.css'

export type NotebookActs = {
  ask: (n: number, question: string) => Promise<void>
  forget: (n: number, id: number) => Promise<void>
  explain: (idea: string) => Promise<void>
  know: (idea: string) => Promise<void>
}

/** How a question reads, to tell it from another. */
const asked = (text: string) => text.trim().replace(/\s+/g, ' ').toLowerCase()
const QUESTION = /^\s*\?\s*(\S.*)$/
/** The line that asks about an idea named in the prose. */
export const ideaQuestion = (name: string) => `What’s ${name}?`

/** A choice's document: what's written, then anything asked that isn't written there any more. */
export function firstText(a: DecisionView): string {
  const have = new Set(a.notes.split('\n').flatMap((l) => {
    const m = QUESTION.exec(l)
    return m ? [asked(m[1])] : []
  }))
  const missing = a.questions.filter((q) => !have.has(asked(q.question))).map((q) => `? ${q.question}`)
  return [a.notes.trimEnd(), ...missing].filter(Boolean).join('\n\n')
}

// ---------------------------------------------------------------- in the editor

/** A question, or an idea from the prose, explained under its line. */
export type Asked = AskedView & { idea?: string; explaining?: boolean }
type Known = { asks: Asked[]; taught: string[]; canTeach: boolean; agent: Set<string>; empty: string }
type Calls = {
  ask: (question: string) => void
  forget: (a: Asked) => void
  explain: (idea: string) => void
  know: (idea: string) => void
  start: (words: string) => void
  selected: (s: { text: string; x: number; y: number } | null) => void
}

const know = StateEffect.define<Known>()

/** An answer, in the document but not of it: it's your agent's, and never in your words. */
class Answer extends WidgetType {
  constructor(readonly a: Asked, readonly calls: Calls) {
    super()
  }
  eq(o: Answer) {
    return o.a.id === this.a.id && o.a.state === this.a.state && o.a.markdown === this.a.markdown && o.a.explaining === this.a.explaining
  }
  get estimatedHeight() {
    return this.a.markdown ? 180 : 56
  }
  toDOM() {
    const el = document.createElement('div')
    el.className = 'nb-ans'
    el.setAttribute('contenteditable', 'false')
    const root = createRoot(el)
    root.render(<AnswerBody a={this.a} calls={this.calls} />)
    ;(el as HTMLElement & { unmount?: () => void }).unmount = () => setTimeout(() => root.unmount(), 0)
    return el
  }
  destroy(el: HTMLElement) {
    (el as HTMLElement & { unmount?: () => void }).unmount?.()
  }
  ignoreEvent() {
    return true
  }
}

function AnswerBody({ a, calls }: { a: Asked; calls: Calls }) {
  const [shut, setShut] = useState(false)
  if (a.idea) {
    // What it means, as the debrief said it, until your agent explains it in this code.
    const meaning = (a.markdown ?? '').trim().replace(/^[a-z]/, (c) => c.toUpperCase())
    return (
      <div className="nb-found">
        <p className="nb-from">{a.state === 'ready' ? 'Explained in this code' : 'From the debrief'}</p>
        <Prose text={meaning} />
        {a.explaining && <p className="nb-said"><JobsNow me later="I’ll explain it in this code next time I work." soon="I’ll explain it in this code in a moment: I’m doing kelve’s jobs as they come." /></p>}
        <div className="nb-ans-acts">
          {a.state !== 'ready' && !a.explaining && <button type="button" className="nb-q-a" onClick={() => calls.explain(a.idea ?? '')}>Explain it in this code</button>}
          <button type="button" className="nb-q-a" onClick={() => calls.know(a.idea ?? '')}>I know this</button>
          <button type="button" className="nb-q-a" onClick={() => calls.forget(a)}>Take it away</button>
        </div>
      </div>
    )
  }
  if (a.state === 'failed') {
    return <p className="nb-said">I couldn’t look into this. <button type="button" className="nb-q-a" onClick={() => calls.forget(a)}>Take it away</button>, and ask again.</p>
  }
  if (!a.markdown) {
    return <p className="nb-said"><JobsNow me later="I’ll look into this next time I work." soon="I’ll look into this in a moment: I’m doing kelve’s jobs as they come." /> <button type="button" className="nb-q-a" onClick={() => calls.forget(a)}>Never mind</button></p>
  }
  return (
    <div className="nb-found">
      <p className="nb-from">What I found</p>
      {!shut && <Prose text={a.markdown.replace(/^\s*#{1,6}[^\n]*\n+/, '')} links />}
      <div className="nb-ans-acts">
        {shut ? <button type="button" className="nb-q-a" onClick={() => setShut(false)}>Show what I found</button> : <button type="button" className="nb-q-a" onClick={() => setShut(true)}>Hide this</button>}
        {!shut && a.suggests && <button type="button" className="nb-q-a" onClick={() => calls.start((a.suggests ?? '').replace(/^\s*\*\*It suggests\*\*\s*/, '').replace(/^./, (c) => c.toUpperCase()))}>Start from what I’d do</button>}
        <button type="button" className="nb-q-a" onClick={() => calls.forget(a)}>Take it away</button>
      </div>
    </div>
  )
}

const ASK_LINE = Decoration.line({ class: 'nb-ask' })
const AGENT_LINE = Decoration.line({ class: 'nb-agent' })
const AGENT_FIRST = Decoration.line({ class: 'nb-agent nb-agent-first' })
const HIDE = Decoration.replace({})
const CODE_LINK = /\[([^[\]]+)\]\(([^()\s]+:\d+(?:-\d+)?)\)/g
const TERM_IN = /\[\[([^[\]]+)\]\]/g

/** Where to write, faint, under your agent's words while there's nothing of yours. */
class Faint extends WidgetType {
  constructor(readonly text: string) {
    super()
  }
  eq(o: Faint) {
    return o.text === this.text
  }
  toDOM() {
    const s = document.createElement('span')
    s.className = 'nb-faint'
    // A placeholder, as the editor's own is: nothing to read out.
    s.setAttribute('aria-hidden', 'true')
    s.textContent = this.text
    return s
  }
}

/** A table in the page, drawn as one, until the caret goes into it to change it. */
class Table extends WidgetType {
  constructor(readonly rows: string[][], readonly from: number, readonly agents: boolean) {
    super()
  }
  eq(o: Table) {
    return o.from === this.from && o.agents === this.agents && JSON.stringify(o.rows) === JSON.stringify(this.rows)
  }
  toDOM(view: EditorView) {
    const box = document.createElement('div')
    box.className = this.agents ? 'nb-table nb-agent' : 'nb-table'
    const table = document.createElement('table')
    this.rows.forEach((r, n) => {
      const tr = document.createElement('tr')
      for (const c of r) {
        const td = document.createElement(n ? 'td' : 'th')
        // Bold and code only: what a cell says, never markup.
        for (const part of c.split(/(\*\*[^*]+\*\*|`[^`]+`)/)) {
          if (!part) continue
          const b = /^\*\*(.+)\*\*$/.exec(part)
          const k = /^`(.+)`$/.exec(part)
          const el = b ? document.createElement('b') : k ? document.createElement('code') : null
          if (el) {
            el.textContent = (b ?? k)?.[1] ?? ''
            td.append(el)
          } else td.append(part)
        }
        tr.append(td)
      }
      table.append(tr)
    })
    box.append(table)
    box.addEventListener('mousedown', (e) => {
      e.preventDefault()
      view.dispatch({ selection: { anchor: this.from } })
      view.focus()
    })
    return box
  }
  ignoreEvent() {
    return false
  }
}

const cellsOf = (line: string) => line.trim().replace(/^\|/, '').replace(/\|$/, '').split('|').map((c) => c.trim())

function tablesIn(st: import('@codemirror/state').EditorState, agent: Set<string>): DecorationSet {
  const doc = st.doc
  const set = new RangeSetBuilder<Decoration>()
  const head = st.selection.main.head
  let n = 1
  while (n <= doc.lines) {
    const first = doc.line(n)
    const second = n < doc.lines ? doc.line(n + 1) : null
    if (/^\s*\|.*\|\s*$/.test(first.text) && second && /^\s*\|?\s*:?-{2,}/.test(second.text)) {
      let last = n + 1
      while (last < doc.lines && /^\s*\|.*\|\s*$/.test(doc.line(last + 1).text)) last++
      const end = doc.line(last)
      if (head < first.from || head > end.to) {
        const rows = [first.text, ...Array.from({ length: last - n - 1 }, (_, i) => doc.line(n + 2 + i).text)].map(cellsOf)
        const agents = Array.from({ length: last - n + 1 }, (_, i) => doc.line(n + i).text).every((t) => isAgents(t, agent))
        set.add(first.from, end.to, Decoration.replace({ widget: new Table(rows, first.from, agents), block: true }))
      }
      n = last + 1
    } else n++
  }
  return set.finish()
}
const ASK_MARK = Decoration.mark({ class: 'nb-mark' })
const TAUGHT = Decoration.mark({ class: 'nb-taught' })

/** What's yours to act on: red ?s, each answer under its question, and what you've taught. */
function looks(calls: Calls): Extension {
  const draw = (doc: import('@codemirror/state').Text, k: Known): DecisionSet => {
    const out: Array<{ from: number; to: number; d: Decoration; side: number }> = []
    const byText = new Map<string, Asked>(k.asks.map((a) => [asked(a.question), a]))
    let fence = false
    // Your agent's words: its ink on each line, and its mark once for each run of them.
    let run = false
    let mine = false
    for (let n = 1; n <= doc.lines; n++) {
      const line = doc.line(n)
      if (!line.text.trim()) continue
      const its = !fence && isAgents(line.text, k.agent)
      if (its) out.push({ from: line.from, to: line.from, d: run ? AGENT_LINE : AGENT_FIRST, side: -3 })
      else mine = true
      run = its
      if (/^\s*(`{3,}|~{3,})/.test(line.text)) fence = !fence
    }
    if (k.empty && !mine && k.agent.size) {
      const end = doc.line(doc.lines)
      if (!end.text.trim()) out.push({ from: end.from, to: end.from, d: Decoration.widget({ widget: new Faint(k.empty), side: 1 }), side: 1 })
    }
    fence = false
    for (let n = 1; n <= doc.lines; n++) {
      const line = doc.line(n)
      if (/^\s*(`{3,}|~{3,})/.test(line.text)) fence = !fence
      if (fence) continue
      // A phrase that leads to code is the same link as anywhere on the page: it moves the code beside.
      for (const m of line.text.matchAll(CODE_LINK)) {
        const from = line.from + (m.index ?? 0) + 1
        const r = /^(.+):(\d+)(?:-(\d+))?$/.exec(m[2])
        const key = r ? `${r[1]}:${r[2]}-${r[3] ?? r[2]}` : m[2]
        out.push({ from, to: from + m[1].length, d: Decoration.mark({ class: 'rf nb-rf', attributes: { 'data-ref': key } }), side: 0 })
      }
      // An idea: its name, without the brackets that make it one.
      for (const m of line.text.matchAll(TERM_IN)) {
        const from = line.from + (m.index ?? 0)
        out.push({ from, to: from + 2, d: HIDE, side: 0 })
        out.push({ from: from + 2, to: from + 2 + m[1].length, d: Decoration.mark({ class: 'nb-term', attributes: { 'data-term': m[1] } }), side: 0 })
        out.push({ from: from + 2 + m[1].length, to: from + m[0].length, d: HIDE, side: 0 })
      }
      const m = /^(\s*)\?/.exec(line.text)
      if (m) {
        out.push({ from: line.from, to: line.from, d: ASK_LINE, side: -2 })
        out.push({ from: line.from + m[1].length, to: line.from + m[0].length, d: ASK_MARK, side: 0 })
        const q = QUESTION.exec(line.text)
        const a = q && byText.get(asked(q[1]))
        // What it found is text on the page once it's back: only what's still to come, or failed, says so here.
        if (a && (a.idea || a.state !== 'ready')) out.push({ from: line.to, to: line.to, d: Decoration.widget({ widget: new Answer(a, calls), block: true, side: 1 }), side: 1 })
      }
      for (const words of k.taught) {
        let at = line.text.indexOf(words)
        while (words && at >= 0) {
          out.push({ from: line.from + at, to: line.from + at + words.length, d: TAUGHT, side: 0 })
          at = line.text.indexOf(words, at + words.length)
        }
      }
    }
    out.sort((a, b) => a.from - b.from || a.side - b.side || a.to - b.to)
    const set = new RangeSetBuilder<Decoration>()
    for (const o of out) set.add(o.from, o.to, o.d)
    return set.finish()
  }
  const known = StateField.define<Known>({
    create: () => ({ asks: [], taught: [], canTeach: false, agent: new Set<string>(), empty: '' }),
    update: (k, tr) => tr.effects.reduce((was, e) => (e.is(know) ? e.value : was), k),
  })
  const shown = StateField.define<DecorationSet>({
    create: () => Decoration.none,
    update(d, tr) {
      if (tr.docChanged || tr.effects.some((e) => e.is(know))) return draw(tr.state.doc, tr.state.field(known))
      return d
    },
    provide: (f) => EditorView.decorations.from(f),
  })
  let dragging = false
  const look = (v: EditorView) => {
    const s = v.state.selection.main
    if (s.empty) return calls.selected(null)
    const at = v.coordsAtPos(s.to) ?? v.coordsAtPos(s.from)
    const text = v.state.sliceDoc(s.from, s.to).trim()
    if (at && text) calls.selected({ text, x: at.left, y: at.bottom })
  }
  // Tables, drawn, except the one the caret's in: a block can't come from a plugin, so this is a field.
  const tables = StateField.define<DecorationSet>({
    create: (st) => tablesIn(st, st.field(known).agent),
    update: (d, tr) => (tr.docChanged || tr.selection || tr.effects.some((e) => e.is(know)) ? tablesIn(tr.state, tr.state.field(known).agent) : d),
    provide: (f) => EditorView.decorations.from(f),
  })
  return [
    known,
    shown,
    tables,
    keymap.of([{
      key: 'Enter',
      // Finishing a question asks it; going on writing is all that follows.
      run(v) {
        const s = v.state.selection.main
        const line = v.state.doc.lineAt(s.head)
        const m = QUESTION.exec(line.text)
        if (!s.empty || s.head !== line.to || !m) return false
        const before = v.state.sliceDoc(0, line.from)
        if ((before.match(/^\s*(`{3,}|~{3,})/gm)?.length ?? 0) % 2) return false
        if (!v.state.field(known).asks.some((a) => asked(a.question) === asked(m[1]))) calls.ask(m[1].trim())
        return false
      },
    }]),
    EditorView.domEventHandlers({
      mousedown() {
        dragging = true
      },
    }),
    EditorView.updateListener.of((u) => {
      if (!u.selectionSet) return
      if (u.state.selection.main.empty) return calls.selected(null)
      // Selected from the keyboard, it's there now; with the mouse, once it's let go.
      if (!dragging) requestAnimationFrame(() => look(u.view))
    }),
    ViewPlugin.define((view) => {
      const up = () => {
        if (!dragging) return
        dragging = false
        setTimeout(() => look(view), 0)
      }
      window.addEventListener('mouseup', up)
      return { destroy: () => window.removeEventListener('mouseup', up) }
    }),
  ]
}
type DecisionSet = DecorationSet

// ---------------------------------------------------------------- what you write on a choice

/** The page under a question: live markdown, and, on a choice, its questions and answers. */
export function NotePage({ a, ask, placed, title, value, placeholder, acts, handle, autoFocus, onChange, onCommit, onLeave, onTerm, ideas }: {
  /** The choice it's on: with none, there's nothing to ask, and a ? is only words. */
  a: DecisionView | null
  /** On a choice: its question, the page's heading as your agent wrote it. */
  ask?: string
  /** The research put in the page already, by id: never put in again. */
  placed?: Set<number>
  /** An idea's name on the page, pressed. */
  onTerm?: (name: string) => void
  title: string
  value: string
  placeholder: string
  acts: NotebookActs
  handle: { current: WriterHandle | null }
  autoFocus: boolean
  onChange: (text: string) => void
  onCommit: () => void
  onLeave: () => void
  /** The ideas this work rests on: explained under the lines that ask about them. */
  ideas: IdeaView[]
}) {
  const t: TeachingView | null = a?.teaching ?? null
  const viewOf = () => handle.current?.view() ?? null
  const calls = useRef<Calls>({
    ask: () => {},
    forget: () => {},
    explain: () => {},
    know: () => {},
    start: () => {},
    selected: () => {},
  })
  calls.current.ask = (q) => {
    if (a) void acts.ask(a.n, q).catch(() => {})
  }
  calls.current.forget = (q) => {
    // What they wrote stays, but the question's own line goes with it.
    const v = viewOf()
    if (v) {
      for (let n = 1; n <= v.state.doc.lines; n++) {
        const line = v.state.doc.line(n)
        const m = QUESTION.exec(line.text)
        if (m && asked(m[1]) === asked(q.question)) {
          const to = Math.min(v.state.doc.length, line.to + (v.state.sliceDoc(line.to, line.to + 2) === '\n\n' ? 2 : 1))
          v.dispatch({ changes: { from: line.from, to }, userEvent: 'delete' })
          break
        }
      }
    }
    if (!q.idea && a) void acts.forget(a.n, q.id).catch(() => {})
  }
  // Asked from an answer, the page has focus again: ⌘↵ goes on from there.
  calls.current.explain = (idea) => {
    void acts.explain(idea).catch(() => {})
    viewOf()?.focus()
  }
  calls.current.know = (idea) => {
    void acts.know(idea).catch(() => {})
    viewOf()?.focus()
  }
  calls.current.start = (words) => {
    const v = viewOf()
    if (!v) return
    const end = v.state.doc.length
    const lead = end ? '\n\n' : ''
    v.dispatch({ changes: { from: end, insert: lead + words }, selection: { anchor: end + lead.length + words.length }, scrollIntoView: true, userEvent: 'input' })
    v.focus()
  }
  const leaving = useRef(onLeave)
  leaving.current = onLeave
  // What's known as the editor arrives: it's fetched after the page, so what
  // was dispatched before it existed is given again.
  const knownNow = useRef<Known>({ asks: [], taught: [], canTeach: false, agent: new Set(), empty: '' })
  const placing = useRef<(v: EditorView) => void>(() => {})
  const extensions = useMemo(() => [
    // Esc always does what it says, unless it's closing a menu you can see.
    keymap.of([{
      key: 'Escape',
      stopPropagation: true,
      run(v) {
        if (v.dom.querySelector('.cm-tooltip-autocomplete')) return false
        leaving.current()
        return true
      },
    }]),
    a ? looks({
      ask: (q) => calls.current.ask(q),
      forget: (q) => calls.current.forget(q),
      explain: (i) => calls.current.explain(i),
      know: (i) => calls.current.know(i),
      start: (w) => calls.current.start(w),
      selected: () => {},
    }) : [],
    a ? ViewPlugin.define((view) => {
      void Promise.resolve().then(() => {
        placing.current(view)
        view.dispatch({ effects: know.of(knownNow.current) })
      })
      return {}
    }) : [],
    // One editor for one choice: it's made again for the next.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  ], [])
  const taught = useMemo(() => (t?.taught ? t.words.split(/\n+/).map((w) => w.trim()).filter(Boolean) : []), [t?.taught, t?.words])
  const known = useMemo<Asked[]>(() => [
    ...(a?.questions ?? []),
    ...ideas.map((i, at) => ({
      id: -1 - at,
      question: ideaQuestion(i.name),
      idea: i.name,
      state: i.explanation?.state ?? ('asked' as const),
      explaining: !!i.explanation && i.explanation.state !== 'ready' && i.explanation.state !== 'failed',
      markdown: (i.explanation?.state === 'ready' && i.explanation.markdown) || i.what,
      suggests: null,
      placed: false,
    })),
  ], [a?.questions, ideas])
  const agent = useMemo(() => (a && ask != null ? agentLines(a, ask) : new Set<string>()), [a, ask])
  // What your agent found goes under its question once, as the page opens or as it comes back.
  placing.current = (v: EditorView) => {
    if (!a || ask == null || !placed) return
    const was = v.state.doc.toString()
    const next = withResearch(was, a, placed)
    next.placed.forEach((id) => placed.add(id))
    if (next.text !== was) v.dispatch({ changes: { from: 0, to: was.length, insert: next.text }, userEvent: 'input.research' })
  }
  useEffect(() => {
    knownNow.current = { asks: known, taught, canTeach: true, agent, empty: ask != null ? placeholder : '' }
    const v = viewOf()
    if (!a || !v) return
    placing.current(v)
    v.dispatch({ effects: know.of(knownNow.current) })
    // What's known changes as answers come; the editor is the same one.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [known, taught, agent])
  const term = useRef(onTerm)
  term.current = onTerm
  return (
    <div
      className={`nb-page${ask != null ? ' nb-choice' : ''}`}
      onMouseDown={(e) => {
        const t = (e.target as Element).closest?.('[data-term]')
        if (t && term.current) {
          e.preventDefault()
          term.current(t.getAttribute('data-term') ?? '')
        }
      }}
    >
      <Writer
        ref={handle}
        value={value}
        placeholder={ask != null ? '' : placeholder}
        label={`Your notes on ${title}`}
        autoFocus={autoFocus}
        minLines={5}
        stays={() => true}
        extensions={extensions}
        onCommit={onCommit}
        onChange={onChange}
      />
    </div>
  )
}
