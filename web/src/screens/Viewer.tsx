// The code, on the page's facing side: one viewer at three distances (boards
// DebriefTeach, DebriefTeachLarge and DebriefTeachNoDebrief). These lines, for
// what you're reading; the whole file, with what's as before folded and each
// decision where it is; and all files, in their folders. At full width the files
// sit beside it. A debrief and work handed over with no debrief both use it.

import { memo, type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { get } from '../api/client'
import type { DebriefChangeView, DebriefDiffView, DebriefFile, DiffNote, IdeaView, ItemLines } from '../api/types'
import { exampleDiff } from '../example/debriefs'
import { FileTree, inOrder, tree } from '../ui/FileTree'
import { highlight, useColours } from '../ui/highlight'
import { Key, keyOf } from '../ui/keys'
import { useLoad } from '../useLoad'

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
  from, local, handover, change, item, hot, refs, zoom, file, full, drawer, addLabel, canAdd, ideas, ideaActs, back, head, grip,
  onZoom, onFile, onFull, onDrawer, onStep, onHover, onPin, onAdd, onCopy, copied, note, works,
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
}) {
  const [find, setFind] = useState('')
  const findRef = useRef<HTMLInputElement>(null)
  const scroller = useRef<HTMLDivElement>(null)
  const files = useMemo(() => inOrder(tree(change?.folders.flatMap((f) => f.files) ?? [])), [change])
  const words = find.trim().toLowerCase()
  const startsOpen = (path: string) => (change?.folders ?? []).some((f) => f.open && f.name.startsWith(`${path}/`))
  const shown: Zoom = zoom === 'lines' && !item ? 'tree' : zoom === 'file' && !file ? 'tree' : zoom
  const meta = files.find((f) => f.path === file)
  const key = shown === 'file' ? `file:${file}` : shown === 'lines' ? `item:${item?.id}` : 'tree'

  // What's shown changes: to its top, unless lines are wanted.
  const was = useRef(key)
  useEffect(() => {
    if (was.current !== key) {
      was.current = key
      scroller.current?.scrollTo({ top: 0 })
      const calm = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches
      if (!calm) scroller.current?.animate?.([{ opacity: 0 }, { opacity: 1 }], { duration: 130, easing: 'ease-out' })
    }
  }, [key])
  // At full width, and on a phone, lines wanted are brought into view, once
  // they're there. Beside the words, the page moves them to their link.
  const wanted = hot ? hotKey(hot) : ''
  useEffect(() => {
    if (!wanted || !(full || window.innerWidth < 1000)) return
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
      if (a.top < b.top + 40 || a.top > b.bottom - 120) box.scrollTo({ top: box.scrollTop + a.top - b.top - 90, behavior: 'smooth' })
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
    if (e.key === 'Escape') {
      if (full && !handover) onFull(false)
      return
    }
    // Cmd+[ is the browser's Back; a key that needs AltGr still counts.
    if (e.metaKey || (e.ctrlKey && !e.altKey)) return
    const { key, held } = keyOf(e)
    // While writing, a letter alone is a letter: with Option, it's still this.
    if (!held && e.target instanceof Element && e.target.closest('input, textarea, select, [contenteditable="true"]')) return
    const zoomTo = { 1: 'lines', 2: 'file', 3: 'tree' }[key] as Zoom | undefined
    const act = (): boolean => {
      if ((key === '[' || key === ']') && !handover) onStep(key === '[' ? -1 : 1)
      else if (zoomTo && zooms.length > 1 && zooms.some(([z]) => z === zoomTo)) onZoom(zoomTo)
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
      <input id="v-find" ref={findRef} className="field" placeholder="Find a file" aria-keyshortcuts="/" value={find} onChange={(e) => setFind(e.target.value)} />
      {words && <p className="fnd">{counted(files.filter((f) => f.path.toLowerCase().includes(words)).length)}</p>}
      <FileTree
        files={files.filter((f) => !words || f.path.toLowerCase().includes(words))}
        allOpen={!!words}
        current={shown === 'file' ? file : null}
        startsOpen={startsOpen}
        note={counted}
        named={works ? (path) => works[path] : undefined}
        file={(f: DebriefFile, name) => (
          <button type="button" className="cv-file" title={f.path} aria-current={shown === 'file' && f.path === file} onClick={() => onFile(f.path)}>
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
                return <button key={z} type="button" aria-pressed={shown === z} aria-keyshortcuts={n} onClick={() => onZoom(z)}>{label}<Key k={n} /></button>
              })}
            </div>
          )}
          <span className="vw-t">
            {shown === 'file' && file && <><PathOf path={file} works={works} className="path" /> {meta && <span className="ct"><span className="add-i">{plus(meta.added)}</span> <span className="del-i">{minus(meta.removed)}</span></span>}</>}
            {shown === 'tree' && change && !nothing && <>{counted(change.files)} <span className="ct"><span className="add-i">{plus(change.added)}</span> <span className="del-i">{minus(change.removed)}</span></span></>}
          </span>
          {back && shown === 'file' && <button type="button" className="vb back" title={back.label} aria-keyshortcuts="b" onClick={back.go}>← {back.label}<Key k="b" /></button>}
          {!handover && <button type="button" className="vb" aria-keyshortcuts="f" onClick={() => onFull(!full)}>{full ? 'Back to reading' : 'Full width'}<Key k="f" /></button>}
        </div>
      </div>
      <div className="vw-b">
        {full && <nav className="rail" aria-label="Files">{tree_}</nav>}
        <div className="vw-s" ref={scroller}>
          {shown === 'tree' && !full && (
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
          {shown === 'tree' && full && file && (
            <div className="hunks"><FileRows from={from} local={local} path={file} ranges={null} hot={hot} refs={refs} note={note} onHover={onHover} onPin={onPin} /></div>
          )}
          {shown === 'file' && file && (
            <div className="hunks">
              <FileRows key={file} from={from} local={local} path={file} ranges={null} hot={hot} refs={refs} note={note} onHover={onHover} onPin={onPin} />
            </div>
          )}
          {shown === 'lines' && item && (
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
                      <button type="button" className="vb whole" aria-keyshortcuts="2" onClick={() => onFile(v.path, v.ranges[0]?.from)}>Whole file<Key k="2" /></button>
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
        <span className="grow" />
        <button type="button" className="vb" aria-keyshortcuts="l" onClick={onCopy}>{copied ? 'Copied' : 'Copy link'}<Key k="l" /></button>
      </div>
    </aside>
  )
}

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
