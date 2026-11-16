// The sandbox's own page: its folders of tasks, as a file tree, with the
// title in a rail beside them. Nothing counts what's done.
//
// - A folder holds tasks and folders, as deep as you like. Clicking one
//   opens or closes it and makes it the folder you're in; a task, by its
//   file's name, opens it. An empty folder says so.
// - Rename a folder or a task in place: return keeps it, escape doesn't.
//   A task's name is its file's.
// - + New folder goes into the folder you're in, named in place.
// - Import takes task files into the folder you're in; dropping files or a
//   folder anywhere on the page does the same, or onto the folder they're
//   dropped on, a folder's own folders kept. A file kelve can't take is a
//   line under the folder it came into, with what isn't right and on
//   which line, until it's put right and imported again, or put away.
// - Drag a task or folder onto a folder to put it in, onto a row's top or
//   bottom half to put it above or below, or below the list to the top.
// - Export gives a folder as a zip of its task files, its folders kept.
// - See the format, in the top bar, opens what a task file is.

import { useEffect, useRef, useState, type DragEvent } from 'react'
import { onChange } from '../../api/client'
import type { ImportedFile, MoveWhere, NotImported, SandboxNode, SandboxView } from '../../api/types'
import { QUIET } from '../../editor/editor'
import { Loading } from '../../Loader'
import { hrefOf } from '../../routes'
import { InTop } from '../../ui/TopBar'
import { exportHref, frameNow, importFiles, move, newFolder, rename, sandbox, setFrame } from './data'
import { Format } from './Format'

/** What wouldn't come in, by the folder it came into (`top` for the top), kept while kelve is open in this tab. */
const problems = new Map<number | 'top', NotImported[]>()

/** Every node, with the folder it's in. */
function walk(nodes: SandboxNode[], fn: (n: SandboxNode, parent: SandboxNode | null) => void, parent: SandboxNode | null = null) {
  for (const n of nodes) {
    fn(n, parent)
    walk(n.kids, fn, n)
  }
}

function find(nodes: SandboxNode[], id: number | null): SandboxNode | null {
  let out: SandboxNode | null = null
  walk(nodes, (n) => {
    if (!out && n.id === id) out = n
  })
  return out
}

/** Every file a drop or a choice holds, folders read through, each by its path within what was chosen. */
async function filesOf(src: DataTransfer | FileList): Promise<ImportedFile[]> {
  const out: ImportedFile[] = []
  const read = async (f: File, path: string) => out.push({ path, text: await f.text() })
  type Entry = { isFile: boolean; isDirectory: boolean; name: string; file?: (ok: (f: File) => void, no: () => void) => void; createReader?: () => { readEntries: (ok: (es: Entry[]) => void, no: () => void) => void } }
  const through = (e: Entry, path: string): Promise<void> =>
    new Promise((done) => {
      if (e.isFile && e.file) e.file((f) => void read(f, `${path}${f.name}`).then(() => done()), () => done())
      else if (e.isDirectory && e.createReader) {
        const r = e.createReader()
        const all: Promise<void>[] = []
        const more = () =>
          r.readEntries(
            (es) => {
              if (!es.length) void Promise.all(all).then(() => done())
              else {
                es.forEach((x) => all.push(through(x, `${path}${e.name}/`)))
                more()
              }
            },
            () => done(),
          )
        more()
      } else done()
    })
  if ('items' in src && src.items) {
    const entries = Array.from(src.items)
      .map((i) => (i.kind === 'file' && 'webkitGetAsEntry' in i ? (i.webkitGetAsEntry() as Entry | null) : null))
      .filter((e): e is Entry => !!e)
    if (entries.length) {
      await Promise.all(entries.map((e) => through(e, '')))
      return out
    }
  }
  const list = 'files' in src ? src.files : src
  await Promise.all(Array.from(list).map((f) => read(f, f.webkitRelativePath || f.name)))
  return out
}

const chev = (
  <svg className="cv" width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
    <path d="M3 2l4 3-4 3" fill="none" stroke="currentColor" strokeWidth="1.4" />
  </svg>
)

/** In the example, what its address asks for: a file that wouldn't come in (`as=problem`), and the format open (`panel=format`). */
function asked(example?: boolean): { as: string | null; panel: string | null } {
  if (!example) return { as: null, panel: null }
  const q = new URLSearchParams(location.hash.split('?')[1] ?? '')
  return { as: q.get('as'), panel: q.get('panel') }
}

export function Tree({ example }: { example?: boolean }) {
  const [view, setView] = useState<SandboxView>()
  const [error, setError] = useState<string>()
  const [said, setSaid] = useState<string | null>(null)
  const [at, setAtNow] = useState<number | null>(() => frameNow().at)
  const [closed, setClosed] = useState<number[]>(() => frameNow().closed)
  const [naming, setNaming] = useState<number | null>(null)
  const [fmt, setFmt] = useState(() => asked(example).panel === 'format')
  const [, setShown] = useState(0)
  const drag = useRef<number | null>(null)
  const chooser = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLUListElement>(null)

  useEffect(() => {
    if (example && asked(example).as === 'problem')
      problems.set(5, [
        {
          file: 'rename-a-table.json',
          problem: { code: 'flow-not-a-list', line: 7, at: '/flow', says: 'The flow should be a list of lines, in square brackets.', fix: 'Write it as "flow": ["…", "…"], a line each.' },
        },
      ])
    const load = () => void sandbox().then(setView, (e: Error) => setError(e.message))
    load()
    return example ? undefined : onChange(['sandbox'], load)
  }, [example])

  const setAt = (id: number | null) => {
    setAtNow(id)
    setFrame({ at: id })
  }
  const open = (id: number, on: boolean) => {
    const next = on ? closed.filter((c) => c !== id) : [...new Set([...closed, id])]
    setClosed(next)
    setFrame({ closed: next })
  }
  /** What a change gave back, or why it couldn't be made. */
  const did = (p: Promise<SandboxView>) =>
    p.then(
      (v) => {
        setSaid(null)
        setView(v)
        return v
      },
      (e: Error) => {
        setSaid(e.message)
        return null
      },
    )

  // ---------------------------------------------------------------- importing

  const take = async (src: DataTransfer | FileList, into: number | null) => {
    const files = await filesOf(src)
    if (!files.length) return
    try {
      const r = await importFiles(into, files)
      // What came in now clears what didn't before, by its name.
      const key = into ?? 'top'
      const names = new Set(files.map((f) => f.path.split('/').pop()))
      const kept = (problems.get(key) ?? []).filter((p) => !names.has(p.file.split('/').pop()))
      problems.set(key, [...kept, ...r.problems])
      if (into !== null) open(into, true)
      setSaid(null)
      setView(r.sandbox)
      setShown((n) => n + 1)
    } catch (e) {
      setSaid((e as Error).message)
    }
  }

  // Files dropped anywhere else on the page go into the folder you're in.
  const atRef = useRef(at)
  atRef.current = at
  useEffect(() => {
    const files = (e: globalThis.DragEvent) => !drag.current && !!e.dataTransfer && Array.from(e.dataTransfer.types).includes('Files')
    const over = (e: globalThis.DragEvent) => {
      if (!files(e)) return
      e.preventDefault()
      document.body.classList.add('dropping')
    }
    const out = (e: globalThis.DragEvent) => {
      if (!e.relatedTarget) document.body.classList.remove('dropping')
    }
    const drop = (e: globalThis.DragEvent) => {
      document.body.classList.remove('dropping')
      if (!files(e) || !e.dataTransfer) return
      e.preventDefault()
      void take(e.dataTransfer, atRef.current)
    }
    window.addEventListener('dragover', over)
    window.addEventListener('dragleave', out)
    window.addEventListener('drop', drop)
    return () => {
      window.removeEventListener('dragover', over)
      window.removeEventListener('dragleave', out)
      window.removeEventListener('drop', drop)
      document.body.classList.remove('dropping')
    }
    // `take` reads what it needs as it runs.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  // ---------------------------------------------------------------- moving

  const clearDrop = () => list.current?.querySelectorAll('.drop-into, .drop-before, .drop-after').forEach((x) => x.classList.remove('drop-into', 'drop-before', 'drop-after'))
  const whereOn = (e: DragEvent, row: HTMLElement, folder: boolean, empty: boolean): MoveWhere => {
    const r = row.getBoundingClientRect()
    const y = (e.clientY - r.top) / r.height
    if (empty) return 'into'
    if (folder && y >= 0.3 && y < 0.75) return 'into'
    return y < 0.5 ? 'before' : 'after'
  }

  if (error) return <Loading error={error} />
  if (!view) return <Loading />
  const tree = view.tree
  const atNode = find(tree, at)
  const here = atNode && !atNode.task ? atNode : null

  const renameField = (n: SandboxNode) => {
    const done = (keep: boolean, value: string) => {
      setNaming(null)
      const v = value.trim()
      if (keep && v && v !== n.name) void did(rename(n.id, v))
    }
    return (
      <input
        className="trn"
        defaultValue={n.name}
        aria-label="Its name"
        autoFocus
        onFocus={(e) => e.currentTarget.select()}
        onKeyDown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault()
            done(true, e.currentTarget.value)
          }
          if (e.key === 'Escape') {
            e.preventDefault()
            e.stopPropagation()
            e.nativeEvent.stopImmediatePropagation()
            done(false, '')
          }
        }}
        onBlur={(e) => naming === n.id && done(true, e.currentTarget.value)}
        {...QUIET}
      />
    )
  }

  const rowDrag = (n: SandboxNode) => ({
    draggable: naming !== n.id,
    onDragStart: (e: DragEvent<HTMLDivElement>) => {
      drag.current = n.id
      e.dataTransfer.effectAllowed = 'move'
      e.dataTransfer.setData('text/plain', String(n.id))
      e.currentTarget.classList.add('dragging')
    },
    onDragEnd: (e: DragEvent<HTMLDivElement>) => {
      drag.current = null
      e.currentTarget.classList.remove('dragging')
      clearDrop()
    },
    onDragOver: (e: DragEvent<HTMLDivElement>) => {
      e.preventDefault()
      e.stopPropagation()
      clearDrop()
      e.currentTarget.classList.add(`drop-${whereOn(e, e.currentTarget, !n.task, false)}`)
    },
    onDrop: (e: DragEvent<HTMLDivElement>) => {
      e.preventDefault()
      e.stopPropagation()
      clearDrop()
      document.body.classList.remove('dropping')
      const where = whereOn(e, e.currentTarget, !n.task, false)
      const moving = drag.current
      drag.current = null
      if (moving !== null) {
        if (moving !== n.id) void did(move(moving, n.id, where)).then((v) => v && where === 'into' && open(n.id, true))
        return
      }
      // Files from outside: into this folder, or the folder this is in.
      let into: number | null = null
      if (!n.task && where === 'into') into = n.id
      else walk(tree, (x, p) => x.id === n.id && (into = p?.id ?? null))
      void take(e.dataTransfer, into)
    },
  })

  const problemsOf = (ps: NotImported[], d: number) => (
    <>
      {ps.map((p) => (
        <p key={p.file} className="err" style={{ '--d': d } as React.CSSProperties}>
          <b>
            {p.file}, line {p.problem.line}:
          </b>{' '}
          {p.problem.says} {p.problem.fix} Then import it again.{' '}
          <button
            type="button"
            className="lk"
            onClick={() => {
              for (const [k, v] of problems) problems.set(k, v.filter((x) => x !== p))
              setShown((x) => x + 1)
            }}
          >
            Put this away
          </button>
        </p>
      ))}
    </>
  )

  const node = (n: SandboxNode, d: number) => {
    const edit = naming === n.id
    const acts = !edit && (
      <span className="tacts">
        <button
          type="button"
          className="lk"
          onClick={(e) => {
            e.stopPropagation()
            setNaming(n.id)
          }}
        >
          Rename
        </button>
        {!n.task && (
          <a className="lk" href={example ? undefined : exportHref(n.id)} download onClick={(e) => e.stopPropagation()}>
            Export
          </a>
        )}
      </span>
    )
    if (n.task) {
      return (
        <li key={n.id} className="tn tt" role="treeitem">
          <div className="trw" style={{ '--d': d } as React.CSSProperties} {...rowDrag(n)}>
            <i className="ic" aria-hidden="true" />
            {edit ? (
              renameField(n)
            ) : (
              <a className="tnm" href={hrefOf(`sim/${encodeURIComponent(n.task)}`, example)} title={n.title ?? undefined}>
                {n.name}
              </a>
            )}
            {acts}
          </div>
        </li>
      )
    }
    const isOpen = !closed.includes(n.id)
    const ps = problems.get(n.id) ?? []
    return (
      <li key={n.id} className={`tn tf${isOpen ? ' open' : ''}${at === n.id ? ' sel' : ''}`} role="treeitem" aria-expanded={isOpen}>
        <div
          className="trw"
          style={{ '--d': d } as React.CSSProperties}
          {...rowDrag(n)}
          onClick={(e) => {
            if ((e.target as HTMLElement).closest('input, .tacts')) return
            e.stopPropagation()
            if (at === n.id) open(n.id, !isOpen)
            else {
              setAt(n.id)
              open(n.id, true)
            }
          }}
        >
          {chev}
          {edit ? (
            renameField(n)
          ) : (
            <button type="button" className="tnm" aria-expanded={isOpen}>
              {n.name}
            </button>
          )}
          {acts}
        </div>
        {problemsOf(ps, d + 1)}
        {isOpen && (
          <ul role="group">
            {n.kids.length ? (
              n.kids.map((k) => node(k, d + 1))
            ) : (
              <li className="tn empty">
                <div
                  className="trw"
                  style={{ '--d': d + 1 } as React.CSSProperties}
                  onDragOver={(e) => {
                    e.preventDefault()
                    e.stopPropagation()
                    clearDrop()
                    e.currentTarget.classList.add('drop-into')
                  }}
                  onDrop={(e) => {
                    e.preventDefault()
                    e.stopPropagation()
                    clearDrop()
                    document.body.classList.remove('dropping')
                    const moving = drag.current
                    drag.current = null
                    if (moving !== null) void did(move(moving, n.id, 'into'))
                    else void take(e.dataTransfer, n.id)
                  }}
                >
                  Empty
                </div>
              </li>
            )}
          </ul>
        )}
      </li>
    )
  }

  return (
    <section className="pg" aria-label="Sandbox">
      <InTop at="acts">
        <button type="button" className="hd-act" onClick={() => setFmt(true)}>
          See the format
        </button>
      </InTop>
      <header className="pg-rail">
        <h1>Sandbox</h1>
      </header>
      <div
        className="pg-body"
        onClick={(e) => {
          if (!(e.target as HTMLElement).closest('.tn, .tbar, .err')) setAt(null)
        }}
        onDragOver={(e) => {
          if (drag.current === null) return
          e.preventDefault()
          clearDrop()
        }}
        onDrop={(e) => {
          // Below the list: to the top.
          const moving = drag.current
          if (moving === null) return
          e.preventDefault()
          e.stopPropagation()
          drag.current = null
          void did(move(moving, null, 'into'))
        }}
      >
        <p className="tbar">
          <button
            type="button"
            className="lk"
            title={here ? `In ${here.name}` : 'At the end'}
            onClick={() => {
              const before = new Set<number>()
              walk(tree, (n) => before.add(n.id))
              void did(newFolder('New folder', here?.id ?? null)).then((v) => {
                if (!v) return
                let made: number | null = null
                walk(v.tree, (n) => {
                  if (!n.task && !before.has(n.id)) made = n.id
                })
                if (here) open(here.id, true)
                setNaming(made)
              })
            }}
          >
            + New folder
          </button>
          <button type="button" className="lk" title={here ? `Into ${here.name}` : 'At the end'} onClick={() => chooser.current?.click()}>
            Import
          </button>
          <input
            ref={chooser}
            type="file"
            multiple
            accept=".json,application/json"
            hidden
            aria-label="Task files to import"
            {...QUIET}
            onChange={(e) => {
              const fs = e.currentTarget.files
              if (fs?.length) void take(fs, here?.id ?? null)
              e.currentTarget.value = ''
            }}
          />
        </p>
        {said && (
          <p className="tree-said" role="alert">
            {said}
          </p>
        )}
        {problemsOf(problems.get('top') ?? [], 0)}
        <ul className="tree" role="tree" aria-label="Folders and tasks" ref={list}>
          {tree.map((n) => node(n, 0))}
        </ul>
      </div>
      {fmt && <Format onClose={() => setFmt(false)} />}
    </section>
  )
}
