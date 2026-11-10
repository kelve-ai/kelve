// What the loop's pages add to the editor (ui/WriterEditor.tsx), fetched with
// it, so no page carries CodeMirror before something is written: the
// question page's keys (Tab takes the draft, ↵ ends it, Esc goes home with
// the question kept, and the keys drawn at the end of what's written, with
// Skip beside them, which lets the question go); a `?` line, a question for
// the person's agent, with what it found faint on the line under it (Tab
// takes it, typing writes over it, Esc lets it go); and on the skills page,
// the place under a part where its one question sits (board PartHintsAsk).

import { type EditorState, type Extension, type Range, StateEffect, StateField } from '@codemirror/state'
import { Decoration, type DecorationSet, EditorView, keymap, ViewPlugin, type ViewUpdate, WidgetType } from '@codemirror/view'
import { heldKey, SKIP } from './keys'

/** A heading as a part's `###` line has it, to find the line again. */
const key = (h: string) => h.trim().replace(/\s+/g, ' ').toLowerCase()

// ---------------------------------------------------------------- `?` lines

/** A `?` line's question, when the line is one (core::questions::asked). */
export function askedIn(line: string): string | null {
  const m = /^\s*\?\s*(\S.*)$/.exec(line)
  return m ? m[1].trim() : null
}

/** Whether two questions are the same, however they're spaced or cased. */
export const sameAsk = (a: string, b: string) => a.trim().replace(/\s+/g, ' ').toLowerCase() === b.trim().replace(/\s+/g, ' ').toLowerCase()

/** An answer as it goes into a skill: without its `?` lines, outside code (core::questions::without_asked). */
export function withoutAsked(text: string): string {
  const out: string[] = []
  let fence = false
  for (const line of text.split('\n')) {
    if (/^\s*(```|~~~)/.test(line)) fence = !fence
    if (!fence && askedIn(line) !== null) continue
    if (!line.trim() && (!out.length || !out[out.length - 1].trim())) continue
    out.push(line)
  }
  return out.join('\n').trim()
}

/** Research, as the editor places it: under the `?` line that asks it. */
export type Look = { id: number; question: string; found: string | null }

const setLooks = StateEffect.define<Look[]>()
const tookLook = StateEffect.define<number>()
/** How much taller than its line research is, as drawn: its line makes room for it. */
const sizedLook = StateEffect.define<{ id: number; extra: number }>()

/**
 * Where research shows: the empty line under its `?` line, the caret before
 * it. The page draws what's in it, out of the line's flow, so the caret stays
 * a line high; the line makes room for it underneath.
 */
class LookSlot extends WidgetType {
  constructor(readonly id: number, readonly found: boolean) {
    super()
  }
  eq(other: LookSlot) {
    return other.id === this.id && other.found === this.found
  }
  toDOM() {
    const d = document.createElement('div')
    d.className = 'wr-look'
    d.dataset.look = String(this.id)
    return d
  }
  // The caret before it is as tall as a line, however much it holds.
  coordsAt(dom: HTMLElement) {
    const r = dom.getBoundingClientRect()
    const line = parseFloat(getComputedStyle(dom).lineHeight) || r.height
    return { left: r.left, right: r.left, top: r.top, bottom: r.top + line }
  }
  // A click on it puts the caret on its line.
  ignoreEvent() {
    return false
  }
}

/** A line of research taken with Tab, as it was written: the agent's ink until it's changed. */
const TAKEN_LINE = Decoration.line({ class: 'wr-ag' })

type Looks = { looks: Look[]; taken: number[]; extra: Record<number, number>; deco: DecorationSet }

/** The research on a line: the one its `?` line, just above, asks, while the line is empty. */
function lookOn(state: EditorState, looks: Look[], n: number): Look | null {
  const doc = state.doc
  if (n < 2 || n > doc.lines || doc.line(n).length) return null
  const above = doc.line(n - 1)
  const q = askedIn(above.text)
  if (q === null || inCode(doc.toString(), above.from)) return null
  return [...looks].reverse().find((l) => sameAsk(l.question, q)) ?? null
}

function lookDecorations(state: EditorState, looks: Look[], taken: number[], extra: Record<number, number>): DecorationSet {
  const doc = state.doc
  const out: Range<Decoration>[] = []
  const agents = new Set(taken.flatMap((id) => looks.find((l) => l.id === id)?.found?.split('\n') ?? []).map((l) => l.trim()).filter(Boolean))
  let code = false
  for (let i = 1; i <= doc.lines; i++) {
    const line = doc.line(i)
    if (agents.has(line.text.trim())) out.push(TAKEN_LINE.range(line.from))
    const fence = /^\s*(```|~~~)/.test(line.text)
    if (fence) code = !code
    if (code || fence || askedIn(line.text) === null || i === doc.lines) continue
    const look = lookOn(state, looks, i + 1)
    if (!look) continue
    const at = doc.line(i + 1).from
    out.push(Decoration.line({ class: 'wr-look-line', attributes: { style: `padding-bottom: ${Math.max(0, extra[look.id] ?? 0)}px` } }).range(at))
    out.push(Decoration.widget({ widget: new LookSlot(look.id, !!look.found), side: 1 }).range(at))
  }
  return Decoration.set(out, true)
}

const lookField = StateField.define<Looks>({
  create: () => ({ looks: [], taken: [], extra: {}, deco: Decoration.none }),
  update(v, tr) {
    let { looks, taken, extra } = v
    for (const e of tr.effects) {
      if (e.is(setLooks)) looks = e.value
      if (e.is(tookLook)) taken = [...taken, e.value]
      if (e.is(sizedLook)) extra = { ...extra, [e.value.id]: e.value.extra }
    }
    if (looks === v.looks && taken === v.taken && extra === v.extra && !tr.docChanged) return v
    return { looks, taken, extra, deco: lookDecorations(tr.state, looks, taken, extra) }
  },
  provide: (f) => EditorView.decorations.from(f, (v) => v.deco),
})

/** The research on the caret's line, if it shows there. */
function lookAtCaret(v: EditorView): Look | null {
  const f = v.state.field(lookField, false)
  if (!f) return null
  return lookOn(v.state, f.looks, v.state.doc.lineAt(v.state.selection.main.head).number)
}

/** Shows research under the `?` lines that ask it; `took`, in the example, what was taken with Tab already. */
export function showLooks(view: EditorView, looks: Look[], took: number[] = []) {
  if (!view.state.field(lookField, false)) view.dispatch({ effects: StateEffect.appendConfig.of(lookField) })
  const had = view.state.field(lookField).taken
  view.dispatch({ effects: [setLooks.of(looks), ...took.filter((id) => !had.includes(id)).map((id) => tookLook.of(id))] })
}

/** Research drawn: its line makes room for all of it, as tall as it is. */
export function sizeLooks(view: EditorView) {
  const f = view.state.field(lookField, false)
  if (!f) return
  const effects = []
  for (const el of view.dom.querySelectorAll<HTMLElement>('[data-look]')) {
    const line = el.closest<HTMLElement>('.cm-line')
    if (!line) continue
    const extra = Math.round(el.offsetHeight - (parseFloat(getComputedStyle(line).lineHeight) || 0))
    const id = Number(el.dataset.look)
    if ((f.extra[id] ?? 0) !== Math.max(0, extra)) effects.push(sizedLook.of({ id, extra: Math.max(0, extra) }))
  }
  if (effects.length) view.dispatch({ effects })
}

/** Where research shows in the editor now, by its id: the page draws it there. */
export function lookSlots(view: EditorView): Record<number, HTMLElement> {
  const found: Record<number, HTMLElement> = {}
  for (const el of view.dom.querySelectorAll<HTMLElement>('[data-look]')) found[Number(el.dataset.look)] = el
  return found
}

/** The keys, at the end of what's written: ↵ ends it, and Skip, with its own key, lets the question go. */
class EndKeys extends WidgetType {
  eq() {
    return true
  }
  toDOM() {
    const s = document.createElement('span')
    s.className = 'qp-ks'
    const key = (k: string) => {
      const kbd = document.createElement('kbd')
      kbd.textContent = k
      kbd.setAttribute('aria-hidden', 'true')
      return kbd
    }
    const skip = document.createElement('button')
    skip.type = 'button'
    skip.className = 'qp-skip'
    skip.tabIndex = -1
    skip.append('Skip', key(heldKey('s')))
    // The caret stays where it is: the click only says so.
    skip.addEventListener('mousedown', (e) => e.preventDefault())
    skip.addEventListener('click', () => skip.dispatchEvent(new CustomEvent(SKIP, { bubbles: true })))
    s.append(key('↵'), skip)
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
  update(u: ViewUpdate) {
    if (u.docChanged || u.transactions.some((t) => t.effects.length)) this.decorations = this.of(u.view)
  }
  of(v: EditorView): DecorationSet {
    const n = v.state.doc.length
    // Research under a `?` line at the end has keys of its own.
    const looks = v.state.field(lookField, false)?.looks ?? []
    if (!n || lookOn(v.state, looks, v.state.doc.lines)) return Decoration.none
    return Decoration.set([Decoration.widget({ widget: new EndKeys(), side: 1 }).range(n)])
  }
}, { decorations: (p) => p.decorations })

/** Whether the caret is in a block of code, where ↵ is a new line. */
function inCode(text: string, at: number): boolean {
  return (text.slice(0, at).match(/^\s*(```|~~~)/gm)?.length ?? 0) % 2 === 1
}

/** What the answer's keys read as they're pressed: the latest of each. */
type Latest = {
  draft: string | null
  text: string
  taken: boolean
  busy: boolean
  onEnd: (text: string, taken: boolean) => void
  /** Esc, with no research on the caret's line: the question page goes home, keeping the question; under a part on the skills page, the question goes. */
  onEscape: () => void
  /** A `?` line, asked with ↵; research let go with Esc; and where research shows, as it moves. */
  onAsk?: (question: string) => void
  onForget?: (id: number) => void
  onLooks?: (view: EditorView) => void
}

/** The question page's keys, asked before the editor's own; and its `?` lines. */
export function answerKeys(latest: () => Latest, took: () => void, ends = true): Extension {
  return [ends ? endKeys : [], lookField, EditorView.updateListener.of((u) => {
    if (u.docChanged || u.transactions.some((t) => t.effects.length)) latest().onLooks?.(u.view)
  }), keymap.of([
    {
      key: 'Tab',
      run: (v) => {
        // Research under a `?` line, faint on the caret's line: it's yours to keep or change.
        const look = lookAtCaret(v)
        if (look?.found) {
          const at = v.state.doc.lineAt(v.state.selection.main.head)
          v.dispatch({ changes: { from: at.from, to: at.to, insert: look.found }, selection: { anchor: at.from + look.found.length }, effects: tookLook.of(look.id), scrollIntoView: true, userEvent: 'input' })
          return true
        }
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
        const head = v.state.selection.main.head
        if (inCode(doc, head)) return false
        const l = latest()
        // ↵ on a `?` line asks your agent, and the caret goes to the line under it, where what it finds will be.
        const line = v.state.doc.lineAt(head)
        const q = askedIn(line.text)
        if (q !== null && l.onAsk) {
          l.onAsk(q)
          const next = line.number < v.state.doc.lines ? v.state.doc.line(line.number + 1) : null
          if (next && !next.length) v.dispatch({ selection: { anchor: next.from }, scrollIntoView: true })
          else v.dispatch({ changes: { from: line.to, insert: '\n' }, selection: { anchor: line.to + 1 }, scrollIntoView: true, userEvent: 'input' })
          return true
        }
        // The answer is what's written, without its `?` lines.
        const answer = withoutAsked(doc)
        if (!answer || l.busy) return true
        l.onEnd(answer, l.taken && answer === l.draft)
        return true
      },
    },
    {
      key: 'Escape',
      run: (v) => {
        // Research on the caret's line goes; the question stays.
        const look = lookAtCaret(v)
        const l = latest()
        if (look && l.onForget) {
          l.onForget(look.id)
          return true
        }
        l.onEscape()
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
