// What you write on each choice in a debrief (board OneDown): one document for
// each, straight in the page, in live markdown. A line starting with ? asks your
// agent, and the answer lands under it. What you teach is all of it, or the words
// you select: the rest stays yours, and no job or service ever sees it.

import { useEffect, useMemo, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { type Extension, RangeSetBuilder, StateEffect, StateField } from '@codemirror/state'
import { Decoration, type DecorationSet, EditorView, keymap, ViewPlugin, WidgetType } from '@codemirror/view'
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
type Known = { asks: Asked[]; taught: string[]; canTeach: boolean }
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
const ASK_MARK = Decoration.mark({ class: 'nb-mark' })
const TAUGHT = Decoration.mark({ class: 'nb-taught' })

/** What's yours to act on: red ?s, each answer under its question, and what you've taught. */
function looks(calls: Calls): Extension {
  const draw = (doc: import('@codemirror/state').Text, k: Known): DecisionSet => {
    const out: Array<{ from: number; to: number; d: Decoration; side: number }> = []
    const byText = new Map<string, Asked>(k.asks.map((a) => [asked(a.question), a]))
    let fence = false
    for (let n = 1; n <= doc.lines; n++) {
      const line = doc.line(n)
      if (/^\s*(`{3,}|~{3,})/.test(line.text)) fence = !fence
      if (fence) continue
      const m = /^(\s*)\?/.exec(line.text)
      if (m) {
        out.push({ from: line.from, to: line.from, d: ASK_LINE, side: -2 })
        out.push({ from: line.from + m[1].length, to: line.from + m[0].length, d: ASK_MARK, side: 0 })
        const q = QUESTION.exec(line.text)
        const a = q && byText.get(asked(q[1]))
        if (a) out.push({ from: line.to, to: line.to, d: Decoration.widget({ widget: new Answer(a, calls), block: true, side: 1 }), side: 1 })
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
    create: () => ({ asks: [], taught: [], canTeach: false }),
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
  return [
    known,
    shown,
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
export function NotePage({ a, title, value, placeholder, acts, handle, autoFocus, onChange, onCommit, onLeave, ideas }: {
  /** The choice it's on: with none, there's nothing to ask, and a ? is only words. */
  a: DecisionView | null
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
  const knownNow = useRef<Known>({ asks: [], taught: [], canTeach: false })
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
      void Promise.resolve().then(() => view.dispatch({ effects: know.of(knownNow.current) }))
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
    })),
  ], [a?.questions, ideas])
  useEffect(() => {
    knownNow.current = { asks: known, taught, canTeach: true }
    if (a) viewOf()?.dispatch({ effects: know.of(knownNow.current) })
    // What's known changes as answers come; the editor is the same one.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [known, taught])
  return (
    <div className="nb-page">
      <Writer
        ref={handle}
        value={value}
        placeholder={placeholder}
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
