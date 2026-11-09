// Exploring the code beside a debrief (boards CodeFind, CodeDefinition and
// CodeUses): ⌘P finds a file or a name; a name, ⌘-clicked or selected, leads
// to where it's defined or the places it's used, as a list to step through.
// kelve finds names by how they look in each language, with nothing run, so
// what it finds is by the name: the list says so.

import { Fragment, type ReactNode, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { get } from '../api/client'
import type { CodeFound, CodeHit, CodePlace, CodePlaces, DebriefChangeView } from '../api/types'
import { exampleFind, exampleNames, examplePlaces } from '../example/debriefs'
import { highlight, useColours } from '../ui/highlight'
import { Key, MAC } from '../ui/keys'
import { filesInOrder, splitWork } from './Viewer'
import { NOT_A_LOGIN } from '../ui/kit'

/** A name in the code: the word, and the line it's on. */
export type Word = { name: string; path: string; line: number }

/** The key that finds a file or a name, as the pane shows it. */
export const FIND_KEY = MAC ? '⌘P' : 'Ctrl+P'

const q = (s: string) => encodeURIComponent(s)

export function findIn(from: string, local: boolean, query: string): Promise<CodeFound> {
  return local ? Promise.resolve(exampleFind(query)) : get<CodeFound>(`${from}/find?q=${q(query)}`)
}

export function placesOf(from: string, local: boolean, w: Word, uses: boolean): Promise<CodePlaces> {
  if (local) return Promise.resolve(examplePlaces(w.name, w.path, uses))
  return get<CodePlaces>(`${from}/${uses ? 'used' : 'defined'}?name=${q(w.name)}&path=${q(w.path)}`)
}

/** The names in a file that lead somewhere, asked for once a file. */
const known = new Map<string, Promise<Set<string>>>()
export function namesIn(from: string, local: boolean, path: string): Promise<Set<string>> {
  const key = `${from}|${path}`
  let got = known.get(key)
  if (!got) {
    got = (local ? Promise.resolve(exampleNames(path)) : get<string[]>(`${from}/names?path=${q(path)}`)).then((n) => new Set(n), () => new Set<string>())
    known.set(key, got)
  }
  return got
}

// ---------------------------------------------------------------- names under the pointer, or selected

const NAME = /[\p{L}\p{N}_$]/u
const WHOLE = /^[\p{L}_$][\p{L}\p{N}_$]*[?!]?$/u

/** The line a node is on, and its text before the node, so a place in it can be counted. */
function lineOf(node: Node): { ln: HTMLElement; tx: Element } | null {
  const el = node instanceof Element ? node : node.parentElement
  const tx = el?.closest('.ln .tx, .ul-r .x')
  const ln = tx?.closest('.ln, .ul-r')
  return tx && ln instanceof HTMLElement ? { ln, tx } : null
}


function placeOf(ln: HTMLElement): { path: string; line: number } | null {
  const path = ln.dataset.f
  const line = Number(ln.dataset.n)
  return path && line ? { path, line } : null
}

/** The name at a point in the code, and the box it's drawn in, if there's one there. */
export function wordAt(x: number, y: number): (Word & { box: DOMRect | null }) | null {
  const d = document as Document & { caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null }
  let node: Node | null = null
  let offset = 0
  const pos = d.caretPositionFromPoint?.(x, y)
  if (pos) {
    node = pos.offsetNode
    offset = pos.offset
  } else {
    const r = document.caretRangeFromPoint?.(x, y)
    if (r) {
      node = r.startContainer
      offset = r.startOffset
    }
  }
  if (!node || node.nodeType !== Node.TEXT_NODE) return null
  const at = lineOf(node)
  const place = at && placeOf(at.ln)
  if (!at || !place) return null
  const text = node.textContent ?? ''
  let a = offset
  let b = offset
  while (a > 0 && NAME.test(text[a - 1])) a--
  while (b < text.length && NAME.test(text[b])) b++
  const name = text.slice(a, b)
  if (!WHOLE.test(name)) return null
  const range = document.createRange()
  range.setStart(node, a)
  range.setEnd(node, b)
  const box = range.getBoundingClientRect()
  // A point past the end of a line finds its last word: only the word itself counts.
  if (x < box.left - 1 || x > box.right + 1 || y < box.top - 1 || y > box.bottom + 1) return null
  return { name, ...place, box }
}

/** The name selected in the code, when one whole name is: its box, for what you can do with it. */
export function selectedWord(): (Word & { box: DOMRect }) | null {
  const sel = window.getSelection()
  if (!sel || sel.isCollapsed || !sel.rangeCount || !sel.anchorNode || !sel.focusNode) return null
  const name = sel.toString().trim()
  if (!WHOLE.test(name)) return null
  const a = lineOf(sel.anchorNode)
  const b = lineOf(sel.focusNode)
  if (!a || !b || a.ln !== b.ln || !a.ln.closest('.vw-s')) return null
  const place = placeOf(a.ln)
  return place ? { name, ...place, box: sel.getRangeAt(0).getBoundingClientRect() } : null
}

// ---------------------------------------------------------------- ⌘P

/** The letters that matched, in bold. */
function marked(text: string, hits: ReadonlySet<number>, from = 0): ReactNode {
  if (!hits.size) return text
  const out: ReactNode[] = []
  let run = ''
  let bold = false
  const flush = () => {
    if (run) out.push(bold ? <b key={out.length}>{run}</b> : run)
    run = ''
  }
  Array.from(text).forEach((c, i) => {
    const on = hits.has(i + from)
    if (on !== bold) {
      flush()
      bold = on
    }
    run += c
  })
  flush()
  return out
}

const plus = (n: number) => (n ? `+${n.toLocaleString('en-GB')}` : '')
const minus = (n: number) => (n ? `−${n.toLocaleString('en-GB')}` : '')

function Hit({ h, works }: { h: CodeHit; works?: Record<string, string> }) {
  const hits = new Set(h.hits)
  const { path, work } = splitWork(h.path, works)
  // Where its own path starts, in the path the letters matched.
  const by = h.path.length - path.length
  if (h.name) {
    return (
      <>
        <span className="w"><span className="nm">{marked(h.name, hits)}</span><span className="where">{h.kind} in {path}{work ? `, ${work}` : ''}</span></span>
        <span className="kd">line {h.line}</span>
      </>
    )
  }
  const cut = path.lastIndexOf('/')
  const name = path.slice(cut + 1)
  const folder = cut > 0 ? path.slice(0, cut) : ''
  return (
    <>
      <span className="w">
        <span className="fn">{marked(name, hits, by + cut + 1)}</span>
        {folder && <span className="dir">{marked(folder, hits, by)}</span>}
        {work && <span className="dir">{work}</span>}
      </span>
      {h.changed ? <span className="ct"><span className="add-i">{plus(h.added)}</span> <span className="del-i">{minus(h.removed)}</span></span> : <span />}
    </>
  )
}

/** One box over the code: the change's files to start, then what a few letters find. */
export function Finder({ from, local, change, works, start = '', onOpen, onClose }: {
  from: string
  local: boolean
  change: DebriefChangeView | undefined
  works?: Record<string, string>
  start?: string
  onOpen: (path: string, line?: number) => void
  onClose: () => void
}) {
  const [query, setQuery] = useState(start)
  const [found, setFound] = useState<CodeFound | null>(null)
  const [at, setAt] = useState(0)
  const list = useRef<HTMLDivElement>(null)
  const words = query.trim()
  useEffect(() => {
    if (!words) return
    let live = true
    const t = setTimeout(() => {
      void findIn(from, local, words).then((f) => {
        if (live) {
          setFound(f)
          setAt(0)
        }
      }, () => {})
    }, 60)
    return () => {
      live = false
      clearTimeout(t)
    }
  }, [from, local, words])
  const mine = useMemo<CodeHit[]>(() => filesInOrder(change).slice(0, 12).map((f) => ({
    path: f.path, name: null, kind: null, line: null, changed: true, added: f.added, removed: f.removed, hits: [],
  })), [change])
  const rows = words ? (found?.found ?? []) : mine
  const whole = found?.whole ?? true
  const open = (h: CodeHit | undefined) => {
    if (!h) return
    onClose()
    onOpen(h.path, h.line ?? undefined)
  }
  useEffect(() => {
    list.current?.querySelector('.qf-r.on')?.scrollIntoView({ block: 'nearest' })
  }, [at])
  // Where one kind of thing ends and the next starts: a line between.
  const group = (h: CodeHit) => (h.name ? 1 : h.changed ? 0 : 2)
  return (
    <>
      <div className="qf-scr" onMouseDown={onClose} />
      <div className="qf" role="dialog" aria-label="Find a file or a name">
        <input {...NOT_A_LOGIN}
          className="qf-in"
          autoFocus
          role="combobox"
          aria-label="Find a file or a name"
          aria-expanded="true"
          aria-controls="qf-l"
          aria-activedescendant={rows.length ? `qf-${at}` : undefined}
          aria-autocomplete="list"
          placeholder="Find a file or a name"
          spellCheck={false}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Escape') onClose()
            else if (e.key === 'ArrowDown') setAt((a) => Math.min(rows.length - 1, a + 1))
            else if (e.key === 'ArrowUp') setAt((a) => Math.max(0, a - 1))
            else if (e.key === 'Enter') open(rows[at])
            else return
            e.preventDefault()
            e.stopPropagation()
          }}
        />
        {rows.length > 0 && (
          <div className="qf-l" id="qf-l" role="listbox" ref={list}>
            {rows.map((h, i) => (
              <Fragment key={`${h.path}:${h.name ?? ''}:${h.line ?? ''}`}>
                {i > 0 && group(rows[i - 1]) !== group(h) && <div className="qf-sep" />}
                <div
                  id={`qf-${i}`}
                  role="option"
                  aria-selected={i === at}
                  className={`qf-r${i === at ? ' on' : ''}`}
                  onMouseMove={() => setAt(i)}
                  onMouseDown={(e) => {
                    e.preventDefault()
                    open(h)
                  }}
                >
                  <Hit h={h} works={works} />
                </div>
              </Fragment>
            ))}
          </div>
        )}
        {words && found && !rows.length && (
          <p className="qf-none">Nothing in this change{whole ? ' or its repository' : ''} is called “{words}”.</p>
        )}
        <div className="qf-ft">
          {!whole && <span className="only">Only this change’s files. kelve can’t read the rest of the repository it came from.</span>}
          <span><kbd>↑↓</kbd>move</span><span><kbd>↵</kbd>open</span><span><kbd>esc</kbd>close</span>
        </div>
      </div>
    </>
  )
}

// ---------------------------------------------------------------- what you can do with a name

/** Beside a name selected in the code: where it's defined, where it's used, and adding its line to your notes. */
export function WordActs({ box, add, say, onDefined, onUsed, onAdd }: {
  box: DOMRect
  add?: string | null
  say?: string | null
  onDefined: () => void
  onUsed: () => void
  onAdd?: () => void
}) {
  const top = box.bottom + 70 > window.innerHeight ? box.top - 44 : box.bottom + 6
  const [left, setLeft] = useState(Math.max(12, box.left - 6))
  const own = useRef<HTMLDivElement & HTMLParagraphElement>(null)
  // Kept inside the window, once it's known how wide it is.
  useLayoutEffect(() => {
    const w = own.current?.offsetWidth ?? 0
    setLeft(Math.max(12, Math.min(box.left - 6, window.innerWidth - w - 12)))
  }, [box, add, say])
  const style = { left, top }
  if (say) return <p ref={own} className="wa say" role="status" style={style}>{say}</p>
  return (
    <div ref={own} className="wa" role="group" aria-label="This name" style={style}>
      <button type="button" aria-keyshortcuts="d" onMouseDown={(e) => { e.preventDefault(); onDefined() }}>Where it’s defined<Key k="d" /></button>
      <button type="button" aria-keyshortcuts="u" onMouseDown={(e) => { e.preventDefault(); onUsed() }}>Where it’s used<Key k="u" /></button>
      {add && onAdd && (
        <>
          <span className="sp" />
          <button type="button" aria-keyshortcuts="i" onMouseDown={(e) => { e.preventDefault(); onAdd() }}>{add}<Key k="i" /></button>
        </>
      )}
    </div>
  )
}

/** What's said when a name leads nowhere. */
export const nowhere = (name: string, whole: boolean) => whole
  ? `kelve can’t find where ${name} is defined. It isn’t in the repository: it comes from the language itself, or a library.`
  : `kelve can’t find where ${name} is defined in this change, and can’t read the rest of its repository.`

// ---------------------------------------------------------------- the places a name is

const KIND: Record<string, string> = { new: 'New file', changed: 'Changed', deleted: 'Deleted', 'your edit': 'Your edit', unchanged: 'Not in this change' }

/** A line's colours, with the name marked wherever it is in it. */
function markedLine(html: string | null, text: string, at: number[], len: number): string {
  const box = document.createElement('span')
  if (html === null) box.textContent = text
  else box.innerHTML = html
  const walk = document.createTreeWalker(box, NodeFilter.SHOW_TEXT)
  const nodes: Text[] = []
  for (let n = walk.nextNode(); n; n = walk.nextNode()) nodes.push(n as Text)
  let offset = 0
  for (const node of nodes) {
    const t = node.data
    const end = offset + t.length
    // From the last, so splitting doesn't move what's still to mark.
    for (const s of [...at].reverse()) {
      const a = Math.max(s, offset)
      const b = Math.min(s + len, end)
      if (a >= b) continue
      const mid = node.splitText(a - offset)
      mid.splitText(b - a)
      const mark = document.createElement('mark')
      mark.className = 'nm'
      mid.replaceWith(mark)
      mark.appendChild(mid)
    }
    offset = end
  }
  return box.innerHTML
}

function PlaceRow({ p, i, on, name, defs, onOpen }: { p: CodePlace; i: number; on: boolean; name: string; defs: boolean; onOpen: (i: number) => void }) {
  const coloured = useColours(p.lang)
  const html = useMemo(() => {
    const lit = coloured && p.lang ? highlight([p.text.trimStart()], p.lang)?.[0] ?? null : null
    const cut = p.text.length - p.text.trimStart().length
    return markedLine(lit, p.text.trimStart(), p.at.map((a) => a - cut).filter((a) => a >= 0), name.length)
  }, [coloured, p, name])
  return (
    <button type="button" className={`ul-r${on ? ' on' : ''}`} data-f={p.path} data-n={p.line} aria-current={on} onClick={() => onOpen(i)}>
      <span className="num">{p.line}</span>
      <span className="x code" dangerouslySetInnerHTML={{ __html: html }} />
      <span className="df">{p.defines ? (defs ? p.defines : 'defined here') : ''}</span>
    </button>
  )
}

/** The places a name is, by file, in the order they're read. */
export function Places({ places, uses, at, works, onOpen }: {
  places: CodePlaces
  uses: boolean
  at: number
  works?: Record<string, string>
  onOpen: (i: number) => void
}) {
  const n = places.total
  const count = (k: number, one: string, many: string) => (k === 1 ? `1 ${one}` : `${k.toLocaleString('en-GB')} ${many}`)
  const head = uses
    ? <><code>{places.name}</code> is in {count(n, 'place', 'places')}{places.files > 1 ? `, in ${count(places.files, 'file', 'files')}` : ''}</>
    : <><code>{places.name}</code> is defined in {count(n, 'place', 'places')}</>
  const shown = places.places.length
  let file = ''
  return (
    <div className="ul">
      <h3 className="ul-h">{head}</h3>
      <p className="ul-s">
        {uses ? 'Where it’s defined, then every use, this change’s files first. ' : 'The one nearest where you were is first. '}
        {shown < n ? `The first ${shown} are here. ` : ''}
        {places.whole ? 'Found by its name.' : 'Found by its name, in this change’s files only.'}
      </p>
      {places.places.map((p, i) => {
        const first = p.path !== file
        file = p.path
        const { path, work } = splitWork(p.path, works)
        return (
          <Fragment key={`${p.path}:${p.line}`}>
            {first && <div className="ul-f"><span className="p">{path}</span><span className="wd">{work ?? KIND[p.kind] ?? ''}</span></div>}
            <PlaceRow p={p} i={i} on={i === at} name={places.name} defs={!uses} onOpen={onOpen} />
          </Fragment>
        )
      })}
      {shown < n && <p className="ul-more">And {(n - shown).toLocaleString('en-GB')} more.</p>}
      <p className="ul-keys"><span><kbd>↑↓</kbd>move</span><span><kbd>↵</kbd>open</span><span><kbd>b</kbd>back</span></p>
    </div>
  )
}
