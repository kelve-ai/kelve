// The editor: a small code editor for one file, in the page's own colours.
//
// It's a plain textarea, its letters see-through, over a layer that draws
// the same text coloured, a line to a row, with the line numbers and the
// run's marks in a gutter. So the caret, selection, paste, undo and
// whatever the person's keyboard does are the browser's own, and nothing
// here moves the caret by itself. Every change the editor makes for the
// person (an indent, an offer taken, a name put in from the legend, a block
// offered, a lesson's lines) is made as typing is, so undo takes it back.
//
// The gutter marks the lines changed from the file the task opened with, a
// square before the line's number, and can light the lines a learnt line
// came from. A note can stand faint at the end of a line: the first of each
// part kelve kept.
//
// What it offers, as a code editor does, faint and never in the way:
//
//   the rest of a word, or a whole next line, after the caret (`suggest`),
//   but only once the person has stopped for a moment: nothing appears
//   while they type. Tab takes it while it's showing, and typing lets it
//   go; with nothing showing, tab is only ever an indent;
//
//   a block, put into the file where something happened (`offer`): its
//   first line and its steps are really there, faint, with the steps
//   selected, so tab keeps it as it is and typing writes over the steps.
//   Escape takes it out again. Escape at any other time leaves the editor.

import { type Lexed } from './lex'

/** Four spaces: a step in a block. */
export const TAB = '    '

/** How long a pause is before something's offered: in a word, and on an empty line. */
export const PAUSE = { word: 700, line: 2000 } as const

/** The attributes that keep every helper of the browser's, and every password manager, away from the file. */
export const QUIET = {
  autoComplete: 'off',
  autoCorrect: 'off',
  autoCapitalize: 'off',
  spellCheck: false,
  'data-1p-ignore': '',
  'data-lpignore': 'true',
  'data-bwignore': '',
  'data-form-type': 'other',
  'data-gramm': 'false',
} as const

/** The run's marks in the gutter: lines that ran, the line it's on, the line it stopped on. */
export type Marks = { ran: Set<number>; at: number | null; stop: number | null }

/** The lines changed from the file the task opened with (from 0), and a note at the end of the first line of each part kelve kept. */
export type Parts = { lines: Set<number>; heads: Set<number>; note: string }

/** Where the caret is: its line and column, from 0, and the selection. */
export type Caret = { n: number; col: number; pos: number; end: number }

/** What became of an offered block: kept as it was, written over, taken out, or gone with an edit around it. */
export type Ghost = 'kept' | 'typed' | 'dropped' | 'gone'

export type EditorOptions = {
  value: string
  label: string
  /** The fewest rows it stands. */
  rows: number
  /** Each line's pieces, coloured. */
  lex: (text: string) => Lexed[]
  /** What to offer after the caret, at the end of line `n`, where `before` is the line up to the caret. */
  suggest?: (text: string, n: number, before: string) => Promise<string>
  /** How long to wait before offering: a short pause in a word, a long one on an empty line, none at all in a file with nothing written. */
  pause?: (text: string, emptyLine: boolean) => number
  /** Offer even without the caret in the file: a file with nothing written in it shows what a first line looks like. */
  eager?: (text: string) => boolean
  change?: (text: string) => void
  run?: () => void
  ghost?: (what: Ghost) => void
  where?: (c: Caret) => void
  /** One line, with no gutter: return gives it, and never makes a new line (instead, in the log). */
  enter?: () => void
}

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c] ?? c)

/** The class a piece of a line is coloured by. */
export function tokenClass(t: Lexed['tokens'][number]): string {
  switch (t.kind) {
    case 'verb':
      return `t-v t-v-${t.verb}${t.inferred ? ' t-inf' : ''}`
    case 'file':
      return t.known ? 't-file' : 't-nofile'
    case 'person':
      return t.known ? 't-who' : 't-nowho'
    case 'keyword':
      return 't-kw'
    case 'condition':
      return 't-cond'
    case 'said':
      return 't-said'
    case 'quote':
      return 't-str'
    case 'thought':
      return 't-th'
    case 'stage':
      return 't-stage'
    case 'key':
      return 't-key'
    case 'comment':
      return 't-cm'
    case 'reason':
      return 't-why'
    case 'punctuation':
      return 't-punc'
    default:
      return ''
  }
}

/** A line, coloured, as HTML: every letter escaped. */
export function lineHTML(raw: string, line: Lexed): string {
  return line.tokens
    .map((t) => {
      const c = tokenClass(t)
      const text = esc(raw.slice(t.start, t.end))
      return c ? `<span class="${c}">${text}</span>` : text
    })
    .join('')
}

const touch = () => typeof matchMedia === 'function' && matchMedia('(hover: none)').matches

/** Where each line starts. */
function startsOf(v: string): number[] {
  const s = [0]
  for (let i = 0; i < v.length; i++) if (v[i] === '\n') s.push(i + 1)
  return s
}

function lineAt(pos: number, s: number[]): number {
  let n = 0
  while (n + 1 < s.length && s[n + 1] <= pos) n++
  return n
}

const indentOf = (line: string) => /^[ \t]*/.exec(line)?.[0] ?? ''

/** A block's first line, up to the caret: return opens it. */
const OPENS = /^\s*(when|before|after|if|otherwise|else|unless|plan)\b.*:\s*(#.*)?$/

/** An offered block: where it is, and what it is. */
type Offered = { a: number; b: number; start: number; bodyStart: number; end: number; text: string; head: number }

export class Editor {
  readonly el: HTMLDivElement
  readonly ta: HTMLTextAreaElement
  private readonly hl: HTMLDivElement
  private o: EditorOptions
  private marks: Marks = { ran: new Set(), at: null, stop: null }
  private partsNow: Parts = { lines: new Set(), heads: new Set(), note: '' }
  /** Lines lit, from 0: those a line the agent learnt came from, while it's pointed at. */
  private litNow = new Set<number>()
  private G: Offered | null = null
  private sug = ''
  private sugN = -1
  /** Changes the editor is making itself, which aren't the person's. */
  private mine = 0
  private focused = false
  private rev = 0
  private seen = ''
  private wait = 0
  private lastN = -1
  private drawn: string | null = null
  private readonly onSel = () => {
    if (document.activeElement !== this.ta && !this.focused) return
    this.moved()
    this.refresh(false)
  }

  constructor(host: HTMLElement, o: EditorOptions) {
    this.o = o
    this.el = document.createElement('div')
    this.el.className = o.enter ? 'ed one' : 'ed'
    this.el.style.setProperty('--rows', String(o.rows))
    this.hl = document.createElement('div')
    this.hl.className = 'ed-hl'
    this.hl.setAttribute('aria-hidden', 'true')
    this.ta = document.createElement('textarea')
    this.ta.className = 'ed-ta'
    this.ta.rows = 1
    this.ta.wrap = 'soft'
    this.ta.setAttribute('aria-label', o.label)
    for (const [k, v] of Object.entries(QUIET)) this.ta.setAttribute(k.toLowerCase(), String(v))
    this.ta.value = o.value
    this.el.append(this.hl, this.ta)
    host.replaceChildren(this.el)
    this.ta.addEventListener('keydown', (e) => this.key(e))
    this.ta.addEventListener('input', () => this.input())
    document.addEventListener('selectionchange', this.onSel)
    for (const ev of ['select', 'keyup', 'pointerup']) this.ta.addEventListener(ev, this.onSel)
    this.ta.addEventListener('focus', () => {
      this.focused = true
      this.el.classList.add('on')
      this.refresh(true)
    })
    this.ta.addEventListener('blur', () => {
      this.focused = false
      this.el.classList.remove('on')
      this.refresh(true)
    })
    // The textarea never scrolls itself: it's as tall as what's in it, and the pane it's in scrolls.
    this.ta.addEventListener('scroll', () => {
      this.ta.scrollTop = 0
      this.ta.scrollLeft = 0
    })
    this.refresh(true)
  }

  /** New options: what it's told as the page changes. */
  set options(o: EditorOptions) {
    this.o = o
  }

  get value(): string {
    return this.ta.value
  }

  caret(): Caret {
    const s = startsOf(this.ta.value)
    const n = lineAt(this.ta.selectionStart, s)
    return { n, col: this.ta.selectionStart - s[n], pos: this.ta.selectionStart, end: this.ta.selectionEnd }
  }

  /** The block offered, if one is. */
  offered(): boolean {
    return !!this.G
  }

  // ---------------------------------------------------------------- drawing

  private draw() {
    const v = this.ta.value
    const lines = v.split('\n')
    const lexed = this.o.lex(v)
    const s = startsOf(v)
    const c = this.caret()
    const onLine = this.focused && c.pos === c.end ? c.n : -1
    const G = this.G
    const kc = touch() ? '' : '<kbd class="kc">tab</kbd>'
    this.hl.innerHTML = lines
      .map((raw, n) => {
        const a = s[n]
        const b = a + raw.length
        const gh = !!G && b >= G.start && a < G.end
        const m = this.marks
        const p = this.partsNow
        const cls = `el${m.ran.has(n) ? ' ran' : ''}${m.at === n ? ' at' : ''}${m.stop === n ? ' stop' : ''}${p.lines.has(n) ? ' part' : ''}${this.litNow.has(n) ? ' came' : ''}${gh ? ' gh' : ''}${n === onLine ? ' cur' : ''}`
        const tail = n === this.sugN && this.sug ? `<span class="ga"><span class="gs">${esc(this.sug)}${kc}</span></span>` : ''
        const hint = G && G.head === n && kc ? `<span class="ga"><span class="gs tip">${kc}</span></span>` : ''
        const note = !tail && !hint && p.note && p.heads.has(n) ? `<span class="ga"><span class="pn">${esc(p.note)}</span></span>` : ''
        return `<div class="${cls}"><span class="no">${n + 1}</span><i class="mk"></i><i class="pk"></i><span class="tx">${lineHTML(raw, lexed[n])}${tail}${hint}${note}</span></div>`
      })
      .join('')
    // A whole line offered on an empty last line may run on to the next row; anywhere else it's cut at the edge.
    const gs = this.hl.querySelector<HTMLElement>('.gs:not(.tip)')
    if (gs && !lines[this.sugN].trim() && lines.slice(this.sugN + 1).every((l) => !l.trim())) {
      const row = gs.closest<HTMLElement>('.tx')
      gs.classList.add('wrap')
      if (row) gs.style.width = `${Math.max(120, row.clientWidth - (gs.parentElement?.offsetLeft ?? 0))}px`
    }
    this.el.classList.toggle('ghosting', !!G)
    this.el.classList.toggle('empty', !v.trim())
    this.drawn = v
  }

  // ---------------------------------------------------------------- what's offered, after a pause

  /** What's showing waits for the caret and the text to stand still; this says whether they have. */
  private stateKey(): string {
    const on = this.focused || !!this.o.eager?.(this.ta.value)
    return `${this.rev}:${this.ta.selectionStart}:${this.ta.selectionEnd}:${on}:${!!this.G}`
  }

  private eligible(): boolean {
    const c = this.caret()
    const v = this.ta.value
    const eol = v.indexOf('\n', c.pos)
    const end = eol < 0 ? v.length : eol
    const on = this.focused || !!this.o.eager?.(v)
    return !!this.o.suggest && !this.G && on && c.pos === c.end && c.pos === end
  }

  private async offerNow() {
    this.wait = 0
    if (!this.el.isConnected || !this.eligible() || !this.o.suggest) return
    const asked = this.stateKey()
    const v = this.ta.value
    const c = this.caret()
    const s = startsOf(v)
    let next = ''
    try {
      next = await this.o.suggest(v, c.n, v.slice(s[c.n], c.pos))
    } catch {
      return
    }
    // Anything moved while it was asked: what came back is for somewhere else.
    if (!next || asked !== this.stateKey() || !this.el.isConnected) return
    this.sug = next
    this.sugN = c.n
    this.draw()
  }

  /** Whatever's showing goes the moment anything moves, and the wait starts again. Says whether something went. */
  private suggest(): boolean {
    const key = this.stateKey()
    if (key === this.seen) return false
    this.seen = key
    window.clearTimeout(this.wait)
    this.wait = 0
    const had = !!this.sug
    this.sug = ''
    this.sugN = -1
    if (this.eligible()) {
      const v = this.ta.value
      const c = this.caret()
      const s = startsOf(v)
      const empty = !v.slice(s[c.n], c.pos).trim()
      const ms = this.o.pause ? this.o.pause(v, empty) : empty ? PAUSE.line : PAUSE.word
      this.wait = window.setTimeout(() => void this.offerNow(), ms)
    }
    return had
  }

  /** A line kept wholly in view in the pane the editor scrolls in, if it has one. */
  reveal(n: number) {
    const row = this.hl.children[n] as HTMLElement | undefined
    let p: HTMLElement | null = this.el.parentElement
    while (p && p !== document.body && !(/(auto|scroll)/.test(getComputedStyle(p).overflowY) && p.scrollHeight > p.clientHeight + 1)) p = p.parentElement
    if (!row || !p || p === document.body) return
    const r = row.getBoundingClientRect()
    const b = p.getBoundingClientRect()
    if (r.top < b.top + 6) p.scrollTop -= b.top + 6 - r.top
    else if (r.bottom > b.bottom - 10) p.scrollTop += r.bottom - (b.bottom - 10)
  }

  private refresh(force: boolean) {
    const went = this.suggest()
    if (force || went || this.drawn !== this.ta.value) this.draw()
    else {
      const c = this.caret()
      const on = this.focused && c.pos === c.end ? c.n : -1
      this.hl.querySelectorAll('.el.cur').forEach((x) => x.classList.remove('cur'))
      this.hl.children[on]?.classList.add('cur')
    }
    const c = this.caret()
    if (this.focused && (force || c.n !== this.lastN) && c.pos === c.end) this.reveal(c.n)
    this.lastN = c.n
    this.o.where?.(c)
  }

  // ---------------------------------------------------------------- changes, made as typing is

  private put(text: string, a = this.ta.selectionStart, b = this.ta.selectionEnd) {
    this.mine++
    this.rev++
    this.ta.focus({ preventScroll: true })
    this.ta.setSelectionRange(a, b)
    let ok = false
    try {
      ok = text === '' ? a === b || document.execCommand('delete') : document.execCommand('insertText', false, text)
    } catch {
      ok = false
    }
    if (!ok || (text && this.ta.value.slice(a, a + text.length) !== text)) this.ta.setRangeText(text, a, b, 'end')
    this.mine--
  }

  private select(a: number, b = a) {
    this.mine++
    this.ta.setSelectionRange(a, b)
    this.mine--
  }

  private changed() {
    this.o.change?.(this.ta.value)
  }

  /** Puts text in where the caret is, as typing: what a button does for the person. */
  type(text: string) {
    this.put(text)
    this.changed()
    this.refresh(true)
  }

  // ---------------------------------------------------------------- a block, offered

  private endGhost(what: Ghost) {
    if (!this.G) return
    this.G = null
    this.el.classList.remove('ghosting')
    this.o.ghost?.(what)
  }

  /** Takes the offered block out, and the file is as it was. */
  drop() {
    const g = this.G
    if (!g) return
    const c = this.caret()
    const len = g.b - g.a
    this.G = null
    this.put('', g.a, g.b)
    this.select(c.pos >= g.b ? c.pos - len : Math.min(c.pos, g.a))
    this.o.ghost?.('dropped')
    this.changed()
    this.refresh(true)
  }

  /** Keeps the offered block as it is, the caret at its end. */
  keep() {
    const g = this.G
    if (!g) return
    this.select(g.end)
    this.endGhost('kept')
    this.changed()
    this.refresh(true)
  }

  /** Offers a block under line `after` (from 0): really in the file, faint, its steps selected. */
  offer(after: number, head: string, body: string[]) {
    if (this.G) this.drop()
    const v = this.ta.value
    const lines = v.split('\n')
    const s = startsOf(v)
    after = Math.max(0, Math.min(lines.length - 1, after))
    const at = s[after] + lines[after].length
    const next = lines[after + 1]
    const text = `${head}\n${body.map((l) => TAB + l).join('\n')}`
    const pre = lines[after].trim() ? '\n\n' : '\n'
    const post = next != null && next.trim() ? '\n' : ''
    this.put(pre + text + post, at, at)
    const start = at + pre.length
    const end = start + text.length
    const bodyStart = start + head.length + 1 + TAB.length
    this.G = { a: at, b: end + post.length, start, bodyStart, end, text, head: lineAt(start, startsOf(this.ta.value)) }
    this.select(bodyStart, end)
    this.changed()
    this.refresh(true)
    this.hl.children[this.G.head]?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
  }

  /** The selection moved, and not by the editor's own hand. */
  private moved() {
    const G = this.G
    if (this.mine || !G) return
    const a = this.ta.selectionStart
    const b = this.ta.selectionEnd
    if (a === G.bodyStart && b === G.end) return
    if (this.ta.value.slice(G.start, G.end) !== G.text) return this.endGhost('typed')
    if (a >= G.start && b <= G.end) return this.endGhost('kept')
    this.drop()
  }

  // ---------------------------------------------------------------- the keys

  private eachLine(fn: (l: string) => string) {
    const v = this.ta.value
    const s = startsOf(v)
    const selA = this.ta.selectionStart
    const selB = this.ta.selectionEnd
    const a = lineAt(selA, s)
    const b = lineAt(Math.max(selA, selB - (selB > selA ? 1 : 0)), s)
    const from = s[a]
    const to = s[b + 1] != null ? s[b + 1] - 1 : v.length
    const old = v.slice(from, to).split('\n')
    const next = old.map(fn)
    const d0 = next[0].length - old[0].length
    const dAll = next.join('\n').length - old.join('\n').length
    this.put(next.join('\n'), from, to)
    this.select(Math.max(from, selA + d0), Math.max(from, selB + dAll))
  }

  private done() {
    this.changed()
    this.refresh(true)
  }

  private key(e: KeyboardEvent) {
    if (e.isComposing) return
    const c = this.caret()
    const v = this.ta.value
    const s = startsOf(v)
    const line = v.slice(s[c.n], s[c.n + 1] != null ? s[c.n + 1] - 1 : v.length)
    const sel = c.pos !== c.end
    if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
      e.preventDefault()
      this.o.run?.()
      return
    }
    if ((e.metaKey || e.ctrlKey) && e.key === '/') {
      e.preventDefault()
      const all = v
        .slice(s[lineAt(c.pos, s)], c.end)
        .split('\n')
        .filter((l) => l.trim())
        .every((l) => l.trim().startsWith('#'))
      this.eachLine((l) => (!l.trim() ? l : all ? l.replace(/^(\s*)# ?/, '$1') : l.replace(/^(\s*)/, '$1# ')))
      return this.done()
    }
    if (e.metaKey || e.ctrlKey || e.altKey) return
    if (this.G) {
      if (e.key === 'Tab' || e.key === 'Enter') {
        e.preventDefault()
        this.keep()
      } else if (e.key === 'Escape') {
        e.preventDefault()
        e.stopPropagation()
        this.drop()
      }
      return
    }
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      this.ta.blur()
      return
    }
    if (e.key === 'Enter' && this.o.enter) {
      e.preventDefault()
      this.o.enter()
      return
    }
    if (e.key === 'Tab') {
      e.preventDefault()
      if (e.shiftKey) {
        this.eachLine((l) => l.replace(/^( {1,4}|\t)/, ''))
        return this.done()
      }
      if (this.sug && !sel) {
        this.put(this.sug)
        return this.done()
      }
      if (sel && v.slice(c.pos, c.end).includes('\n')) {
        this.eachLine((l) => (l.trim() ? TAB + l : l))
        return this.done()
      }
      this.put(' '.repeat(4 - (c.col % 4)))
      return this.done()
    }
    if (e.key === 'ArrowRight' && this.sug && !sel && !e.shiftKey) {
      e.preventDefault()
      this.put(this.sug)
      return this.done()
    }
    if (e.key === 'Enter') {
      e.preventDefault()
      const ind = indentOf(line)
      // Return on an empty, indented line steps back out of the block.
      if (!sel && !line.trim() && ind.length >= 4 && c.col === line.length) {
        this.put('', c.pos - Math.min(4, ind.length), c.pos)
        return this.done()
      }
      this.put(`\n${ind}${OPENS.test(line.slice(0, c.col)) ? TAB : ''}`)
      return this.done()
    }
    if (e.key === 'Backspace' && !sel && c.col > 0 && !line.slice(0, c.col).trim()) {
      const k = c.col % 4 || 4
      if (k > 1 && line.slice(c.col - k, c.col) === ' '.repeat(k)) {
        e.preventDefault()
        this.put('', c.pos - k, c.pos)
        return this.done()
      }
    }
  }

  private input() {
    this.rev++
    if (this.mine) return
    // One line: what's pasted in on several is put on one.
    if (this.o.enter && this.ta.value.includes('\n')) {
      const at = this.ta.selectionStart
      this.ta.value = this.ta.value.replace(/\s*\n\s*/g, ' ')
      this.select(Math.min(at, this.ta.value.length))
    }
    const G = this.G
    if (G) this.endGhost(this.ta.value.slice(G.start, G.bodyStart) === G.text.slice(0, G.bodyStart - G.start) ? 'typed' : 'gone')
    this.done()
  }

  // ---------------------------------------------------------------- what the page asks of it

  /** The caret into the file: at a place, or at its end. */
  focus(pos?: number | 'end') {
    this.ta.focus({ preventScroll: true })
    if (pos != null) this.select(pos === 'end' ? this.ta.value.length : pos)
    this.refresh(true)
  }

  /** The caret to the end of a line (from 0), and that line into view. */
  line(n: number) {
    const s = startsOf(this.ta.value)
    n = Math.max(0, Math.min(s.length - 1, n))
    const e = s[n + 1] != null ? s[n + 1] - 1 : this.ta.value.length
    this.ta.focus({ preventScroll: true })
    this.select(e)
    this.refresh(true)
    this.hl.children[n]?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
  }

  mark(m: Partial<Marks>) {
    this.marks = { ran: new Set(), at: null, stop: null, ...m }
    Array.from(this.hl.children).forEach((r, n) => {
      r.classList.toggle('ran', this.marks.ran.has(n))
      r.classList.toggle('at', this.marks.at === n)
      r.classList.toggle('stop', this.marks.stop === n)
    })
  }

  /** The lines changed from the file the task opened with, marked in the gutter, with a note on each kept part's first line. */
  parts(p: Parts) {
    this.partsNow = p
    this.draw()
  }

  /** Lights these lines (from 0), and no others: the flow's lines a learnt line came from. */
  lit(lines: Set<number>) {
    this.litNow = lines
    Array.from(this.hl.children).forEach((r, n) => r.classList.toggle('came', lines.has(n)))
  }

  /** Something put in from the legend: a whole step on a line of its own, or a name where the caret is. */
  insert(text: string, whole: boolean) {
    if (this.G) this.keep()
    const c = this.caret()
    const v = this.ta.value
    const s = startsOf(v)
    const e = s[c.n + 1] != null ? s[c.n + 1] - 1 : v.length
    const line = v.slice(s[c.n], e)
    if (whole) {
      if (!line.trim()) this.put(text, s[c.n] + indentOf(line).length, e)
      else this.put(`\n${indentOf(line)}${text}`, e, e)
    } else {
      const before = v.slice(s[c.n], c.pos)
      this.put(`${before && !/[\s(]$/.test(before) ? ' ' : ''}${text}`)
    }
    this.done()
  }

  /** The whole file, written over as typing is, so undo brings it back. */
  replace(text: string) {
    if (this.G) this.keep()
    this.put(text, 0, this.ta.value.length)
    this.done()
  }

  /**
   * Lines put in after, before or instead of the first line that starts
   * with `at` (case and indent ignored); with no such line, on a line of
   * their own where the caret is. The caret goes to the end of what was
   * put in.
   */
  place(lines: string[], at: { after?: string | null; before?: string | null; instead?: string | null }) {
    if (this.G) this.keep()
    const v = this.ta.value
    const all = v.split('\n')
    const s = startsOf(v)
    const words = (at.after ?? at.before ?? at.instead ?? '').toLowerCase()
    const n = words ? all.findIndex((l) => l.trim().toLowerCase().startsWith(words)) : -1
    if (n < 0) {
      this.insert(lines.join('\n'), true)
      return
    }
    const text = lines.join('\n')
    const end = s[n] + all[n].length
    if (at.instead != null) {
      this.put(text, s[n], end)
      this.select(s[n] + text.length)
    } else if (at.before != null) {
      this.put(`${text}\n`, s[n], s[n])
      this.select(s[n] + text.length)
    } else {
      this.put(`\n${text}`, end, end)
      this.select(end + 1 + text.length)
    }
    this.done()
  }

  /** Stops listening: the page is going. */
  dispose() {
    document.removeEventListener('selectionchange', this.onSel)
    window.clearTimeout(this.wait)
  }
}
