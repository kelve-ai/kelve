// The code, on the page's facing side: one viewer at three distances (boards
// DebriefTeach, DebriefTeachLarge and DebriefTeachNoDebrief). These lines, for
// what you're reading; the whole file, with what's as before folded and each
// decision where it is; and all files, in their folders. At full width the files
// sit beside it. A debrief and work handed over with no debrief both use it.

import { memo, type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { get } from '../api/client'
import type { CodePlaces, DebriefChangeView, DebriefDiffView, DebriefFile, DiffNote, IdeaView, ItemLines } from '../api/types'
import { exampleDiff } from '../example/debriefs'
import { FileTree, inOrder, tree } from '../ui/FileTree'
import { highlight, useColours } from '../ui/highlight'
import { Key, keyOf } from '../ui/keys'
import { useLoad } from '../useLoad'
import { FIND_KEY, Finder, namesIn, nowhere, Places, placesOf, selectedWord, type Word, WordActs, wordAt } from './Explore'
import { NOT_A_LOGIN } from '../ui/kit'

export type Zoom = 'lines' | 'file' | 'tree'
/** A run of lines in a file. */
export type Hot = { path: string; from: number; to: number }
/** What's being read, as the viewer shows it. */
export type ViewItem = { id: string; title: string; n?: number; view: ItemLines[] }

const plus = (n: number) => (n ? `+${n.toLocaleString('en-GB')}` : '')
const minus = (n: number) => (n ? `−${n.toLocaleString('en-GB')}` : '')
const counted = (n: number) => (n === 1 ? '1 file' : `${n.toLocaleString('en-GB')} files`)

export const hotKey = (h: Hot) => `${h.path}:${h.from}-${h.to}`
const within = (h: Hot, path: string, n: number | null | undefined) => h.path === path && n != null && n >= h.from && n <= h.to

/** What the lines around a run show, so it's read in its place: at least these, */
const AROUND = 4
/** and on to the blank line that ends what it's part of, up to these. */
const REACH = 16
/** How much of a file's change stays open around it in the whole file. */
const NEAR = 3

/** The files already fetched, so moving between them shows them at once. */
const diffs = new Map<string, DebriefDiffView>()
const diffAt = (from: string, path: string) => `${from}/diff?path=${encodeURIComponent(path)}`

/** Fetches the files a page leads to, a few, ahead of time. A failure just means they load when they're shown. */
export function keepDiffs(from: string, paths: string[]) {
  for (const path of paths.slice(0, 24)) {
    const url = diffAt(from, path)
    if (!diffs.has(url)) void get<DebriefDiffView>(url).then((d) => diffs.set(url, d), () => {})
  }
}

type Row =
  | { type: 'line'; at: number; kind: string; n: number | null; text: string; html?: string; hot: boolean; linked: Hot | null }
  | { type: 'gap'; count: number; open: boolean; what: string; from: number; to: number }
  | { type: 'note'; note: DiffNote }

/** The rows of a file: what `open` says, a fold has to save something. */
function rowsOf(file: DebriefDiffView, ranges: Hot[] | null, hot: Hot | null, refs: Hot[], opened: ReadonlySet<number>, lit: Map<number, string>): Row[] {
  const lines = file.lines
  const show = new Array<boolean>(lines.length).fill(false)
  const near = (i: number, by: number) => {
    for (let j = Math.max(0, i - by); j <= Math.min(lines.length - 1, i + by); j++) show[j] = true
  }
  // On from a line to the edge of the block it's in.
  const reach = (i: number, by: 1 | -1) => {
    for (let j = i + by, n = 0; j >= 0 && j < lines.length && n < REACH; j += by, n++) {
      if (lines[j].kind === 'fold') return
      show[j] = true
      if (!lines[j].text.trim()) return
    }
  }
  const notes = new Map<number, DiffNote[]>()
  if (ranges) {
    let before: number | null = null
    // The next line that's there, from each place.
    const next = new Array<number | null>(lines.length).fill(null)
    for (let i = lines.length - 2; i >= 0; i--) {
      const l = lines[i + 1]
      next[i] = l.kind !== 'removed' && l.kind !== 'fold' ? l.n : next[i + 1]
    }
    lines.forEach((l, i) => {
      if (l.kind === 'removed') {
        // A line taken out shows where the lines on both sides of it do.
        const after = next[i]
        if (ranges.some((r) => within(r, file.path, before)) && ranges.some((r) => within(r, file.path, after))) show[i] = true
        return
      }
      if (ranges.some((r) => within(r, file.path, l.n))) {
        near(i, AROUND)
        reach(i, -1)
        reach(i, 1)
      }
      if (l.n != null) before = l.n
    })
  } else {
    lines.forEach((l, i) => {
      if (l.kind === 'added' || l.kind === 'removed' || l.kind === 'yours') near(i, NEAR)
    })
    for (const n of file.notes) {
      const i = Math.max(0, n.at - 1)
      near(i, AROUND)
      notes.set(i, [...(notes.get(i) ?? []), n])
    }
    if (!lines.some((l) => l.kind === 'added' || l.kind === 'removed' || l.kind === 'yours')) show.fill(true)
  }
  if (hot && hot.path === file.path) {
    lines.forEach((l, i) => {
      if (l.kind !== 'removed' && l.n != null && l.n >= hot.from - AROUND && l.n <= hot.to + AROUND) show[i] = true
      if (l.kind !== 'removed' && (l.n === hot.from || l.n === hot.to)) {
        reach(i, -1)
        reach(i, 1)
      }
    })
  }
  const line = (i: number): Row => {
    const l = lines[i]
    const live = l.kind !== 'removed'
    return {
      type: 'line',
      at: i,
      kind: l.kind,
      n: l.n,
      text: l.text,
      html: lit.get(i),
      hot: !!hot && live && within(hot, file.path, l.n),
      linked: (live && refs.find((r) => within(r, file.path, l.n))) || null,
    }
  }
  const out: Row[] = []
  let i = 0
  while (i < lines.length) {
    if (lines[i].kind === 'fold') {
      out.push({ type: 'gap', count: lines[i].folded, open: false, what: 'as before', from: i, to: i + 1 })
      i += 1
      continue
    }
    if (show[i] || opened.has(i)) {
      for (const note of notes.get(i) ?? []) out.push({ type: 'note', note })
      out.push(line(i))
      i += 1
      continue
    }
    let j = i
    while (j < lines.length && lines[j].kind !== 'fold' && !show[j] && !opened.has(j)) j += 1
    if (j - i <= 2) {
      for (let x = i; x < j; x++) out.push(line(x))
    } else {
      const same = lines.slice(i, j).every((l) => l.kind === 'context')
      out.push({ type: 'gap', count: j - i, open: true, what: same ? 'as before' : 'more', from: i, to: j })
    }
    i = j
  }
  return out
}

const CLASS: Record<string, string> = { added: 'add', removed: 'del', yours: 'you', context: 'ctx' }

type LineRow = Extract<Row, { type: 'line' }>

/**
 * A line of code. Hovering changes a few lines at most, and a file can have
 * thousands, so a line draws again only when it itself changes.
 */
const Line = memo(function Line({ r, path, hover, pin }: {
  r: LineRow
  path: string
  hover: (h: Hot | null) => void
  pin: (h: Hot) => void
}) {
  const linked = r.linked
  return (
    <div
      className={`ln ${CLASS[r.kind] ?? ''}${linked ? ' linked' : ''}${r.hot ? ' hot' : ''}`}
      data-f={path}
      data-n={r.n ?? undefined}
      onMouseEnter={linked ? () => hover(linked) : undefined}
      onMouseLeave={linked ? () => hover(null) : undefined}
      onClick={linked ? () => {
        const sel = window.getSelection()
        if (!sel || sel.isCollapsed) pin(linked)
      } : undefined}
    >
      <span className="num">{r.n ?? ''}</span>
      <span className="mk" aria-hidden="true">{r.kind === 'added' || r.kind === 'yours' ? '+' : r.kind === 'removed' ? '−' : ''}</span>
      {r.html !== undefined ? <span className="tx code" dangerouslySetInnerHTML={{ __html: r.html }} /> : <span className="tx">{r.text}</span>}
    </div>
  )
}, (a, b) => a.path === b.path && a.hover === b.hover && a.pin === b.pin && a.r.at === b.r.at && a.r.kind === b.r.kind
  && a.r.n === b.r.n && a.r.text === b.r.text && a.r.html === b.r.html && a.r.hot === b.r.hot
  && (a.r.linked ? hotKey(a.r.linked) : '') === (b.r.linked ? hotKey(b.r.linked) : ''))

/** Past this many rows, they go in runs the browser can skip while they're off screen. */
const LONG = 400
const RUN = 100

/** One file's rows, as loaded. */
export function FileRows({ from, local, path, ranges, hot, refs, head, note, onHover, onPin, onKind }: {
  from: string
  local: boolean
  path: string
  ranges: Hot[] | null
  hot: Hot | null
  refs: Hot[]
  head?: ReactNode
  note?: (n: DiffNote) => ReactNode
  onHover?: (h: Hot | null) => void
  onPin?: (h: Hot) => void
  onKind?: (file: DebriefDiffView) => ReactNode
}) {
  const url = diffAt(from, path)
  const loaded = useLoad<DebriefDiffView>(local ? null : url, ['debriefs'])
  if (loaded.data) diffs.set(url, loaded.data)
  const file = local ? exampleDiff(path) : (loaded.data ?? diffs.get(url))
  const [opened, setOpened] = useState<ReadonlySet<number>>(new Set())
  // Its colours, once its language's grammar is in: plain until then.
  const coloured = useColours(file?.lang)
  const lit = useMemo(() => {
    const out = new Map<number, string>()
    if (!file?.lang || !coloured) return out
    // Each side highlighted as a whole, so a comment or string that spans
    // lines stays coloured: the file as it is now for the lines it kept and
    // added, and as it was for the lines it took out.
    const lang = file.lang
    const side = (lines: number[], set: (i: number) => boolean) => {
      const html = highlight(lines.map((i) => file.lines[i].text), lang)
      if (html) lines.forEach((i, k) => set(i) && out.set(i, html[k]))
    }
    const kinds = file.lines.map((l) => l.kind)
    const all = kinds.map((_, i) => i)
    side(all.filter((i) => kinds[i] !== 'fold' && kinds[i] !== 'removed'), () => true)
    if (kinds.includes('removed')) {
      side(all.filter((i) => kinds[i] === 'context' || kinds[i] === 'removed'), (i) => kinds[i] === 'removed')
    }
    return out
  }, [file, coloured])
  const rows = useMemo(() => (file?.shown ? rowsOf(file, ranges, hot, refs, opened, lit) : []), [file, ranges, hot, refs, opened, lit])
  // The same two all the time, so a line needn't draw again for them.
  const handlers = useRef({ onHover, onPin })
  handlers.current = { onHover, onPin }
  const hover = useCallback((h: Hot | null) => handlers.current.onHover?.(h), [])
  const pin = useCallback((h: Hot) => handlers.current.onPin?.(h), [])
  if (loaded.error) return <p className="noshow" role="alert">{loaded.error}</p>
  if (!file) return <div className="hunk" aria-busy="true" />
  const draw = (r: Row) => {
    if (r.type === 'note') return <div key={`n${r.note.n}`}>{note?.(r.note)}</div>
    if (r.type === 'gap') {
      return (
        <div key={`g${r.from}`} className="foldr">
          {r.open ? (
            <button
              type="button"
              className="fold"
              onClick={() => setOpened((was) => {
                const next = new Set(was)
                for (let x = r.from; x < r.to; x++) next.add(x)
                return next
              })}
            >
              <b>{r.count} {r.count === 1 ? 'line' : 'lines'}</b> {r.what}
            </button>
          ) : (
            <span className="fold"><b>{r.count} {r.count === 1 ? 'line' : 'lines'}</b> {r.what}</span>
          )}
        </div>
      )
    }
    return <Line key={r.at} r={r} path={path} hover={hover} pin={pin} />
  }
  return (
    <div className="hunk">
      {head && <div className="hunk-h">{head}{onKind?.(file)}</div>}
      {!file.shown && <p className="noshow">kelve doesn’t show this file: it isn’t text, or it holds a secret.</p>}
      {rows.length > LONG
        ? Array.from({ length: Math.ceil(rows.length / RUN) }, (_, i) => (
            <div key={i} className="run">{rows.slice(i * RUN, (i + 1) * RUN).map(draw)}</div>
          ))
        : rows.map(draw)}
    </div>
  )
}

/** The lines of an item, by file, from what it says it's about and what its phrases lead to. */
export function rangesOf(item: ViewItem): Array<{ path: string; ranges: Hot[]; whole: boolean }> {
  const out: Array<{ path: string; ranges: Hot[]; whole: boolean }> = []
  for (const l of item.view) {
    let at = out.find((x) => x.path === l.path)
    if (!at) {
      at = { path: l.path, ranges: [], whole: false }
      out.push(at)
    }
    if (l.ranges.length === 0) at.whole = true
    at.ranges.push(...l.ranges.map((r) => ({ path: l.path, from: r.from, to: r.to })))
  }
  return out
}

/** The code of some lines, and how to name them, for what the person's teaching. */
export async function linesOf(from: string, local: boolean, h: Hot): Promise<{ code: string; lang: string | null; label: string } | null> {
  const file = local ? exampleDiff(h.path) : await get<DebriefDiffView>(`${from}/diff?path=${encodeURIComponent(h.path)}`)
  if (!file) return null
  const rows = file.lines.filter((l) => l.kind !== 'removed' && l.kind !== 'fold' && l.n != null && l.n >= h.from && l.n <= h.to)
  if (!rows.length) return null
  const name = h.path.split('/').pop() ?? h.path
  return {
    code: rows.map((l) => l.text).join('\n'),
    lang: file.lang,
    label: `${name}, ${h.from === h.to ? `line ${h.from}` : `lines ${h.from} to ${h.to}`}`,
  }
}

export function Viewer({
  from, local, handover, change, item, hot, refs, zoom, file, full, drawer, addLabel, canAdd, ideas, ideaActs, back, head, close, grip,
  onZoom, onFile, onFull, onDrawer, onStep, onHover, onPin, onAdd, onCopy, copied, note, works, selAdd,
}: {
  from: string
  local: boolean
  handover?: boolean
  change: DebriefChangeView | undefined
  /** What's being read, when something is. */
  item: ViewItem | null
  hot: Hot | null
  refs: Hot[]
  zoom: Zoom
  file: string | null
  full: boolean
  drawer: boolean
  /** The way to add these lines to what the person's teaching. */
  addLabel?: string | null
  /** Whether there are lines to add, shown here or beside a selection. */
  canAdd?: boolean
  ideas?: IdeaView[]
  ideaActs?: (i: IdeaView) => ReactNode
  back?: { label: string; go: () => void } | null
  head?: ReactNode
  /** The way to close the viewer, at the end of the row that says how close to look. */
  close?: ReactNode
  /** The line to drag, to make it wider or narrower. */
  grip?: ReactNode
  onZoom: (z: Zoom) => void
  onFile: (path: string, line?: number) => void
  onFull: (full: boolean) => void
  onDrawer: (open: boolean) => void
  onStep: (by: number) => void
  onHover: (h: Hot | null) => void
  onPin: (h: Hot) => void
  onAdd?: () => void
  onCopy: () => void
  copied: boolean
  note?: (n: DiffNote) => ReactNode
  /** In the day's sitting: each piece of work's title, by the folder its files are under. */
  works?: Record<string, string>
  /** Adding the selected lines to your notes, beside a name selected in the code. */
  selAdd?: string | null
}) {
  const [find, setFind] = useState('')
  const findRef = useRef<HTMLInputElement>(null)
  const scroller = useRef<HTMLDivElement>(null)
  // Exploring the code: ⌘P's box, a name's places as a list, a place of it
  // open, the way back, and a name selected or under the pointer with ⌘ held.
  const [finding, setFinding] = useState<string | null>(() => new URLSearchParams(location.hash.split('?')[1] ?? '').get('find'))
  const [list, setList] = useState<List | null>(null)
  const [trail, setTrail] = useState<Back[]>([])
  const [word, setWord] = useState<(Word & { box: DOMRect; say?: string }) | null>(null)
  const [under, setUnder] = useState<DOMRect | null>(null)
  const cmd = useRef(false)
  const jumped = useRef(false)
  const files = useMemo(() => inOrder(tree(change?.folders.flatMap((f) => f.files) ?? [])), [change])
  const words = find.trim().toLowerCase()
  const startsOpen = (path: string) => (change?.folders ?? []).some((f) => f.open && f.name.startsWith(`${path}/`))
  const shown: Zoom = zoom === 'lines' && !item ? 'tree' : zoom === 'file' && !file ? 'tree' : zoom
  const meta = files.find((f) => f.path === file)
  const listing = !!list && !list.open
  const key = list && !list.open ? `list:${list.places.name}` : shown === 'file' ? `file:${file}` : shown === 'lines' ? `item:${item?.id}` : 'tree'

  // ---- going somewhere in the code, and back
  /** The first line in view, to come back to. */
  const firstLine = (): number | null => {
    const box = scroller.current?.getBoundingClientRect()
    if (!box) return null
    for (const ln of scroller.current?.querySelectorAll<HTMLElement>('.ln[data-n]') ?? []) {
      if (ln.getBoundingClientRect().bottom > box.top + 8) return Number(ln.dataset.n) || null
    }
    return null
  }
  const nameOf = (path: string) => splitWork(path, works).path.split('/').pop() ?? path
  /** Where you are now, to come back to, named. */
  const here = (at?: Word): Back => {
    const top = scroller.current?.scrollTop ?? 0
    if (list && !list.open) return { list, top, label: 'Back to the list' }
    const line = at?.line ?? firstLine()
    // At full width, the file beside the list of files is what's read.
    const reading = shown === 'file' || (shown === 'tree' && full) ? file : null
    const label = shown === 'lines' ? 'Back to these lines'
      : reading ? `Back to ${nameOf(reading)}${line ? `, line ${line}` : ''}`
      : 'Back to all files'
    return { zoom: reading ? 'file' : shown, file: reading, list: list?.open ? list : null, top, label }
  }
  const remember = (at?: Word) => setTrail((t) => [...t.slice(-30), here(at)])
  /** Opens a file at a line: the line has the bar, a third of the way down. */
  const go = (path: string, line?: number, at?: Word, keep?: List) => {
    remember(at)
    setList(keep ?? null)
    setWord(null)
    jumped.current = true
    onFile(path, line)
  }
  const goBack = () => {
    const b = trail[trail.length - 1]
    if (!b) return
    setTrail((t) => t.slice(0, -1))
    setWord(null)
    if (b.list && !b.list.open) {
      setList({ ...b.list })
    } else {
      setList(b.list ?? null)
      if (b.zoom === 'file' && b.file) onFile(b.file)
      else onZoom(b.zoom ?? 'tree')
    }
    // Where it was, once it's drawn again.
    requestAnimationFrame(() => requestAnimationFrame(() => scroller.current?.scrollTo({ top: b.top })))
  }
  /** Out of exploring, to what the buttons show. */
  const leave = () => {
    setList(null)
    setTrail([])
    setWord(null)
  }
  const defined = (w: Word, box?: DOMRect) => {
    window.getSelection()?.removeAllRanges()
    void placesOf(from, local, w, false).then((p) => {
      if (p.places.length === 1) go(p.places[0].path, p.places[0].line, w)
      else if (p.places.length > 1) {
        remember(w)
        setList({ places: p, uses: false, at: 0, open: false })
        setWord(null)
      } else {
        const at = box ?? word?.box
        if (at) setWord({ ...w, box: at, say: nowhere(w.name, p.whole) })
      }
    }, () => {})
  }
  const used = (w: Word) => {
    window.getSelection()?.removeAllRanges()
    void placesOf(from, local, w, true).then((p) => {
      remember(w)
      const at = p.places.findIndex((x) => x.path === w.path && x.line === w.line)
      setList({ places: p, uses: true, at: Math.max(0, at), open: false })
      setWord(null)
    }, () => {})
  }
  /** A place in the list, opened: the list stays, to step through. */
  const openPlace = (i: number) => {
    if (!list) return
    const p = list.places.places[i]
    if (!p) return
    if (list.open) {
      setList({ ...list, at: i })
      jumped.current = true
      onFile(p.path, p.line)
    } else go(p.path, p.line, undefined, { ...list, at: i, open: true })
  }
  /** Stepping through the places, from one open. */
  const stepPlace = (by: number) => {
    if (!list?.open) return
    const n = list.places.places.length
    openPlace((list.at + by + n) % n)
  }
  // Opened from an address that asks for a name's places: the states gallery's.
  const asked = useRef(new URLSearchParams(location.hash.split('?')[1] ?? '').get('uses'))
  useEffect(() => {
    const name = asked.current
    if (!name || !(file ?? item?.view[0]?.path)) return
    asked.current = null
    used({ name, path: file ?? item?.view[0]?.path ?? '', line: 0 })
    // Once, as it opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [file, item])

  // A name selected in the code: what you can do with it, under it.
  useEffect(() => {
    const gone = () => {
      const sel = window.getSelection()
      if (!sel || sel.isCollapsed) setWord((w) => (w && !w.say ? null : w))
    }
    const off = () => setWord((w) => (w?.say ? null : w))
    document.addEventListener('selectionchange', gone)
    window.addEventListener('mousedown', off)
    return () => {
      document.removeEventListener('selectionchange', gone)
      window.removeEventListener('mousedown', off)
    }
  }, [])
  // ⌘ held: the name under the pointer underlined, if it leads somewhere.
  const names = useRef<Set<string> | null>(null)
  const shownPaths = list && !list.open ? [] : shown === 'file' || (shown === 'tree' && full) ? (file ? [file] : []) : (item ? rangesOf(item).map((v) => v.path) : [])
  const pathsKey = shownPaths.join('\n')
  useEffect(() => {
    names.current = null
    let live = true
    void Promise.all(pathsKey.split('\n').filter(Boolean).map((p) => namesIn(from, local, p))).then((all) => {
      if (live) names.current = new Set(all.flatMap((s) => [...s]))
    })
    return () => {
      live = false
    }
  }, [from, local, pathsKey])
  const point = useRef<{ x: number; y: number } | null>(null)
  const underline = () => {
    const at = point.current
    const w = cmd.current && at ? wordAt(at.x, at.y) : null
    const leads = w && (!names.current || names.current.has(w.name))
    setUnder(leads && w?.box ? w.box : null)
  }
  useEffect(() => {
    const MOD = /Mac/.test(navigator.platform) ? 'Meta' : 'Control'
    const down = (e: KeyboardEvent) => {
      if (e.key !== MOD) return
      cmd.current = true
      underline()
    }
    const up = (e: KeyboardEvent) => {
      if (e.key !== MOD) return
      cmd.current = false
      setUnder(null)
    }
    const blur = () => {
      cmd.current = false
      setUnder(null)
    }
    window.addEventListener('keydown', down)
    window.addEventListener('keyup', up)
    window.addEventListener('blur', blur)
    return () => {
      window.removeEventListener('keydown', down)
      window.removeEventListener('keyup', up)
      window.removeEventListener('blur', blur)
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  // From these lines to the whole file: where the lines read were on screen,
  // to keep them there as the file opens above and below them.
  const held = useRef<number | null>(null)
  const hold = () => {
    const box = scroller.current
    const ln = box?.querySelector<HTMLElement>('.ln.hot')
    held.current = shown === 'lines' && box && ln ? ln.getBoundingClientRect().top - box.getBoundingClientRect().top : null
  }
  const zoomTo = (z: Zoom) => {
    if (z === 'file') hold()
    onZoom(z)
  }
  const fileAt = (path: string, line?: number) => {
    hold()
    onFile(path, line)
  }

  // What's shown changes: to its top, unless lines are wanted.
  const was = useRef(key)
  useEffect(() => {
    if (was.current !== key) {
      was.current = key
      const at = held.current
      held.current = null
      if (at !== null) {
        // Once the file's drawn, its lines read where they were.
        let tries = 0
        const put = () => {
          const box = scroller.current
          const ln = box?.querySelector<HTMLElement>('.ln.hot')
          if (!box || !ln) {
            if (tries++ < 30) requestAnimationFrame(put)
            return
          }
          box.scrollTop += ln.getBoundingClientRect().top - box.getBoundingClientRect().top - at
        }
        requestAnimationFrame(put)
        return
      }
      scroller.current?.scrollTo({ top: 0 })
      const calm = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches
      if (!calm) scroller.current?.animate?.([{ opacity: 0 }, { opacity: 1 }], { duration: 130, easing: 'ease-out' })
    }
  }, [key])
  // At full width, and on a phone, lines wanted are brought into view, once
  // they're there. Beside the words, the page moves them to their link.
  const wanted = hot ? hotKey(hot) : ''
  useEffect(() => {
    if (!wanted || !(full || window.innerWidth < 1000 || jumped.current)) return
    let tries = 0
    let frame = 0
    const go = () => {
      const box = scroller.current
      const ln = box?.querySelector('.ln.hot')
      if (!box || !ln) {
        if (tries++ < 30) frame = requestAnimationFrame(go)
        return
      }
      const a = ln.getBoundingClientRect()
      const b = box.getBoundingClientRect()
      // Gone to, as to a definition: a third of the way down, at once.
      if (jumped.current) {
        jumped.current = false
        box.scrollTo({ top: box.scrollTop + a.top - b.top - b.height / 3 })
      } else if (a.top < b.top + 40 || a.top > b.bottom - 120) box.scrollTo({ top: box.scrollTop + a.top - b.top - 90, behavior: 'smooth' })
    }
    frame = requestAnimationFrame(go)
    return () => cancelAnimationFrame(frame)
  }, [wanted, key, full])

  const zooms: Array<[Zoom, string]> = []
  if (item) zooms.push(['lines', 'These lines'])
  if (item || file) zooms.push(['file', 'Whole file'])
  if (!full) zooms.push(['tree', 'All files'])

  // A key for every button here. Never while writing, and never over the browser's own.
  const keys = useRef<(e: KeyboardEvent) => void>(() => {})
  keys.current = (e) => {
    if (e.defaultPrevented) return
    // ⌘P finds a file or a name, even while writing.
    if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'p') {
      e.preventDefault()
      setWord(null)
      setFinding('')
      return
    }
    if (finding !== null) return
    if (e.key === 'Escape') {
      // Used here, it doesn't go on to go home (Header's Corner): the pane
      // at full width closes first.
      if (word) setWord(null)
      else if (list && !list.open && trail.length) goBack()
      else if (full && !handover) onFull(false)
      else return
      e.preventDefault()
      return
    }
    const typing = e.target instanceof Element && e.target.closest('input, textarea, select, [contenteditable="true"]')
    // The list of places: up and down, and in.
    if (list && !list.open && !typing && !e.metaKey && !e.ctrlKey && !e.altKey) {
      const n = list.places.places.length
      const by = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0
      if (by) {
        e.preventDefault()
        setList({ ...list, at: Math.max(0, Math.min(n - 1, list.at + by)) })
        return
      }
      if (e.key === 'Enter') {
        e.preventDefault()
        openPlace(list.at)
        return
      }
    }
    // Cmd+[ is the browser's Back; a key that needs AltGr still counts.
    if (e.metaKey || (e.ctrlKey && !e.altKey)) return
    const { key, held } = keyOf(e)
    // While writing, a letter alone is a letter: with Option, it's still this.
    if (!held && e.target instanceof Element && e.target.closest('input, textarea, select, [contenteditable="true"]')) return
    const zoomKey = { 1: 'lines', 2: 'file', 3: 'tree' }[key] as Zoom | undefined
    const act = (): boolean => {
      if ((key === 'd' || key === 'u') && word && !word.say) (key === 'd' ? defined : used)(word)
      else if ((key === '[' || key === ']') && list?.open) stepPlace(key === '[' ? -1 : 1)
      else if (key === 'b' && trail.length) goBack()
      else if ((key === '[' || key === ']') && !handover) onStep(key === '[' ? -1 : 1)
      else if (zoomKey && zooms.length > 1 && zooms.some(([z]) => z === zoomKey)) {
        leave()
        zoomTo(zoomKey)
      }
      else if (key === 'f' && !handover) onFull(!full)
      else if (key === 'l') onCopy()
      else if (key === 'b' && back && shown === 'file') back.go()
      else if (key === 'i' && canAdd) onAdd?.()
      else if (key === '/' && (full || !handover)) {
        if (!full) onZoom('tree')
        requestAnimationFrame(() => findRef.current?.focus())
      } else return false
      return true
    }
    if (act()) e.preventDefault()
  }
  useEffect(() => {
    const on = (e: KeyboardEvent) => keys.current(e)
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [])

  // Handed over with nothing in it: said, with nothing to find.
  const nothing = !!change && change.files === 0
  const tree_ = nothing ? (
    <p className="fnd">Nothing has changed.</p>
  ) : (
    <>
      <label className="sr-only" htmlFor="v-find">Find a file</label>
      <input {...NOT_A_LOGIN} id="v-find" ref={findRef} className="field" placeholder="Find a file" aria-keyshortcuts="/" value={find} onChange={(e) => setFind(e.target.value)} />
      {words && <p className="fnd">{counted(files.filter((f) => f.path.toLowerCase().includes(words)).length)}</p>}
      <FileTree
        files={files.filter((f) => !words || f.path.toLowerCase().includes(words))}
        allOpen={!!words}
        current={shown === 'file' ? file : null}
        startsOpen={startsOpen}
        note={counted}
        named={works ? (path) => works[path] : undefined}
        file={(f: DebriefFile, name) => (
          <button type="button" className="cv-file" title={f.path} aria-current={shown === 'file' && f.path === file} onClick={() => { leave(); onFile(f.path) }}>
            <span className={`cv-file-n${f.yours ? ' yours' : ''}`}>{name}</span>
            <span className="cv-file-c"><span className="add-i">{plus(f.added)}</span> <span className="del-i">{minus(f.removed)}</span></span>
          </button>
        )}
      />
    </>
  )
  // The lines to show, and the file of the live link if nothing else brings it.
  const viewed = item ? rangesOf(item) : []
  if (item && hot && !viewed.some((v) => v.path === hot.path)) viewed.push({ path: hot.path, ranges: [hot], whole: false })
  const stepsWord = zoom === 'file' || full ? 'file' : ''
  const open = drawer || handover

  return (
    <aside className={`vw${full ? ' full' : ''}${handover ? ' handover' : ''}`} id="code" aria-label="The code" data-open={open ? 'true' : 'false'}>
      {!full && grip}
      {head}
      <div className="vw-h">
        {!handover && (
          <button type="button" className="dock only-phone" aria-expanded={open} onClick={() => onDrawer(!drawer)}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" style={{ transform: `rotate(${open ? 180 : 0}deg)` }}><path d="m18 15-6-6-6 6" /></svg>
            <span className="p">{(shown === 'file' ? file : item?.view[0]?.path)?.split('/').pop() ?? 'The code'}</span>
            <span className="l">{shown === 'file' ? 'whole file' : shown === 'lines' ? 'these lines' : 'all files'}</span>
          </button>
        )}
        <div className="vw-z">
          {zooms.length > 1 && (
            <div className="seg" role="group" aria-label="How close to look">
              {zooms.map(([z, label]) => {
                const n = { lines: '1', file: '2', tree: '3' }[z]
                return <button key={z} type="button" aria-pressed={!listing && shown === z} aria-keyshortcuts={n} onClick={() => { leave(); zoomTo(z) }}>{label}<Key k={n} /></button>
              })}
            </div>
          )}
          <span className="vw-t">
            {!listing && shown === 'file' && file && <><PathOf path={file} works={works} className="path" /> {meta ? <span className="ct"><span className="add-i">{plus(meta.added)}</span> <span className="del-i">{minus(meta.removed)}</span></span> : change && <span className="wk">Not in this change</span>}</>}
            {!listing && shown === 'tree' && change && !nothing && <>{counted(change.files)} <span className="ct"><span className="add-i">{plus(change.added)}</span> <span className="del-i">{minus(change.removed)}</span></span></>}
          </span>
          {list?.open && <span className="vw-step">{list.at + 1} of {list.places.places.length}<Key k="[" /><Key k="]" /></span>}
          {trail.length > 0 ? (
            <button type="button" className="vb back" title={trail[trail.length - 1].label} aria-keyshortcuts="b" onClick={goBack}>← {list?.open && trail[trail.length - 1].list ? `All ${list.places.places.length} places` : trail[trail.length - 1].label}<Key k="b" /></button>
          ) : back && shown === 'file' && <button type="button" className="vb back" title={back.label} aria-keyshortcuts="b" onClick={back.go}>← {back.label}<Key k="b" /></button>}
          {!handover && <button type="button" className="vb" aria-keyshortcuts="f" onClick={() => onFull(!full)}>{full ? 'Back to reading' : 'Full width'}<Key k="f" /></button>}
          {close}
        </div>
      </div>
      <div className="vw-b">
        {full && <nav className="rail" aria-label="Files">{tree_}</nav>}
        <div
          className={`vw-s${under ? ' to' : ''}`}
          ref={scroller}
          onScroll={() => under && setUnder(null)}
          onMouseMove={(e) => {
            point.current = { x: e.clientX, y: e.clientY }
            if (cmd.current) underline()
          }}
          onMouseLeave={() => {
            point.current = null
            setUnder(null)
          }}
          onClickCapture={(e) => {
            // ⌘-click: to where the name is defined.
            if (!(e.metaKey || e.ctrlKey)) return
            const w = wordAt(e.clientX, e.clientY)
            if (!w) return
            e.preventDefault()
            e.stopPropagation()
            setUnder(null)
            defined(w, w.box ?? undefined)
          }}
          onMouseUp={() => {
            requestAnimationFrame(() => {
              const w = selectedWord()
              setWord(w)
            })
          }}
        >
          {listing && list && (
            <Places places={list.places} uses={list.uses} at={list.at} works={works} onOpen={openPlace} />
          )}
          {!listing && shown === 'tree' && !full && (
            <div className="ov">
              <nav aria-label="Files">{tree_}</nav>
              {ideas && ideas.some((i) => i.what) && (
                <div>
                  <h3>Ideas this rests on</h3>
                  {ideas.filter((i) => i.what).map((i) => (
                    <div key={i.name} className="idea"><span><b>{i.name}.</b> {i.what}</span>{ideaActs?.(i)}</div>
                  ))}
                </div>
              )}
            </div>
          )}
          {!listing && shown === 'tree' && full && file && (
            <div className="hunks"><FileRows from={from} local={local} path={file} ranges={null} hot={hot} refs={refs} note={note} onHover={onHover} onPin={onPin} /></div>
          )}
          {!listing && shown === 'file' && file && (
            <div className="hunks">
              <FileRows key={file} from={from} local={local} path={file} ranges={null} hot={hot} refs={refs} note={note} onHover={onHover} onPin={onPin} />
            </div>
          )}
          {!listing && shown === 'lines' && item && (
            <div className="hunks">
              {viewed.map((v) => (
                <FileRows
                  key={v.path}
                  from={from}
                  local={local}
                  path={v.path}
                  ranges={v.whole ? null : v.ranges}
                  hot={hot}
                  refs={refs}
                  onHover={onHover}
                  onPin={onPin}
                  head={<PathOf path={v.path} works={works} className="p" />}
                  onKind={(f) => (
                    <>
                      <span className="wd">{f.kind === 'your edit' ? 'Your edit' : f.kind === 'new' ? 'New file' : f.kind === 'deleted' ? 'Deleted' : 'Changed'}</span>
                      <button type="button" className="vb whole" aria-keyshortcuts="2" onClick={() => fileAt(v.path, v.ranges[0]?.from)}>Whole file<Key k="2" /></button>
                    </>
                  )}
                />
              ))}
            </div>
          )}
        </div>
      </div>
      {addLabel && <div className="vw-add"><button type="button" className="vb strong" aria-keyshortcuts="i" onMouseDown={(e) => { e.preventDefault(); onAdd?.() }}>{addLabel}<Key k="i" /></button></div>}
      <div className="vw-f">
        {/* A debrief goes from one thing to the next itself: it needs no Previous and Next here. */}
        {handover && files.length > 1 ? (
          <div className="stp only-wide">
            <button type="button" className="vb" aria-keyshortcuts="[" onClick={() => onStep(-1)}>Previous{stepsWord ? ` ${stepsWord}` : ''}<Key k="[" /></button>
            <button type="button" className="vb" aria-keyshortcuts="]" onClick={() => onStep(1)}>Next{stepsWord ? ` ${stepsWord}` : ''}<Key k="]" /></button>
          </div>
        ) : null}
        <button type="button" className="vb" aria-keyshortcuts="Meta+P" onClick={() => setFinding('')}>Find a file or a name<kbd className="fk" aria-hidden="true" data-w={FIND_KEY}>{FIND_KEY}</kbd></button>
        <span className="grow" />
        <button type="button" className="vb" aria-keyshortcuts="l" onClick={onCopy}>{copied ? 'Copied' : 'Copy link'}<Key k="l" /></button>
      </div>
      {finding !== null && (
        <Finder
          from={from}
          local={local}
          change={change}
          works={works}
          start={finding}
          onClose={() => setFinding(null)}
          onOpen={(path, line) => go(path, line)}
        />
      )}
      {word && (
        <WordActs
          box={word.box}
          say={word.say}
          add={selAdd}
          onDefined={() => defined(word)}
          onUsed={() => used(word)}
          onAdd={onAdd}
        />
      )}
      {under && <span className="vw-under" aria-hidden="true" style={{ left: under.left, top: under.bottom - 2, width: under.width }} />}
    </aside>
  )
}

/** A name's places, as a list, or one of them open to step from. */
type List = { places: CodePlaces; uses: boolean; at: number; open: boolean }
/** Where to come back to: what was shown, or the list, and how far down. */
type Back = { zoom?: Zoom; file?: string | null; list?: List | null; top: number; label: string }

/** A path in the day's sitting, under its work's folder: the path, and the work's title. */
export function splitWork(path: string, works?: Record<string, string>): { path: string; work: string | null } {
  const at = path.indexOf('/')
  const work = works && at > 0 ? works[path.slice(0, at)] : undefined
  return work ? { path: path.slice(at + 1), work } : { path, work: null }
}

/** A file's path as the viewer heads it: in the day's sitting, with the work it's from. */
function PathOf({ path, works, className }: { path: string; works?: Record<string, string>; className: string }) {
  const p = splitWork(path, works)
  return <><span className={className}>{p.path}</span>{p.work && <span className="wk">{p.work}</span>}</>
}

/** The files in the order the viewer steps through them. */
export function filesInOrder(change: DebriefChangeView | undefined): DebriefFile[] {
  return inOrder(tree(change?.folders.flatMap((f) => f.files) ?? []))
}
