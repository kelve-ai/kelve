// The explorer: what a code editor has down its side. An area is a folder,
// a theme in it is a folder, a task is a file. It holds a couple of hundred
// files: only the folder the open file is in (and the one with the next
// thing to do) starts open; one box at its head finds a file by typing,
// across every folder; and a row is one line, the file's name.
//
//   the mark before a name   a filled square: done. A hollow one: there to do. A red arrow: the next
//                            thing to do in its area. None, and the name faint: not made yet.
//   the ticks after a name   its size: one, two or three.
//   "next", on an area       opens the next thing to do there, without reading the list.

import { useEffect, useRef, useState, type KeyboardEvent } from 'react'
import type { AreaView, TaskItem } from '../../api/types'
import { QUIET } from '../../editor/editor'
import { hrefOf } from '../../routes'
import { frameNow, isDone, nextIn, opens, setFrame } from './data'

type File = { t: TaskItem; area: AreaView; path: string; href: string | null; mark: string }

/** How far the list was scrolled, kept as files open. */
let scrolled = 0

const stem = (f: string) => f.replace(/\.(flow|txt)$/, '')

export function Explorer({ areas, current, example }: { areas: AreaView[]; current: string; example?: boolean }) {
  const [q, setQ] = useState('')
  const [folds, setFolds] = useState(() => frameNow().folds)
  const list = useRef<HTMLDivElement>(null)
  const find = useRef<HTMLInputElement>(null)
  const fileOf = (t: TaskItem, area: AreaView, theme: string, next: TaskItem | null): File => {
    const can = opens(t, area)
    return {
      t,
      area,
      path: `${area.title} / ${theme}`,
      href: can ? hrefOf(`sim/${t.id}`, example) : null,
      mark: !can ? 'none' : isDone(t.id) ? 'done' : next?.id === t.id ? 'next' : 'open',
    }
  }
  useEffect(() => {
    const l = list.current
    if (!l) return
    l.scrollTop = scrolled
    const cur = l.querySelector<HTMLElement>('[aria-current="page"]')
    if (cur && (cur.offsetTop < l.scrollTop || cur.offsetTop > l.scrollTop + l.clientHeight - 30)) l.scrollTop = Math.max(0, cur.offsetTop - 80)
  }, [])
  const fold = (key: string, open: boolean) => {
    const next = { ...folds, [key]: open }
    setFolds(next)
    setFrame({ folds: next })
  }
  const row = (f: File, withPath = false) => {
    const inner = (
      <>
        <i className={`xm ${f.mark}`} />
        <span className="xn">{stem(f.t.file)}</span>
        {withPath && <span className="xp">{f.path}</span>}
        <i className={`sz ${f.t.size}`} />
      </>
    )
    return f.href ? (
      <a key={f.t.id} className="xf" href={f.href} title={f.t.title} aria-current={f.t.id === current ? 'page' : undefined}>
        {inner}
      </a>
    ) : (
      <span key={f.t.id} className="xf no" title={f.t.title}>
        {inner}
      </span>
    )
  }
  const words = q.trim().toLowerCase().split(/\s+/).filter(Boolean)
  // Found by typing, across every folder: those that can be opened first.
  const hits = words.length
    ? areas
        .flatMap((a) => {
          const nx = nextIn(a)
          return a.themes.flatMap((th) => th.tasks.map((t) => fileOf(t, a, th.title, nx)))
        })
        .filter((f) => words.every((w) => `${f.t.title} ${f.t.file} ${f.path} ${f.t.brief}`.toLowerCase().includes(w)))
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
    <aside className="exp" aria-label="Tasks">
      <div className="xq">
        <input ref={find} type="text" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={keys} placeholder="Find a task" aria-label="Find a task" {...QUIET} />
      </div>
      <div className="xb" ref={list} onScroll={(e) => (scrolled = e.currentTarget.scrollTop)} onKeyDown={move}>
        {hits ? (
          hits.length ? hits.map((f) => row(f, true)) : <p className="xnone">Nothing</p>
        ) : (
          areas.map((a, ai) => {
            const nx = nextIn(a)
            const has = a.themes.some((th) => th.tasks.some((t) => t.id === current))
            const open = folds[a.id] ?? (has || (!current && ai === 0))
            return (
              <div key={a.id} className="xg">
                <div className="xh">
                  <button type="button" className="xt" aria-expanded={open} onClick={() => fold(a.id, !open)}>
                    <span className="chev">›</span>
                    {a.title}
                  </button>
                  {nx && nx.id !== current && (
                    <a className="xnext" href={hrefOf(`sim/${nx.id}`, example)} aria-label={`Next: ${nx.title}`}>
                      next
                    </a>
                  )}
                </div>
                {open &&
                  a.themes.map((th) => {
                    const key = `${a.id}/${th.id}`
                    const o2 = folds[key] ?? (th.tasks.some((t) => t.id === current) || (!!nx && th.tasks.includes(nx)))
                    return (
                      <div key={key} className="xs">
                        <button type="button" className="xt t2" aria-expanded={o2} onClick={() => fold(key, !o2)}>
                          <span className="chev">›</span>
                          {th.title}
                        </button>
                        {o2 && th.tasks.map((t) => row(fileOf(t, a, th.title, nx)))}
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
