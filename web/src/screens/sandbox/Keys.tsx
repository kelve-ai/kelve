// The character's file (#/quarters/who), opened from the quarters: its
// prompts and the person's answers, in the frame (Frame.tsx), with each
// prompt and an answer for it in the legend beside it. It doesn't run:
// it's kept as it's written, and it's the character from then on.

import { useEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react'
import type { TaskView } from '../../api/types'
import { Editor, lineHTML, type Caret } from '../../editor/editor'
import { lex, namesOf, readLine, type Names } from '../../editor/lex'
import { frameNow, isFailing, keep, keptFor, onFailing, save, setFrame } from './data'
import { Frame } from './Frame'

/** Whether a file of prompts has an answer to any of them. */
function answers(text: string, names: Names): boolean {
  const raws = text.split('\n')
  return lex(text, names).some((l, i) => l.kind === 'key' && l.tokens.some((x) => x.kind === 'said' && raws[i].slice(x.start, x.end).trim()))
}

const touch = () => typeof matchMedia === 'function' && matchMedia('(hover: none)').matches

export function Keys({ t, example }: { t: TaskView; example?: boolean }) {
  const names = useMemo(() => namesOf(t), [t])
  const host = useRef<HTMLDivElement>(null)
  const ed = useRef<Editor | null>(null)
  const [answered, setAnswered] = useState(() => answers(keptFor(t).flow, names))
  const [legendOpen, setLegendOpen] = useState(false)
  const [caret, setCaret] = useState<Caret | null>(null)
  const [fold, setFold] = useState(() => frameNow().fold)
  const root = useRef<HTMLDivElement>(null)
  // A file that couldn't be kept says so, in one line, while it's tried again.
  const [unsaved, setUnsaved] = useState(isFailing)
  useEffect(() => onFailing(setUnsaved), [])

  useEffect(() => {
    if (!host.current) return
    const e = new Editor(host.current, {
      value: keptFor(t).flow,
      label: `${t.title}: the file`,
      rows: 9,
      lex: (text) => lex(text, names),
      change: (text) => {
        keep(t.id, { flow: text })
        save(t.id, text, example)
        const any = answers(text, names)
        keep(t.id, { done: any })
        setAnswered(any)
      },
      where: (c) => setCaret(c),
    })
    ed.current = e
    if (!touch()) e.focus('end')
    return () => {
      e.dispose()
      ed.current = null
    }
    // The editor is made once for the file; what it calls reads the latest through refs.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [t.id])

  /** A prompt from the legend: its line, or a new one for it at the end. */
  const put = (prompt: string) => {
    const e = ed.current
    if (!e) return
    const n = e.value.split('\n').findIndex((l) => l.trim().toLowerCase().startsWith(`${prompt.toLowerCase()}:`))
    if (n >= 0) return e.line(n)
    e.focus('end')
    e.insert(`${prompt}: `, true)
  }
  const hold = (e: { preventDefault: () => void }) => e.preventDefault()

  // The legend's pane folds, and the column beside the file is as wide as it's dragged.
  const foldLegend = (on: boolean) => {
    const next = { ...frameNow().fold, lg: on }
    setFold(next)
    setFrame({ fold: next })
  }
  const ibody = () => root.current?.querySelector<HTMLElement>('.ibody') ?? null
  const dragSide = (ev: ReactPointerEvent<HTMLDivElement>) => {
    const h = ev.currentTarget
    ev.preventDefault()
    h.setPointerCapture(ev.pointerId)
    h.classList.add('on')
    const move = (m: PointerEvent) => {
      const ib = ibody()
      if (!ib) return
      const b = ib.getBoundingClientRect()
      const w = Math.round(Math.max(280, Math.min(b.width * 0.62, b.right - m.clientX)))
      ib.style.setProperty('--sidew', `${w}px`)
      setFrame({ side: w })
    }
    const up = () => {
      h.classList.remove('on')
      h.removeEventListener('pointermove', move)
      h.removeEventListener('pointerup', up)
      h.removeEventListener('pointercancel', up)
    }
    h.addEventListener('pointermove', move)
    h.addEventListener('pointerup', up)
    h.addEventListener('pointercancel', up)
  }
  const side = (
    <>
      <div className="vsplit" role="separator" aria-orientation="vertical" onPointerDown={dragSide} onDoubleClick={() => { ibody()?.style.removeProperty('--sidew'); setFrame({ side: null }) }} />
      <aside className={`side${fold.lg ? ' nolg' : ''}`}>
        <div className={`pane lgp${fold.lg ? ' folded' : ''}`}>
          <h2>
            <button type="button" className="ph" aria-expanded={!fold.lg} onClick={() => foldLegend(!fold.lg)}>
              <span className="chev">›</span>
              {t.title}
            </button>
          </h2>
          <div className="pb lg">
            <div className="brief">
              <p>{t.brief}</p>
            </div>
            <div className="lgs">
              {t.prompts.map((p) => (
                <button
                  key={p.prompt}
                  type="button"
                  className="ins ex"
                  onMouseDown={hold}
                  onClick={() => put(p.prompt)}
                  dangerouslySetInnerHTML={{ __html: lineHTML(`${p.prompt}: ${p.answer}`, readLine(`${p.prompt}: ${p.answer}`, names)) }}
                />
              ))}
            </div>
            <a className="docs" href="https://github.com/kelve-ai/kelve/blob/main/docs/flows.md" target="_blank" rel="noopener">
              Docs
            </a>
          </div>
        </div>
      </aside>
    </>
  )
  return (
    <div className="app-frame" ref={root} style={{ display: 'contents' }}>
    <Frame t={t} areas={[]} tab="file" steps={false} example={example} side={side} legend={{ open: legendOpen, toggle: () => setLegendOpen(!legendOpen) }}>
      <section className="fcol" aria-label="The file">
        <div className="edh" ref={host} />
        <div className="wfoot">
          {unsaved && (
            <span className="unsaved" role="status">
              Not saved yet. Trying again.
            </span>
          )}
          <span className="gap" />
          {answered && (
            <button type="button" className="q" onClick={() => ed.current?.replace(t.start)}>
              Clear
            </button>
          )}
          {caret && <span className="pos">Ln {caret.n + 1}, Col {caret.col + 1}</span>}
        </div>
      </section>
    </Frame>
    </div>
  )
}
