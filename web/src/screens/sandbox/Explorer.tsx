// The explorer: what a code editor has down its side. In the sandbox an
// area is a folder, a theme in it is a folder, and a task is a file; in the
// log a day is a folder and a session is a file. It holds a couple of
// hundred files: only the folder the open file is in (and the one with the
// next thing to do) starts open; one box at its head finds a file by
// typing, across every folder; and a row is one line, the file's name.
//
//   the mark before a name   a filled square: done. A hollow one: there to do. A red arrow: the next
//                            thing to do in its area. A red square: a session kelve reminded. None,
//                            and the name faint: not made yet.
//   the ticks after a name   a task's size: one, two or three.
//   "next", on an area       opens the next thing to do there, without reading the list.

import { useEffect, useRef, useState, type KeyboardEvent } from 'react'
import type { AreaView, SessionRow, Size } from '../../api/types'
import { QUIET } from '../../editor/editor'
import { hrefOf } from '../../routes'
import { day } from '../rooms'
import { frameNow, isDone, nextIn, opens, setFrame } from './data'

/** A file in the explorer: a task, or a session. */
export type XFile = { id: string; name: string; title: string; path: string; href: string | null; mark: string; size?: Size; words: string }

/** A folder of folders of files (an area and its themes), or of files (a day). */
export type XGroup = {
  key: string
  title: string
  /** The open file is in it. */
  has: boolean
  next?: { href: string; title: string }
  subs: Array<{ key: string; title: string; open: boolean; files: XFile[] } | { key: null; files: XFile[] }>
}

/** The sandbox's areas, as folders. */
export function taskTree(areas: AreaView[], current: string, example?: boolean): XGroup[] {
  const stem = (f: string) => f.replace(/\.(flow|txt)$/, '')
  return areas.map((a) => {
    const nx = nextIn(a)
    return {
      key: a.id,
      title: a.title,
      has: a.themes.some((th) => th.tasks.some((t) => t.id === current)),
      next: nx && nx.id !== current ? { href: hrefOf(`sim/${nx.id}`, example), title: nx.title } : undefined,
      subs: a.themes.map((th) => ({
        key: `${a.id}/${th.id}`,
        title: th.title,
        open: th.tasks.some((t) => t.id === current) || (!!nx && th.tasks.includes(nx)),
        files: th.tasks.map((t) => {
          const can = opens(t, a)
          return {
            id: t.id,
            name: stem(t.file),
            title: t.title,
            path: `${a.title} / ${th.title}`,
            href: can ? hrefOf(`sim/${t.id}`, example) : null,
            mark: !can ? 'none' : isDone(t.id) ? 'done' : nx?.id === t.id ? 'next' : 'open',
            size: t.size,
            words: `${t.title} ${t.file} ${th.title} ${a.title} ${t.brief}`,
          }
        }),
      })),
    }
  })
}

/** The log's sessions, a folder for each day, the latest first. */
export function sessionTree(sessions: SessionRow[], current: string, example?: boolean): XGroup[] {
  const days: XGroup[] = []
  for (const s of sessions) {
    const d = day(s.started)
    let g = days.find((x) => x.title === d)
    if (!g) days.push((g = { key: `log/${d}`, title: d, has: false, subs: [{ key: null, files: [] }] }))
    g.has ||= s.id === current
    g.subs[0].files.push({
      id: s.id,
      name: s.title,
      title: s.title,
      path: d,
      href: hrefOf(`log/${encodeURIComponent(s.id)}`, example),
      mark: s.reminders > 0 ? 'rem' : 'open',
      words: `${s.title} ${d} ${s.agent}`,
    })
  }
  return days
}

/** How far each explorer's list was scrolled, kept as files open. */
const scrolled: Record<string, number> = {}

export function Explorer({ tree, current, label, find: placeholder }: { tree: XGroup[]; current: string; label: 'Tasks' | 'Sessions'; find: string }) {
  const [q, setQ] = useState('')
  const [folds, setFolds] = useState(() => frameNow().folds)
  const list = useRef<HTMLDivElement>(null)
  const find = useRef<HTMLInputElement>(null)
  useEffect(() => {
    const l = list.current
    if (!l) return
    l.scrollTop = scrolled[label] ?? 0
    const cur = l.querySelector<HTMLElement>('[aria-current="page"]')
    if (cur && (cur.offsetTop < l.scrollTop || cur.offsetTop > l.scrollTop + l.clientHeight - 30)) l.scrollTop = Math.max(0, cur.offsetTop - 80)
  }, [label])
  const fold = (key: string, open: boolean) => {
    const next = { ...folds, [key]: open }
    setFolds(next)
    setFrame({ folds: next })
  }
  const row = (f: XFile, withPath = false) => {
    const inner = (
      <>
        <i className={`xm ${f.mark}`} />
        <span className="xn">{f.name}</span>
        {withPath && <span className="xp">{f.path}</span>}
        {f.size && <i className={`sz ${f.size}`} />}
      </>
    )
    return f.href ? (
      <a key={f.id} className="xf" href={f.href} title={f.title} aria-current={f.id === current ? 'page' : undefined}>
        {inner}
      </a>
    ) : (
      <span key={f.id} className="xf no" title={f.title}>
        {inner}
      </span>
    )
  }
  const words = q.trim().toLowerCase().split(/\s+/).filter(Boolean)
  // Found by typing, across every folder: those that can be opened first.
  const hits = words.length
    ? tree
        .flatMap((g) => g.subs.flatMap((s) => s.files))
        .filter((f) => words.every((w) => f.words.toLowerCase().includes(w)))
        .sort((a, b) => Number(!!b.href) - Number(!!a.href))
        .slice(0, 60)
    : null
  const keys = (e: KeyboardEvent<HTMLInputElement>) => {
    e.stopPropagation()
    if (e.key === 'Enter') {
      e.preventDefault()
      const a = list.current?.querySelector<HTMLAnchorElement>('a.xf')
      if (a && q.trim()) a.click()
    } else if (e.key === 'Escape') {
      e.preventDefault()
      if (q) setQ('')
      else find.current?.blur()
    } else if (e.key === 'ArrowDown') {
      const a = list.current?.querySelector<HTMLElement>('a.xf, .xt')
      if (a) {
        e.preventDefault()
        a.focus()
      }
    }
  }
  // Up and down the rows, as in any list of files.
  const move = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
    const rows = Array.from(list.current?.querySelectorAll<HTMLElement>('a.xf, .xt') ?? [])
    const i = rows.indexOf(document.activeElement as HTMLElement)
    if (i < 0) return
    e.preventDefault()
    e.stopPropagation()
    const n = rows[i + (e.key === 'ArrowDown' ? 1 : -1)]
    if (n) n.focus()
    else if (e.key === 'ArrowUp') find.current?.focus()
  }
  return (
    <aside className="exp" aria-label={label}>
      <div className="xq">
        <input ref={find} type="text" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={keys} placeholder={placeholder} aria-label={placeholder} {...QUIET} />
      </div>
      <div className="xb" ref={list} onScroll={(e) => (scrolled[label] = e.currentTarget.scrollTop)} onKeyDown={move}>
        {hits ? (
          hits.length ? hits.map((f) => row(f, true)) : <p className="xnone">Nothing</p>
        ) : (
          tree.map((g, gi) => {
            const open = folds[g.key] ?? (g.has || (!current && gi === 0))
            return (
              <div key={g.key} className="xg">
                <div className="xh">
                  <button type="button" className="xt" aria-expanded={open} onClick={() => fold(g.key, !open)}>
                    <span className="chev">›</span>
                    {g.title}
                  </button>
                  {g.next && (
                    <a className="xnext" href={g.next.href} aria-label={`Next: ${g.next.title}`}>
                      next
                    </a>
                  )}
                </div>
                {open &&
                  g.subs.map((sub) => {
                    if (sub.key === null) return sub.files.map((f) => row(f))
                    const o2 = folds[sub.key] ?? sub.open
                    return (
                      <div key={sub.key} className="xs">
                        <button type="button" className="xt t2" aria-expanded={o2} onClick={() => fold(sub.key, !o2)}>
                          <span className="chev">›</span>
                          {sub.title}
                        </button>
                        {o2 && sub.files.map((f) => row(f))}
                      </div>
                    )
                  })}
              </div>
            )
          })
        )}
      </div>
    </aside>
  )
}
