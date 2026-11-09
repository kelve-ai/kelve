// What the loop's pages add to the editor (ui/WriterEditor.tsx), fetched with
// it, so no page carries CodeMirror before something is written: the
// question page's keys (Tab takes the draft, ↵ ends it, Esc lets it go, and
// the keys drawn at the end of what's written), and on the skills page, the
// place under a part where its one question sits (board PartHintsAsk).

import { type EditorState, type Extension, type Range, StateEffect, StateField } from '@codemirror/state'
import { Decoration, type DecorationSet, EditorView, keymap, ViewPlugin, WidgetType } from '@codemirror/view'

/** A heading as a part's `###` line has it, to find the line again. */
const key = (h: string) => h.trim().replace(/\s+/g, ' ').toLowerCase()

/** The keys, at the end of what's written: ↵ ends it, Esc lets it go. */
class EndKeys extends WidgetType {
  eq() {
    return true
  }
  toDOM() {
    const s = document.createElement('span')
    s.className = 'qp-ks'
    s.setAttribute('aria-hidden', 'true')
    for (const k of ['↵', 'Esc']) {
      const kbd = document.createElement('kbd')
      kbd.textContent = k
      s.append(kbd)
    }
    return s
  }
  ignoreEvent() {
    return true
  }
}

const endKeys = ViewPlugin.fromClass(class {
  decorations: DecorationSet
  constructor(v: EditorView) {
    this.decorations = this.of(v)
  }
  update(u: { view: EditorView; docChanged: boolean }) {
    if (u.docChanged) this.decorations = this.of(u.view)
  }
  of(v: EditorView): DecorationSet {
    const n = v.state.doc.length
    return n ? Decoration.set([Decoration.widget({ widget: new EndKeys(), side: 1 }).range(n)]) : Decoration.none
  }
}, { decorations: (p) => p.decorations })

/** Whether the caret is in a block of code, where ↵ is a new line. */
function inCode(text: string, at: number): boolean {
  return (text.slice(0, at).match(/^\s*(```|~~~)/gm)?.length ?? 0) % 2 === 1
}

/** What the answer's keys read as they're pressed: the latest of each. */
type Latest = { draft: string | null; text: string; taken: boolean; busy: boolean; onEnd: (text: string, taken: boolean) => void; onLetGo: () => void }

/** The question page's keys, asked before the editor's own. */
export function answerKeys(latest: () => Latest, took: () => void): Extension {
  return [endKeys, keymap.of([
    {
      key: 'Tab',
      run: (v) => {
        const { draft, text } = latest()
        if (!draft || text.trim()) return false
        v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: draft }, selection: { anchor: draft.length }, userEvent: 'input' })
        took()
        return true
      },
    },
    {
      key: 'Enter',
      run: (v) => {
        const doc = v.state.doc.toString()
        if (inCode(doc, v.state.selection.main.head)) return false
        const l = latest()
        if (!doc.trim() || l.busy) return true
        l.onEnd(doc, l.taken && doc === l.draft)
        return true
      },
    },
    {
      key: 'Escape',
      run: () => {
        latest().onLetGo()
        return true
      },
    },
  ])]
}

/** The parts with a question under them, by heading, as the editor places them. */
type AskAt = { heading: string; id: number }
const setAsks = StateEffect.define<AskAt[]>()

/** Where a question sits: under its part's last line, between it and the next heading. */
class AskSlot extends WidgetType {
  constructor(readonly id: number) {
    super()
  }
  eq(other: AskSlot) {
    return other.id === this.id
  }
  toDOM() {
    const d = document.createElement('div')
    d.className = 'sk-ask-slot'
    d.contentEditable = 'false'
    d.dataset.ask = String(this.id)
    return d
  }
  ignoreEvent() {
    return true
  }
}

function askDecorations(state: EditorState, asks: AskAt[]): DecorationSet {
  if (!asks.length) return Decoration.none
  const doc = state.doc
  const out: Range<Decoration>[] = []
  let code = false
  let open: { id: number; last: number } | null = null
  const close = () => {
    if (open) out.push(Decoration.widget({ widget: new AskSlot(open.id), block: true, side: 1 }).range(doc.line(open.last).to))
    open = null
  }
  for (let i = 1; i <= doc.lines; i++) {
    const text = doc.line(i).text
    if (/^\s*(```|~~~)/.test(text)) code = !code
    const h = !code && /^(#{1,3})\s+(.*)$/.exec(text)
    if (h) {
      close()
      const a = h[1] === '###' ? asks.find((x) => key(x.heading) === key(h[2])) : undefined
      if (a) open = { id: a.id, last: i }
    } else if (open && text.trim()) open.last = i
  }
  close()
  return Decoration.set(out, true)
}

const askField = StateField.define<{ asks: AskAt[]; deco: DecorationSet }>({
  create: () => ({ asks: [], deco: Decoration.none }),
  update(v, tr) {
    let asks = v.asks
    for (const e of tr.effects) if (e.is(setAsks)) asks = e.value
    if (asks === v.asks && !tr.docChanged) return v
    return { asks, deco: askDecorations(tr.state, asks) }
  },
  provide: (f) => EditorView.decorations.from(f, (v) => v.deco),
})

/** Shows the questions under a skill's parts in its editor, where they sit. */
export function showAsks(view: EditorView, asks: AskAt[]) {
  if (!view.state.field(askField, false)) view.dispatch({ effects: StateEffect.appendConfig.of(askField) })
  view.dispatch({ effects: setAsks.of(asks) })
}
