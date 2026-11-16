// The flow language's colours: a flow's lines, each in pieces, each piece
// with what it is. It's kelve's own lexer (crates/core/src/flow/line.rs) in
// TypeScript, kept in step with it by the golden files both read
// (content/tests/lex/): the editor colours as it's typed, without asking
// the server. What a step means is decided only in Rust; this says only how
// a line looks.
//
// Offsets here are the page's own (UTF-16), where Rust's are bytes; the
// golden test turns one into the other.

import type { Verb } from '../api/types'

/** What a piece of a line is. */
export type TokenKind =
  | { kind: 'verb'; verb: Verb; inferred: boolean }
  | { kind: 'file'; known: boolean }
  | { kind: 'person'; known: boolean }
  | { kind: 'keyword' | 'condition' | 'said' | 'quote' | 'thought' | 'stage' | 'key' | 'comment' | 'reason' | 'punctuation' | 'text' }

/** A piece of a line: where it is in the line, and what it is. The pieces of a line cover it, end to end. */
export type Token = TokenKind & { start: number; end: number }

/** What a line is. */
export type LineKind = 'blank' | 'note' | 'head' | 'step' | 'thought' | 'stage' | 'key'

/** A line, read for colouring: what it is, how far it's indented, and its pieces. */
export type Lexed = { kind: LineKind; indent: number; tokens: Token[] }

/** What a flow is read with: the task's files and people, the verbs it gives, and whether it's a file of prompts. */
export type Names = { files: string[]; people: string[]; tools: Verb[] | null; keys: boolean }

const VERBS: readonly Verb[] = ['read', 'search', 'edit', 'run', 'ask', 'think', 'plan', 'hand', 'say']

/** The deepest blocks nest (parse.rs). */
const DEEPEST = 32

// Space as Rust's `char::is_whitespace` has it, and the byte-order mark.
const SPACE = '\\t\\n\\v\\f\\r \\u0085\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000\\ufeff'
const WS = `[${SPACE.replace('\\ufeff', '')}]`
const NOT_WS = `[^${SPACE.replace('\\ufeff', '')}]`
const SPACE_RE = new RegExp(`^[${SPACE}]$`)
const space = (c: string | undefined) => c !== undefined && SPACE_RE.test(c)
const word = (c: string | undefined) => c !== undefined && /^[0-9A-Za-z_]$/.test(c)
const asciiLower = (s: string) => s.replace(/[A-Z]/g, (c) => c.toLowerCase())

/** Words that plainly mean a verb, at the start of a line. Ask before run, whose `check` would take "check with Sam". */
const LIKE: Array<[Verb, RegExp]> = [
  ['read', /^(open|look at|look in|look through|skim|go through|reread|re-read)\b/i],
  ['search', /^(find|grep|look for|search for|where is|where are)\b/i],
  ['edit', /^(fix|change|add|make|write|update|remove|delete|rename|revert|put|bump|mark|skip|undo|restore|keep)\b/i],
  ['ask', /^(check with|confirm with)\b/i],
  ['run', /^(try|test|check|rerun|re-run|retry|execute|time)\b/i],
  ['say', /^(tell|reply|report|answer|let \w+ know|warn|flag)\b/i],
  ['think', /^(wonder|consider|work out|decide|note|remember|assume|wait|leave)\b/i],
  ['hand', /^(delegate|give|pass)\b/i],
  ['plan', /^(outline|split|break)\b/i],
]
const ANYWHERE = /\b(read|search|edit|run|ask|say)\b/gi
const EXT = '(rs|md|toml|csv|txt|js|ts|py|json|ya?ml|sql|html|css|lock|sh|go|rb|flow)'
const FILEISH = new RegExp(`[\\w./-]*\\w\\.${EXT}`, 'gi')
const FILE_WHOLE = new RegExp(`^[\\w./-]*\\w\\.${EXT}$`, 'i')
const WHY = /\b(because|so that|in case)\b[^.]*\.?/i
const TO = new RegExp(`^([A-Za-z][\\w-]*)${WS}*:`)
const ON = new RegExp(`^(${NOT_WS}+?)${WS}*:${WS}`)
const STOP_IT = /^stop\s+(it|the|that|them|this)\b/i
/** `at once`, a block's first words, as a keyword of its own. */
const AT_ONCE = /^at[ \t]+once/i
/** Any helper, and a colon, at the start of what follows `hand`: "a helper:", "the subagent:". */
const HELPER_TO = /^(?:(?:an?|the|one|another)[ \t]+)?(?:helper|subagent)s?[ \t]*:/i

type Paint =
  | 'text' | 'keyword' | 'condition' | 'punctuation' | 'thought' | 'said' | 'quote' | 'reason' | 'comment' | 'key' | 'stage'
  | `verb:${Verb}:${'y' | 'n'}` | `who:${'y' | 'n'}` | `file:${'y' | 'n'}`

const gives = (n: Names, v: Verb) => n.tools === null || n.tools.includes(v)

/** The last parts of files' paths that name them: where only one file ends so and none is called that. */
function tailsOf(files: string[]): string[] {
  const tail = (f: string) => f.split('/').pop() ?? f
  const ends = new Map<string, number>()
  for (const f of files) ends.set(tail(f), (ends.get(tail(f)) ?? 0) + 1)
  const all = new Set(files)
  return files.filter((f) => tail(f) !== f && ends.get(tail(f)) === 1 && !all.has(tail(f))).map(tail)
}

const longestFirst = (xs: string[]) => [...xs].sort((a, b) => [...b].length - [...a].length)

/** The names looked for on every line, in the order they're tried: worked out once for each set of names, as a session's thousands of lines share one. */
const tried = new WeakMap<Names, { files: string[]; people: string[] }>()
function triedOf(names: Names): { files: string[]; people: string[] } {
  let t = tried.get(names)
  if (!t) {
    t = { files: longestFirst(names.files).concat(tailsOf(names.files)), people: longestFirst(names.people) }
    tried.set(names, t)
  }
  return t
}

/** Where a line's comment starts: at its start, or a `#` after a space and before a space or the end. */
function commentAt(raw: string, lead: number): number | null {
  if (raw.startsWith('#', lead)) return lead
  for (let i = 1; i < raw.length; i++) {
    if (raw[i] === '#' && space(charBefore(raw, i)) && (i + 1 === raw.length || space(charAt(raw, i + 1)))) return i
  }
  return null
}

/** The whole character at a place, and the one before it, surrogate pairs kept together. */
const charAt = (s: string, i: number) => String.fromCodePoint(s.codePointAt(i) ?? 0)
function charBefore(s: string, i: number): string | undefined {
  if (i <= 0) return undefined
  const lo = s.charCodeAt(i - 1)
  if (lo >= 0xdc00 && lo <= 0xdfff && i >= 2) return s.slice(i - 2, i)
  return s[i - 1]
}

/** Whether text starts with `stop` as a word of its own, and not as in "stop it". */
function stops(body: string): boolean {
  return body.length >= 4 && asciiLower(body.slice(0, 4)) === 'stop' && !(word(body[4]) || body[4] === '-') && !STOP_IT.test(body)
}

const runsOn = (txt: string, at: number) => word(txt[at]) || txt[at] === '-'

/** A file-like name that ran on into a word, cut back to the longest start of it that's a name ending where a name may end. */
function shorterFile(found: string): number | null {
  for (let i = found.length - 1; i >= 1; i--) {
    const lo = found.charCodeAt(i)
    if (lo >= 0xdc00 && lo <= 0xdfff) continue
    if (!runsOn(found, i) && FILE_WHOLE.test(found.slice(0, i))) return i
  }
  return null
}

/** Where a name stands on its own in the text: case ignored for a file, not for a person. */
function findName(txt: string, name: string, file: boolean, lower = file ? asciiLower(txt) : txt): number[] {
  const found: number[] = []
  if (!name || name.length > txt.length) return found
  const edge = (c: string | undefined) => word(c) || c === '-' || (file && (c === '.' || c === '/'))
  const want = file ? asciiLower(name) : name
  // From one place it's written to the next, as a long line holds few.
  let i = lower.indexOf(want)
  while (i !== -1) {
    const j = i + name.length
    const before = i === 0 || !edge(txt[i - 1])
    const c = txt[j]
    const after = c === undefined || (file ? !(word(c) || c === '/' || c === '-') && !(c === '.' && word(txt[j + 1])) : !(word(c) || c === '-'))
    if (before && after) {
      found.push(i)
      i = lower.indexOf(want, j)
    } else i = lower.indexOf(want, i + 1)
  }
  return found
}

/** Words in straight or curly double quotes. */
function quotes(txt: string): Array<[number, number]> {
  const out: Array<[number, number]> = []
  let i = 0
  while (i < txt.length) {
    const c = txt[i]
    const close = c === '"' ? '"' : c === '“' ? '”' : null
    if (!close) {
      i++
      continue
    }
    const e = txt.indexOf(close, i + 1)
    if (e >= 0) {
      out.push([i, e + 1])
      i = e + 1
    } else i++
  }
  return out
}

function kindOf(p: Paint): TokenKind {
  if (p.startsWith('verb:')) {
    const [, verb, inf] = p.split(':')
    return { kind: 'verb', verb: verb as Verb, inferred: inf === 'y' }
  }
  if (p.startsWith('who:')) return { kind: 'person', known: p.endsWith('y') }
  if (p.startsWith('file:')) return { kind: 'file', known: p.endsWith('y') }
  return { kind: p as Exclude<TokenKind['kind'], 'verb' | 'file' | 'person'> } as TokenKind
}

/** A line's pieces from how each place is coloured: a run coloured alike is one, and no piece splits a character. */
function tokens(raw: string, cls: Paint[]): Token[] {
  const c = [...cls]
  for (let i = 1; i < c.length; i++) {
    const lo = raw.charCodeAt(i)
    if (lo >= 0xdc00 && lo <= 0xdfff) c[i] = c[i - 1]
  }
  const out: Token[] = []
  let a = 0
  for (let i = 1; i <= c.length; i++) {
    if (i === c.length || c[i] !== c[a]) {
      out.push({ ...kindOf(c[a]), start: a, end: i })
      a = i
    }
  }
  return out
}

/** Reads one line for colouring. */
export function readLine(raw: string, names: Names): Lexed {
  const n = raw.length
  const cls: Paint[] = new Array(n).fill('text')
  const paint = (a: number, b: number, p: Paint) => {
    for (let i = Math.max(0, a); i < Math.min(n, b); i++) cls[i] = p
  }
  let lead = 0
  let indent = 0
  while (raw[lead] === ' ' || raw[lead] === '\t') indent += raw[lead++] === '\t' ? 4 : 1
  const comment = commentAt(raw, lead)
  const end = comment ?? n
  let body = raw.slice(lead, end)
  while (body && space(charBefore(body, body.length))) body = body.slice(0, body.length - (charBefore(body, body.length) ?? ' ').length)
  const at = lead
  const bend = at + body.length
  const finish = (kind: LineKind): Lexed => {
    if (comment !== null) paint(comment, n, 'comment')
    return { kind, indent, tokens: tokens(raw, cls) }
  }
  if (!body) return finish(comment !== null ? 'note' : 'blank')

  // A file of prompts and answers has only prompts and what follows them.
  if (names.keys) {
    const c = body.indexOf(':')
    if (c >= 0 && [...body.slice(0, c)].length >= 1 && [...body.slice(0, c)].length <= 40) {
      const after = c + 1 + (space(charAt(body, c + 1)) && c + 1 < body.length ? charAt(body, c + 1).length : 0)
      paint(at, at + c, 'key')
      paint(at + c, at + c + 1, 'punctuation')
      paint(at + after, bend, 'said')
    } else paint(at, bend, 'said')
    return finish('key')
  }

  let kind: LineKind
  const first = asciiLower(/^[A-Za-z]*/.exec(body)?.[0] ?? '')
  const afterFirst = (len: number) => body.length === len || space(charAt(body, len)) || body[len] === ':'
  const once = first === 'at' ? AT_ONCE.exec(body) : null
  const atOnce = once && afterFirst(once[0].length) ? once[0].length : null
  const keyword = atOnce !== null || (['when', 'before', 'after', 'if', 'unless', 'otherwise', 'else'].includes(first) && afterFirst(first.length))
  if (keyword) {
    kind = 'head'
    const kwLen = atOnce ?? first.length
    const colon = body.endsWith(':') ? body.length - 1 : null
    paint(at, at + kwLen, 'keyword')
    paint(at + kwLen, bend, 'condition')
    if (colon !== null) paint(at + colon, bend, 'punctuation')
  } else {
    let written = 0
    let like = 0
    let verb: Verb | null = null
    let inferred = false
    let stop = false
    const asVerb = (VERBS as readonly string[]).includes(first) && gives(names, first as Verb) && afterFirst(first.length) ? (first as Verb) : null
    if (asVerb) {
      verb = asVerb
      written = first.length
    } else if (stops(body)) {
      verb = 'say'
      inferred = stop = true
    } else {
      const hit = LIKE.filter(([v]) => gives(names, v)).map(([v, r]) => [v, r.exec(body)] as const).find(([, m]) => m)
      if (hit) {
        verb = hit[0]
        inferred = true
        like = hit[1]![0].length
      } else if (body.endsWith('?') && gives(names, 'ask')) {
        verb = 'ask'
        inferred = true
      } else {
        ANYWHERE.lastIndex = 0
        for (let m = ANYWHERE.exec(body); m; m = ANYWHERE.exec(body)) {
          const v = m[1].toLowerCase() as Verb
          if (gives(names, v)) {
            verb = v
            inferred = true
            break
          }
        }
      }
    }
    kind = verb ? 'step' : 'thought'
    const v: Verb = verb ?? 'think'
    if (!verb) inferred = true
    const said = v === 'say' || v === 'ask' || v === 'think' || v === 'hand'
    paint(at, bend, kind === 'thought' ? 'thought' : said ? 'said' : 'text')
    if (stop) paint(at, at + 4, 'keyword')
    else if (written > 0) paint(at, at + written, `verb:${v}:n`)
    else if (like > 0) paint(at, at + like, `verb:${v}:${inferred ? 'y' : 'n'}`)
    let rest = body.slice(written)
    let r0 = at + written
    let sp = 0
    while (sp < rest.length && (space(charAt(rest, sp)) || rest[sp] === ':')) sp += charAt(rest, sp).length
    if (written > 0 && rest.slice(0, sp).includes(':')) paint(r0, r0 + sp, 'punctuation')
    rest = rest.slice(sp)
    r0 += sp
    const anyHelper = v === 'hand' && written > 0 ? HELPER_TO.exec(rest) : null
    if (anyHelper) {
      // Any helper: what's before the colon is no one's name.
      const colon = anyHelper[0].lastIndexOf(':')
      paint(r0, r0 + colon, 'text')
      paint(r0 + colon, r0 + anyHelper[0].length, 'punctuation')
    } else if ((v === 'ask' || v === 'hand' || v === 'say') && written > 0) {
      const m = TO.exec(rest)
      if (m) {
        const known = names.people.some((p) => p.toLowerCase() === m[1].toLowerCase())
        if (known || v !== 'say') {
          paint(r0, r0 + m[1].length, `who:${known ? 'y' : 'n'}`)
          paint(r0 + m[1].length, r0 + m[0].length, 'punctuation')
        }
      }
    }
    if (v === 'read' || v === 'edit') {
      const padded = `${rest} `
      const m = ON.exec(padded)
      if (m) {
        const last = charBefore(padded, m[0].length)?.length ?? 1
        const words = Math.min(m[0].length - last, rest.length)
        paint(r0 + m[1].length, r0 + words, 'punctuation')
      }
    }
  }

  // The names the task really has, anywhere on the line; a file's name it hasn't got is marked quietly.
  const txt = raw.slice(0, end)
  const lower = asciiLower(txt)
  const sought = triedOf(names)
  for (const f of sought.files) {
    for (const a of findName(txt, f, true, lower)) {
      if (a < at || cls[a] === 'file:y') continue
      paint(a, a + f.length, 'file:y')
    }
  }
  for (let from = 0; ; ) {
    FILEISH.lastIndex = from
    const m = FILEISH.exec(txt)
    if (!m) break
    // A name that runs on into a word isn't one: it's tried shorter, then from further on.
    const a = m.index
    const cut = runsOn(txt, a + m[0].length) ? shorterFile(m[0]) : m[0].length
    if (cut === null) {
      from = a + 1
      continue
    }
    const e = a + cut
    if (a >= at && e > a && cls[a] !== 'file:y' && cls[e - 1] !== 'file:y') paint(a, e, 'file:n')
    from = e
  }
  for (const p of sought.people) {
    for (const a of findName(txt, p, false)) {
      const c = cls[a]
      if (a >= at && !(c.startsWith('file:') || c === 'keyword' || c.startsWith('verb:'))) paint(a, a + p.length, 'who:y')
    }
  }
  for (const [a, b] of quotes(txt)) if (a >= at) paint(a, b, 'quote')
  const why = WHY.exec(txt)
  if (why && why.index > at) paint(why.index, why.index + why[0].length, 'reason')
  return finish(kind)
}

/** A plan's step is coloured as one, but for the names and comments in it. */
function restage(toks: Token[]): Token[] {
  const out: Token[] = []
  for (const t of toks) {
    const k: TokenKind = t.kind === 'comment' || t.kind === 'file' || t.kind === 'person' ? t : { kind: 'stage' }
    const last = out[out.length - 1]
    if (last && last.end === t.start && sameKind(last, k)) last.end = t.end
    else out.push({ ...k, start: t.start, end: t.end } as Token)
  }
  return out
}

function sameKind(a: TokenKind, b: TokenKind): boolean {
  return a.kind === b.kind && (a as { known?: boolean }).known === (b as { known?: boolean }).known
}

/**
 * Every line of a flow, read for colouring, as kelve reads it: a line under
 * a bare `plan:` is a step of the plan, and coloured as one.
 */
export function lex(text: string, names: Names): Lexed[] {
  type Frame = { indent: number; plan: boolean }
  const stack: Frame[] = [{ indent: -1, plan: false }]
  return text.split('\n').map((raw) => {
    const line = readLine(raw, names)
    if (line.kind === 'blank' || line.kind === 'note') return line
    while (stack.length > 1 && stack[stack.length - 1].indent >= line.indent) stack.pop()
    const deep = stack.length > DEEPEST
    if (stack[stack.length - 1].plan) return { ...line, kind: 'stage', tokens: restage(line.tokens) }
    if (line.kind === 'head') {
      if (!deep) stack.push({ indent: line.indent, plan: false })
    } else if (isBarePlan(raw, line) && !deep) stack.push({ indent: line.indent, plan: true })
    return line
  })
}

/** `plan:` with nothing after it, written as the verb: its steps are under it. */
function isBarePlan(raw: string, line: Lexed): boolean {
  const v = line.tokens.find((t) => t.kind === 'verb')
  if (!v || v.kind !== 'verb' || v.verb !== 'plan' || v.inferred) return false
  return line.tokens.every((t) => t === v || t.kind === 'punctuation' || t.kind === 'comment' || !raw.slice(t.start, t.end).trim())
}

/** The names a task's flow is read with. */
export function namesOf(t: { files: { name: string }[]; people: { name: string }[]; tools: { verb: Verb }[]; keys: boolean }): Names {
  return { files: t.files.map((f) => f.name), people: t.people.map((p) => p.name), tools: t.tools.length ? t.tools.map((x) => x.verb) : null, keys: t.keys }
}

/** The files and people lines of a flow name, for colouring them where no task says: a run's, a line's own words, a session's. */
export function namesIn(texts: string[]): Names {
  const files = new Set<string>()
  const people = new Set<string>()
  for (const text of texts) {
    const f = /^\s*(?:read|edit)\s+([\w./-]+\.\w+)/.exec(text)
    if (f) files.add(f[1])
    const p = /^\s*(?:ask|hand)\s+([A-Za-z][\w-]*)\s*:/.exec(text)
    if (p && !/^(a|an|the|whoever)$/i.test(p[1])) people.add(p[1])
  }
  return { files: [...files], people: [...people], tools: null, keys: false }
}
