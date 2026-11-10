// Files as they sit in their folders, as an editor's explorer shows them:
// each folder inside its parent, one name a row, folders first. Folders with
// nothing in them but one folder share its row (`crates/server/src`), so
// deep paths don't step the names off the side; a name too long for its row
// loses its middle, never its end, and says itself whole on hover. A debrief
// and work handed over list files this way.

import { type ReactNode, useEffect, useState } from 'react'

export type Dir<F> = { name: string; path: string; dirs: Map<string, Dir<F>>; files: F[] }

/** The folders and files as a tree. */
export function tree<F extends { path: string }>(files: F[]): Dir<F> {
  const root: Dir<F> = { name: '', path: '', dirs: new Map(), files: [] }
  for (const f of files) {
    const parts = f.path.split('/')
    let at = root
    for (let i = 0; i < parts.length - 1; i++) {
      const path = parts.slice(0, i + 1).join('/')
      let next = at.dirs.get(parts[i])
      if (!next) at.dirs.set(parts[i], (next = { name: parts[i], path, dirs: new Map(), files: [] }))
      at = next
    }
    at.files.push(f)
  }
  return root
}

/** Each by name; tooling's dot-folders last. */
export const byName = (a: string, b: string) => Number(a.startsWith('.')) - Number(b.startsWith('.')) || a.localeCompare(b)

const dirsOf = <F,>(dir: Dir<F>) => [...dir.dirs.values()].sort((a, b) => byName(a.name, b.name))
const filesOf = <F extends { path: string }>(dir: Dir<F>) => [...dir.files].sort((a, b) => byName(a.path, b.path))

/** Every file, in the order the tree lists them. */
export function inOrder<F extends { path: string }>(dir: Dir<F>): F[] {
  return [...dirsOf(dir).flatMap((d) => inOrder(d)), ...filesOf(dir)]
}

/** Every folder under `dir`. */
const allDirs = <F,>(dir: Dir<F>): Dir<F>[] => [...dir.dirs.values()].flatMap((d) => [d, ...allDirs(d)])

/** How many files a folder holds, all the way down, with those not listed. */
function counted<F>(dir: Dir<F>, more: Record<string, number>): number {
  return dir.files.length + (more[dir.path] ?? 0) + [...dir.dirs.values()].reduce((n, d) => n + counted(d, more), 0)
}

/** How much of a name's end stays when its row is too narrow for all of it: with a file's ending, enough to tell it by. */
const END = 8
/** The least of its start there is to give way: with fewer letters before its end, a name is cut at the end instead. */
const START = 4
/** The longest last folder that stays whole, of folders sharing a row. */
const LAST = 16

/** A name, or a path of folders, in two halves: the first gives way when the row is narrow, the end stays. */
export function halves(name: string): [string, string] {
  const slash = name.lastIndexOf('/')
  // Folders sharing a row: the last one stays whole, when it's short enough to.
  if (slash >= START && name.length - slash <= LAST) return [name.slice(0, slash), name.slice(slash)]
  if (name.length < START + END) return [name, '']
  return [name.slice(0, -END), name.slice(-END)]
}

/** A name that loses its middle when there's no room for all of it. It's read out whole, as one name: the halves are only how it's drawn. */
function Name({ name, className }: { name: string; className: string }) {
  const [start, end] = halves(name)
  if (!end) return <span className={className}>{name}</span>
  return (
    <span className={`${className} ft-n`}>
      <span className="sr-only">{name}</span>
      <span className="ft-n-a" aria-hidden="true">{start}</span>
      <span className="ft-n-z" aria-hidden="true"><span>{end}</span></span>
    </span>
  )
}

type Props<F> = {
  files: F[]
  /** A file's row, around its name. */
  file: (f: F, name: ReactNode) => ReactNode
  /** Whether a folder starts open, by its path. */
  startsOpen?: (path: string) => boolean
  /** Open everything, whatever was closed: while finding a file. */
  allOpen?: boolean
  /** The file being looked at: its folders open as it's reached. */
  current?: string | null
  /** Files in a folder that aren't listed, by the folder's path; the top folder's is ''. */
  more?: Record<string, number>
  /** What a folder's row says of how many files it holds. */
  note?: (count: number) => string
  /** A folder's name as it reads, by its path: a piece of work's title, in the day's sitting. */
  named?: (path: string) => string | undefined
}

export function FileTree<F extends { path: string }>({ files, file, startsOpen, allOpen, current, more = {}, note, named }: Props<F>) {
  const root = tree(files)
  const [closed, setClosed] = useState<ReadonlySet<string>>(() => new Set(startsOpen ? allDirs(root).map((d) => d.path).filter((p) => !startsOpen(p)) : []))
  useEffect(() => {
    if (!current) return
    setClosed((was) => {
      const left = [...was].filter((p) => !current.startsWith(`${p}/`))
      return left.length === was.size ? was : new Set(left)
    })
  }, [current])

  const toggle = (path: string) =>
    setClosed((was) => {
      const next = new Set(was)
      if (!next.delete(path)) next.add(path)
      return next
    })

  /** The folder a row is for, and the name it reads by: with each folder that holds only one folder, down to the one that holds more, as one path. A folder with a name of its own, as a piece of work's, keeps its row. */
  const chain = (top: Dir<F>): { d: Dir<F>; name: string } => {
    let d = top
    let name = top.name
    while (d.files.length === 0 && d.dirs.size === 1 && !(more[d.path] ?? 0) && !named?.(d.path)) {
      const [only] = d.dirs.values()
      if (named?.(only.path)) break
      d = only
      name = `${name}/${only.name}`
    }
    return { d, name }
  }

  const list = (dir: Dir<F>): ReactNode => (
    <ul className="ft-list">
      {dirsOf(dir).map((top) => {
        const { d, name } = chain(top)
        const open = allOpen || !closed.has(d.path)
        return (
          <li key={d.path}>
            <button type="button" className="ft-dir" title={d.path} aria-expanded={open} onClick={() => toggle(d.path)}>
              <svg className="ft-chev" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" style={{ transform: open ? 'rotate(90deg)' : undefined }}>
                <path d="m9 6 6 6-6 6" />
              </svg>
              <svg className="ft-icon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2.5h8.5A1.5 1.5 0 0 1 21 9v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18Z" />
              </svg>
              {named?.(d.path) ? <span className="ft-dir-n">{named(d.path)}</span> : <Name name={name} className="ft-dir-n" />}
              {note && <span className="ft-note">{note(counted(d, more))}</span>}
            </button>
            {open && list(d)}
          </li>
        )
      })}
      {filesOf(dir).map((f) => (
        <li key={f.path}>
          {file(
            f,
            <span className="ft-name">
              <svg className="ft-icon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M14 3H7a1.5 1.5 0 0 0-1.5 1.5v15A1.5 1.5 0 0 0 7 21h10a1.5 1.5 0 0 0 1.5-1.5V7.5Z" />
                <path d="M14 3v4.5h4.5" />
              </svg>
              <Name name={f.path.split('/').pop() ?? f.path} className="ft-file-n" />
            </span>,
          )}
        </li>
      ))}
      {(more[dir.path] ?? 0) > 0 && <li className="ft-more">{more[dir.path]} more</li>}
    </ul>
  )

  return <div className="ft">{list(root)}</div>
}
