// The editor: a small code editor for one file, in the page's own colours.
//
// It's a plain textarea, its letters see-through, over a layer that draws
// the same text coloured, a line to a row, with the line numbers and its
// marks in a gutter. So the caret, selection, paste, undo and whatever the
// person's keyboard does are the browser's own, and nothing here moves the
// caret by itself. Every change the editor makes for the person (an indent,
// an offer taken) is made as typing is, so undo takes it back.
//
// The gutter marks the lines changed from the file the task opened with, a
// square before the line's number, and can light the lines a learnt line
// came from. A line can show an example, faint, after what's written on it
// (`faint`): the character's file has one for each key with nothing after
// it.
//
// What it offers, as a code editor does, faint and never in the way: the
// rest of a word, or a whole next line, after the caret (`suggest`), but
// only once the person has stopped for a moment: nothing appears while
// they type. Tab takes it while it's showing, and typing lets it go; with
// nothing showing, tab is only ever an indent. Escape leaves the editor.

import { type Lexed } from './lex'

/** Four spaces: a step in a block. */
const TAB = '    '

/** How long a pause is before something's offered: in a word, and on an empty line. */
const PAUSE = { word: 700, line: 2000 } as const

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

/** Where the caret is: its line and column, from 0, and the selection. */
type Caret = { n: number; col: number; pos: number; end: number }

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
  /** An example, faint, after what's written on line `n`: none for most. */
  faint?: (raw: string, n: number) => string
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

export class Editor {
  readonly el: HTMLDivElement
  readonly ta: HTMLTextAreaElement
  private readonly hl: HTMLDivElement
  private readonly o: EditorOptions
  /** Lines changed from the file the task opened with, from 0. */
  private changedNow = new Set<number>()
  /** Lines lit, from 0: those a line the agent learnt came from, while it's pointed at. */
  private litNow = new Set<number>()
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
    this.refresh(false)
  }

  constructor(host: HTMLElement, o: EditorOptions) {
    this.o = o
    this.el = document.createElement('div')
    this.el.className = 'ed'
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

  get value(): string {
    return this.ta.value
  }

  private caret(): Caret {
    const s = startsOf(this.ta.value)
    const n = lineAt(this.ta.selectionStart, s)
    return { n, col: this.ta.selectionStart - s[n], pos: this.ta.selectionStart, end: this.ta.selectionEnd }
  }

  // ---------------------------------------------------------------- drawing

  private draw() {
    const v = this.ta.value
    const lines = v.split('\n')
    const lexed = this.o.lex(v)
    const c = this.caret()
    const onLine = this.focused && c.pos === c.end ? c.n : -1
    const kc = touch() ? '' : '<kbd class="kc">tab</kbd>'
    this.hl.innerHTML = lines
      .map((raw, n) => {
        const cls = `el${this.changedNow.has(n) ? ' part' : ''}${this.litNow.has(n) ? ' came' : ''}${n === onLine ? ' cur' : ''}`
        const offer = n === this.sugN && this.sug ? `<span class="ga"><span class="gs">${esc(this.sug)}${kc}</span></span>` : ''
        const eg = !offer ? (this.o.faint?.(raw, n) ?? '') : ''
        const faint = eg ? `<span class="ga"><span class="gs eg">${esc(eg)}</span></span>` : ''
        return `<div class="${cls}"><span class="no">${n + 1}</span><i class="pk"></i><span class="tx">${lineHTML(raw, lexed[n])}${offer}${faint}</span></div>`
      })
      .join('')
    // A whole line offered on an empty last line may run on to the next row; anywhere else it's cut at the edge.
    const gs = this.hl.querySelector<HTMLElement>('.gs:not(.eg)')
    if (gs && !lines[this.sugN].trim() && lines.slice(this.sugN + 1).every((l) => !l.trim())) {
      const row = gs.closest<HTMLElement>('.tx')
      gs.classList.add('wrap')
      if (row) gs.style.width = `${Math.max(120, row.clientWidth - (gs.parentElement?.offsetLeft ?? 0))}px`
    }
    this.el.classList.toggle('empty', !v.trim())
    this.drawn = v
  }

  // ---------------------------------------------------------------- what's offered, after a pause

  /** What's showing waits for the caret and the text to stand still; this says whether they have. */
  private stateKey(): string {
    const on = this.focused || !!this.o.eager?.(this.ta.value)
    return `${this.rev}:${this.ta.selectionStart}:${this.ta.selectionEnd}:${on}`
  }

  private eligible(): boolean {
    const c = this.caret()
    const v = this.ta.value
    const eol = v.indexOf('\n', c.pos)
    const end = eol < 0 ? v.length : eol
    const on = this.focused || !!this.o.eager?.(v)
    return !!this.o.suggest && on && c.pos === c.end && c.pos === end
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
  private reveal(n: number) {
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
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      this.ta.blur()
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

  /** The lines changed from the file the task opened with (from 0), marked in the gutter. */
  parts(lines: Set<number>) {
    this.changedNow = lines
    this.draw()
  }

  /** Lights these lines (from 0), and no others: the flow's lines a learnt line came from. */
  lit(lines: Set<number>) {
    this.litNow = lines
    Array.from(this.hl.children).forEach((r, n) => r.classList.toggle('came', lines.has(n)))
  }

  /** Stops listening: the page is going. */
  dispose() {
    document.removeEventListener('selectionchange', this.onSel)
    window.clearTimeout(this.wait)
  }
}
