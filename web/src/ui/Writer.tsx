// What the person writes, straight in the page: markdown, live, on CodeMirror.
// Their words show as they'll read; the marks show only on the line the caret
// is on, and are hidden elsewhere with zero-width decorations, so the text
// itself never changes.

import { type CSSProperties, forwardRef, useEffect, useImperativeHandle, useLayoutEffect, useRef } from 'react'
import { autocompletion, type Completion, type CompletionContext, type CompletionResult, pickedCompletion } from '@codemirror/autocomplete'
import { markdown } from '@codemirror/lang-markdown'
import { Language, LanguageSupport, syntaxTree } from '@codemirror/language'
import { Annotation, type ChangeSet, type ChangeSpec, Compartment, EditorSelection, EditorState, type Extension, Prec, type Range, StateEffect, StateField, type Text } from '@codemirror/state'
import { Decoration, type DecorationSet, EditorView, keymap, placeholder as faintText, ViewPlugin, type ViewUpdate, WidgetType } from '@codemirror/view'
import { colours, grammar, parsed } from '../reader/code'
import '../styles/writer.css'

export type WriterHandle = {
  focus(): void
  insertCode(code: string, lang: string | null, label: string | null): void
  value(): string
  /** The editor itself, for what a page adds to it. */
  view(): EditorView | null
}

export type WriterProps = {
  value: string
  placeholder: string
  label: string
  autoFocus?: boolean
  /** Room while empty, in lines. Once there's text it fits the text. */
  minLines?: number
  onChange: (markdown: string) => void
  /** Cmd+Enter or Ctrl+Enter. */
  onCommit?: () => void
  /** Esc, and leaving it empty. */
  onLeave?: () => void
  onBlur?: () => void
  /** Empty, it closes as it's left, unless this says not to: to select lines to add, say. */
  stays?: () => boolean
  /** What a page adds: it comes first, so its keys are asked first. Given once. */
  extensions?: Extension
}

/** What people call a language after a fence, as kelve names it (`grammar`). */
const NAMES: Record<string, string> = {
  ts: 'typescript', tsx: 'typescript', js: 'javascript', jsx: 'javascript', mjs: 'javascript', cjs: 'javascript',
  py: 'python', rs: 'rust', golang: 'go', md: 'markdown', rb: 'ruby', kt: 'kotlin', sh: 'bash', shell: 'bash', zsh: 'bash',
  yml: 'yaml', toml: 'ini', html: 'xml', svg: 'xml', 'c++': 'cpp', cs: 'csharp', 'c#': 'csharp', docker: 'dockerfile', tf: 'terraform',
}

function codeLanguage(info: string): Language | null {
  const name = info.toLowerCase()
  // A fence can say anything: `constructor` is no language, whatever objects inherit.
  if (name in Object.prototype) return null
  const found = grammar(Object.hasOwn(NAMES, name) ? NAMES[name] : name)
  return found instanceof LanguageSupport ? found.language : found instanceof Language ? found : null
}

/** Android's keyboards compose everything they type, and replaced text is
 * where that goes wrong, so there the marks stay while it's being written. */
const ANDROID = typeof navigator !== 'undefined' && /Android/.test(navigator.userAgent)

const hasCaret = (view: EditorView) => view.root.activeElement === view.contentDOM

/** Undoing by hand: `@codemirror/commands`, which has `history`, isn't one of
 * kelve's dependencies, and a contenteditable's own undo can't follow CodeMirror. */
type Step = { changes: ChangeSet; selection: EditorSelection; at: number; kind: string }
const moved = Annotation.define<'undo' | 'redo' | 'replaced'>()
const history = StateField.define<{ done: Step[]; undone: Step[] }>({
  create: () => ({ done: [], undone: [] }),
  update(h, tr) {
    const how = tr.annotation(moved)
    if (how === 'replaced') return { done: [], undone: [] }
    if (!tr.docChanged) return h
    const kind = tr.isUserEvent('input.type') ? 'type' : tr.isUserEvent('delete') ? 'delete' : ''
    const step = { changes: tr.changes.invert(tr.startState.doc), selection: tr.startState.selection, at: Date.now(), kind }
    if (how === 'undo') return { done: h.done.slice(0, -1), undone: [...h.undone, step] }
    if (how === 'redo') return { done: [...h.done, step], undone: h.undone.slice(0, -1) }
    // A run of typing goes back as one.
    const last = h.done[h.done.length - 1]
    if (last && kind && last.kind === kind && step.at - last.at < 600) {
      return { done: [...h.done.slice(0, -1), { ...step, changes: step.changes.compose(last.changes), selection: last.selection }], undone: [] }
    }
    return { done: [...h.done, step], undone: [] }
  },
})

function travel(view: EditorView, how: 'undo' | 'redo'): boolean {
  const { done, undone } = view.state.field(history)
  const stack = how === 'undo' ? done : undone
  const step = stack[stack.length - 1]
  if (step) view.dispatch({ changes: step.changes, selection: step.selection, annotations: moved.of(how), scrollIntoView: true, userEvent: how })
  return true
}

/** A fenced block's lines: "```tsx FileTree.tsx, line 96" is its fence, language and label. */
function fenceOf(doc: Text, from: number, to: number) {
  const first = doc.lineAt(from)
  const last = doc.lineAt(to)
  const open = /^(`{3,}|~{3,})\s*(\S*)\s*(.*)$/.exec(doc.sliceString(from, first.to))
  return {
    first,
    last,
    closed: last.number > first.number && /^[\s>]*(`{3,}|~{3,})\s*$/.test(last.text),
    mark: open ? open[1] : '```',
    label: open ? open[3] : '',
  }
}

/** The fenced block the position is in, if it is. */
function codeAt(state: EditorState, pos: number) {
  let found: ReturnType<typeof fenceOf> | null = null
  syntaxTree(state).iterate({
    from: pos,
    to: pos,
    enter(n) {
      if (n.name !== 'FencedCode') return
      if (pos > n.from && pos <= n.to) found = fenceOf(state.doc, n.from, n.to)
      return false
    },
  })
  return found as ReturnType<typeof fenceOf> | null
}

/** Hidden marks take up no room. */
const HIDE = Decoration.replace({})
const MARK = Decoration.mark({ class: 'wr-mk' })
const STRONG = Decoration.mark({ class: 'wr-strong' })
const EM = Decoration.mark({ class: 'wr-em' })
const LINK = Decoration.mark({ class: 'wr-link' })
const INLINE_CODE = Decoration.mark({ class: 'wr-ic', attributes: { spellcheck: 'false' } })
const LIST_MARK = Decoration.mark({ class: 'wr-lm' })
const NUMBER_MARK = Decoration.mark({ class: 'wr-lm wr-number' })
const QUOTE_MARK = Decoration.mark({ class: 'wr-qm' })

/** A mark's place, as wide as the mark, so the words don't move as it comes and goes. */
class Stand extends WidgetType {
  constructor(readonly text: string, readonly kind: string) {
    super()
  }
  eq(o: Stand) {
    return o.text === this.text && o.kind === this.kind
  }
  toDOM() {
    const s = document.createElement('span')
    s.className = this.kind
    s.textContent = this.text
    return s
  }
  ignoreEvent() {
    return false
  }
}

type LineLook = { classes: string[]; depth: number; code: boolean }

function build(view: EditorView): DecorationSet {
  const { doc, selection } = view.state
  const caret = hasCaret(view)
  const shown = (from: number, to: number) => {
    if (!caret) return false
    if (ANDROID) return true
    const a = doc.lineAt(from).from
    const b = doc.lineAt(to).to
    return selection.ranges.some(r => r.from <= b && r.to >= a)
  }
  const out: Range<Decoration>[] = []
  const looks = new Map<number, LineLook>()
  const look = (n: number) => {
    let l = looks.get(n)
    if (!l) looks.set(n, (l = { classes: [], depth: 0, code: false }))
    return l
  }
  const hide = (from: number, to: number) => {
    // Plugins can't replace a line break, and a link's title can hold one.
    if (from < to && doc.lineAt(from).number === doc.lineAt(to).number) out.push(HIDE.range(from, to))
  }
  const mark = (deco: Decoration, from: number, to: number) => {
    if (from < to) out.push(deco.range(from, to))
  }
  const syntax = (from: number, to: number) => {
    if (shown(from, to)) mark(MARK, from, to)
    else hide(from, to)
  }
  const withSpace = (to: number) => (doc.sliceString(to, to + 1) === ' ' ? to + 1 : to)
  const eachLine = (from: number, to: number, f: (n: number) => void) => {
    const last = doc.lineAt(to).number
    for (let n = doc.lineAt(from).number; n <= last; n++) f(n)
  }

  syntaxTree(view.state).iterate({
    enter(n) {
      const heading = /^ATXHeading(\d)$/.exec(n.name)
      if (heading) {
        look(doc.lineAt(n.from).number).classes.push(`wr-h${Math.min(Number(heading[1]), 3)}`)
        for (const m of n.node.getChildren('HeaderMark')) syntax(m.from, withSpace(m.to))
        return
      }
      switch (n.name) {
        case 'FencedCode': {
          const { first, last, closed, label } = fenceOf(doc, n.from, n.to)
          const on = shown(first.from, last.to)
          eachLine(n.from, n.to, m => {
            const l = look(m)
            l.code = true
            l.classes.push(m === first.number || (closed && m === last.number) ? 'wr-fence' : 'wr-code')
          })
          const top = look(first.number).classes
          top.push('wr-open')
          if (label) top.push('wr-labelled')
          look(last.number).classes.push(closed || last.number === first.number ? 'wr-close' : 'wr-end')
          if (!on) {
            hide(first.from, first.to - label.length)
            if (closed) hide(last.from, last.to)
          }
          return false
        }
        case 'StrongEmphasis':
          mark(STRONG, n.from, n.to)
          break
        case 'Emphasis':
          mark(EM, n.from, n.to)
          break
        case 'EmphasisMark':
          syntax(n.from, n.to)
          break
        case 'InlineCode': {
          const marks = n.node.getChildren('CodeMark')
          if (marks.length < 2) return false
          const [a, b] = [marks[0], marks[marks.length - 1]]
          syntax(a.from, a.to)
          mark(INLINE_CODE, a.to, b.from)
          syntax(b.from, b.to)
          return false
        }
        case 'Link': {
          // "[term]" alone leads nowhere: it stays as it's written.
          const marks = n.node.getChildren('LinkMark')
          if (marks.length < 2 || !(n.node.getChild('URL') || n.node.getChild('LinkLabel'))) break
          syntax(marks[0].from, marks[0].to)
          mark(LINK, marks[0].to, marks[1].from)
          syntax(marks[1].from, n.to)
          break
        }
        case 'Blockquote':
          eachLine(n.from, n.to, m => look(m).classes.push('wr-quote'))
          break
        case 'QuoteMark': {
          const to = withSpace(n.to)
          if (shown(n.from, to)) mark(QUOTE_MARK, n.from, to)
          else out.push(Decoration.replace({ widget: new Stand(doc.sliceString(n.from, to), 'wr-qm wr-stand') }).range(n.from, to))
          break
        }
        case 'ListItem': {
          let depth = 0
          for (let p: typeof n.node | null = n.node; p; p = p.parent) if (p.name === 'ListItem') depth++
          eachLine(n.from, n.to, m => (look(m).depth = depth))
          break
        }
        case 'ListMark': {
          const line = doc.lineAt(n.from)
          look(line.number).classes.push('wr-li')
          const to = withSpace(n.to)
          const on = shown(n.from, to)
          if (!on && /^\s+$/.test(doc.sliceString(line.from, n.from))) hide(line.from, n.from)
          if (n.node.parent?.parent?.name === 'OrderedList') mark(NUMBER_MARK, n.from, to)
          else if (on) mark(LIST_MARK, n.from, to)
          else out.push(Decoration.replace({ widget: new Stand(doc.sliceString(n.from, to), 'wr-lm wr-stand') }).range(n.from, to))
          break
        }
      }
    },
  })

  for (const [n, l] of looks) {
    const line = doc.line(n)
    if (l.depth && !l.code && !l.classes.includes('wr-li')) {
      l.classes.push('wr-li-more')
      const indent = /^\s+/.exec(line.text)
      if (indent && !shown(line.from, line.to)) hide(line.from, line.from + indent[0].length)
    }
    if (!l.classes.length) continue
    const attributes: Record<string, string> = {}
    if (l.depth && !l.code) attributes.style = `--wr-d:${l.depth}`
    // Code isn't words to be spelled.
    if (l.code) attributes.spellcheck = 'false'
    out.push(Decoration.line({ class: l.classes.join(' '), attributes }).range(line.from))
  }
  return Decoration.set(out, true)
}

/** Time to look again: the pointer's let go, or the keyboard's done composing. */
const settle = StateEffect.define<null>()

const live = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet
    down = false
    gone = false
    constructor(readonly view: EditorView) {
      this.decorations = build(view)
      window.addEventListener('mouseup', this.up)
    }
    up = () => {
      if (!this.down) return
      this.down = false
      this.view.dispatch({ effects: settle.of(null) })
    }
    update(u: ViewUpdate) {
      const again = u.transactions.some(t => t.effects.some(e => e.is(settle)))
      const reparsed = syntaxTree(u.state) !== syntaxTree(u.startState)
      // Nothing around the words moves while they're composed.
      if (u.view.composing) {
        if (u.docChanged) this.decorations = this.decorations.map(u.changes)
        return
      }
      // Nor under the pointer while it's selecting, or it would select something else.
      if (this.down && !u.docChanged && !reparsed && !again) return
      if (u.docChanged || u.selectionSet || u.focusChanged || reparsed || again) this.decorations = build(u.view)
    }
    destroy() {
      this.gone = true
      window.removeEventListener('mouseup', this.up)
    }
  },
  {
    decorations: v => v.decorations,
    eventObservers: {
      mousedown(e) {
        if (e.button === 0) this.down = true
      },
      compositionend() {
        setTimeout(() => {
          if (!this.gone) this.view.dispatch({ effects: settle.of(null) })
        }, 60)
      },
    },
  },
)

/** Where a block goes, on its own lines: the newlines around `from` and `to` are its to replace. */
function room(state: EditorState, from: number, to: number) {
  const { doc } = state
  let a = from
  let b = to
  while (a > 0 && doc.sliceString(a - 1, a) === '\n') a--
  while (b < doc.length && doc.sliceString(b, b + 1) === '\n') b++
  return { from: a, to: b, lead: a > 0 ? '\n\n' : '', more: b < doc.length }
}

/** Enter: a fence typed alone is closed, with the caret inside; code keeps its indent. */
function enterInCode(view: EditorView): boolean {
  const { state } = view
  const at = state.selection.main
  const code = codeAt(state, at.head)
  if (!code) return false
  const line = state.doc.lineAt(at.head)
  if (at.empty && line.number === code.first.number) {
    if (code.closed) return false
    view.dispatch({
      changes: { from: line.to, insert: `\n\n${code.mark}` },
      selection: { anchor: line.to + 1 },
      scrollIntoView: true,
      userEvent: 'input',
    })
    return true
  }
  const indent = /^\s*/.exec(line.text)![0]
  view.dispatch(state.replaceSelection(`\n${indent}`), { scrollIntoView: true, userEvent: 'input' })
  return true
}

function newline(view: EditorView): boolean {
  view.dispatch(view.state.replaceSelection('\n'), { scrollIntoView: true, userEvent: 'input' })
  return true
}

/** A selection, and the line breaks at a caret, go by the editor's own hand, so
 * it never has to read back what the browser did to text it was redrawing. */
function remove(view: EditorView, forward: boolean): boolean {
  const { state } = view
  const at = state.selection.main
  if (!at.empty) {
    view.dispatch(state.replaceSelection(''), { scrollIntoView: true, userEvent: 'delete.selection' })
    return true
  }
  const line = state.doc.lineAt(at.head)
  if (at.head !== (forward ? line.to : line.from) || at.head === (forward ? state.doc.length : 0)) return false
  view.dispatch({
    changes: forward ? { from: at.head, to: at.head + 1 } : { from: at.head - 1, to: at.head },
    scrollIntoView: true,
    userEvent: forward ? 'delete.forward' : 'delete.backward',
  })
  return true
}

/** Tab, in code: two spaces, or a selection's lines moved over. Elsewhere it goes on to the next control. */
function tabInCode(view: EditorView, by: 1 | -1): boolean {
  const { state } = view
  const at = state.selection.main
  if (!codeAt(state, at.head)) return false
  if (at.empty && by > 0) {
    view.dispatch(state.replaceSelection('  '), { userEvent: 'input' })
    return true
  }
  const changes: ChangeSpec[] = []
  const last = state.doc.lineAt(at.to).number
  for (let n = state.doc.lineAt(at.from).number; n <= last; n++) {
    const line = state.doc.line(n)
    if (by > 0) changes.push({ from: line.from, insert: '  ' })
    else changes.push({ from: line.from, to: line.from + /^ {0,2}/.exec(line.text)![0].length })
  }
  view.dispatch({ changes, userEvent: 'input' })
  return true
}

/** What `/` offers, at the start of a line: each takes the line's place, with the caret where you'd write. */
function slashOption(label: string, text: string): Completion {
  return {
    label,
    apply(view, completion, from, to) {
      const line = view.state.doc.lineAt(from)
      const annotations = pickedCompletion.of(completion)
      if (label !== 'Code block') {
        view.dispatch({ changes: { from: line.from, to, insert: text }, selection: { anchor: line.from + text.length }, annotations, userEvent: 'input.complete' })
        return
      }
      const r = room(view.state, line.from, to)
      const end = r.more ? '\n\n' : '\n'
      view.dispatch({
        changes: { from: r.from, to: r.to, insert: r.lead + text + end },
        selection: { anchor: r.from + r.lead.length + text.indexOf('\n') + 1 },
        annotations,
        scrollIntoView: true,
        userEvent: 'input.complete',
      })
    },
  }
}

const SLASH = [slashOption('Code block', '```\n\n```'), slashOption('Heading', '## '), slashOption('List', '- '), slashOption('Quote', '> ')]

function slash(ctx: CompletionContext): CompletionResult | null {
  const line = ctx.state.doc.lineAt(ctx.pos)
  if (ctx.pos === line.from || !/^\/\w*$/.test(line.text) || codeAt(ctx.state, ctx.pos)) return null
  return { from: line.from + 1, options: SLASH, validFor: /^\w*$/ }
}

/** Code in a fence that it can't end, on its own lines, with the caret on a new line after it. */
function insertCode(view: EditorView, code: string, lang: string | null, label: string | null) {
  const { state } = view
  let at = state.selection.main.to
  // Never inside a code block: after it.
  const inside = codeAt(state, at)
  let closing = ''
  if (inside) {
    at = inside.closed ? inside.last.to : state.doc.length
    if (!inside.closed) closing = `\n${inside.mark}`
  }
  const longest = Math.max(2, ...[...code.matchAll(/^\s*(`+)/gm)].map(m => m[1].length))
  const fence = '`'.repeat(longest + 1)
  // Without a language the first word of a label would be taken for one.
  const words = (label ?? '').replace(/[`\n]/g, '').trim()
  const info = [(lang ?? '').replace(/[`\s]/g, '') || (words ? 'text' : ''), words].filter(Boolean).join(' ')
  const block = `${fence}${info}\n${code.replace(/\n$/, '')}\n${fence}`
  const r = room(state, at, at)
  const before = closing + (closing ? '\n\n' : r.lead) + block + '\n\n'
  view.dispatch({
    changes: { from: r.from, to: r.to, insert: before + (r.more ? '\n\n' : '') },
    selection: { anchor: r.from + before.length },
    scrollIntoView: true,
    userEvent: 'input',
  })
}

export const Writer = forwardRef<WriterHandle, WriterProps>(function Writer(props, ref) {
  const host = useRef<HTMLDivElement>(null)
  const view = useRef<EditorView | null>(null)
  const words = useRef(new Compartment())
  // What it's given changes as the page draws; the editor is made once.
  const latest = useRef(props)
  latest.current = props

  const wording = () => [
    faintText(latest.current.placeholder),
    EditorView.contentAttributes.of({ 'aria-label': latest.current.label }),
  ]

  useLayoutEffect(() => {
    // Leaving by Esc has said so already; the blur that follows needn't again.
    let left = false
    const commit = () => {
      latest.current.onCommit?.()
      return true
    }
    const state = parsed(
      EditorState.create({
        doc: latest.current.value,
        selection: EditorSelection.cursor(latest.current.value.length),
        extensions: [
          Prec.highest(latest.current.extensions ?? []),
          autocompletion({ override: [slash], icons: false, interactionDelay: 0, activateOnTypingDelay: 0 }),
          Prec.highest(
            keymap.of([
              { key: 'Enter', run: enterInCode },
              { key: 'Tab', run: v => tabInCode(v, 1) },
              { key: 'Shift-Tab', run: v => tabInCode(v, -1) },
              { key: 'Mod-Enter', run: commit, stopPropagation: true },
              { key: 'Ctrl-Enter', run: commit, stopPropagation: true },
              {
                key: 'Mod-a',
                run(v) {
                  v.dispatch({ selection: { anchor: 0, head: v.state.doc.length }, userEvent: 'select' })
                  return true
                },
              },
              { key: 'Mod-z', run: v => travel(v, 'undo') },
              { key: 'Mod-Shift-z', run: v => travel(v, 'redo') },
              { key: 'Mod-y', run: v => travel(v, 'redo') },
              {
                key: 'Escape',
                stopPropagation: true,
                run(v) {
                  left = true
                  v.contentDOM.blur()
                  latest.current.onLeave?.()
                  return true
                },
              },
            ]),
          ),
          // Its Enter continues lists and quotes; what's left is a plain new line.
          markdown({
            codeLanguages: codeLanguage,
            completeHTMLTags: false,
            pasteURLAsLink: false,
            extensions: { remove: ['HTMLBlock', 'HTMLTag'] },
          }),
          keymap.of([
            { key: 'Enter', run: newline },
            { key: 'Shift-Enter', run: newline },
            { key: 'Backspace', run: v => remove(v, false) },
            { key: 'Delete', run: v => remove(v, true) },
          ]),
          history,
          colours,
          live,
          EditorView.lineWrapping,
          EditorState.tabSize.of(2),
          EditorView.contentAttributes.of({ spellcheck: 'true', autocorrect: 'on', autocapitalize: 'sentences' }),
          words.current.of(wording()),
          EditorView.domEventHandlers({
            focus() {
              left = false
            },
            blur(_, v) {
              latest.current.onBlur?.()
              // A moment later, so a press on something below lands before this closes above it.
              setTimeout(() => {
                if (left || !v.dom.isConnected || hasCaret(v) || v.state.doc.toString().trim() || latest.current.stays?.()) return
                latest.current.onLeave?.()
              }, 120)
            },
            beforeinput(e, v) {
              if (e.inputType === 'insertText' && e.data && !v.composing && !v.state.selection.main.empty) {
                e.preventDefault()
                v.dispatch(v.state.replaceSelection(e.data), { scrollIntoView: true, userEvent: 'input.type' })
                return true
              }
              if (e.inputType !== 'historyUndo' && e.inputType !== 'historyRedo') return
              e.preventDefault()
              return travel(v, e.inputType === 'historyUndo' ? 'undo' : 'redo')
            },
          }),
          EditorView.updateListener.of(u => {
            if (!u.docChanged || u.transactions.some(t => t.annotation(moved) === 'replaced')) return
            latest.current.onChange(u.state.doc.toString())
          }),
        ],
      }),
    )
    const v = new EditorView({ state, parent: host.current! })
    view.current = v
    if (latest.current.autoFocus) v.focus()
    return () => {
      view.current = null
      v.destroy()
    }
  }, [])

  // From outside, it takes the text only when no one's writing in it.
  useEffect(() => {
    const v = view.current
    if (!v || hasCaret(v) || v.state.doc.toString() === props.value) return
    v.dispatch({
      changes: { from: 0, to: v.state.doc.length, insert: props.value },
      selection: EditorSelection.cursor(props.value.length),
      annotations: moved.of('replaced'),
    })
  }, [props.value])

  useEffect(() => {
    view.current?.dispatch({ effects: words.current.reconfigure(wording()) })
  }, [props.placeholder, props.label])

  useImperativeHandle(
    ref,
    () => ({
      focus: () => view.current?.focus(),
      insertCode(code, lang, label) {
        const v = view.current
        if (!v) return
        v.focus()
        insertCode(v, code, lang, label)
      },
      value: () => view.current?.state.doc.toString() ?? latest.current.value,
      view: () => view.current,
    }),
    [],
  )

  return <div className="wr" ref={host} style={{ '--wr-lines': props.minLines ?? 1 } as CSSProperties} />
})
