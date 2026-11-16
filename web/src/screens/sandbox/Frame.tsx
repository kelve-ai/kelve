// The frame every task's file is shown in, and the character's: it fills
// the window under kelve's top line. Along its top, one bar: for a task,
// the path, which opens the explorer and folds it away; the file's tabs;
// and Run. Under it the explorer, when it's open; the file, or what stands
// in its place; and, when there's something to put there, the column
// beside it. The character's file is in no area: it has no path, and no
// explorer.

import { Key } from '../../ui/Key'
import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import type { AreaView, TaskView } from '../../api/types'
import { hrefOf } from '../../routes'
import { frameNow, setFrame } from './data'
import { Explorer, taskTree } from './Explorer'

const mac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent)

/** The key that runs a flow, as it's shown on Run. */
export const RUN_KEY = mac ? '⌘↵' : 'ctrl ↵'

export type Tab = 'file' | 'beside'

export function Frame({ t, areas, tab, steps, run, side, legend, example, children }: {
  t: TaskView
  areas: AreaView[]
  tab: Tab
  /** The flow has steps: there's something to set beside Standard Co.'s. */
  steps: boolean
  run?: { going: boolean; onRun: () => void }
  /** The column beside the file. */
  side?: ReactNode
  /** On a phone, the legend folds behind a button in the bar. */
  legend?: { open: boolean; toggle: () => void }
  example?: boolean
  children: ReactNode
}) {
  const [explorer, setOpen] = useState(() => frameNow().explorer)
  const open = explorer && !t.keys
  const el = useRef<HTMLElement>(null)
  // The frame runs from where it starts to the foot of the window.
  useLayoutEffect(() => {
    const fit = () => {
      const top = el.current ? el.current.getBoundingClientRect().top + window.scrollY : 64
      el.current?.style.setProperty('--ide-top', `${Math.round(top)}px`)
    }
    fit()
    window.addEventListener('resize', fit)
    return () => window.removeEventListener('resize', fit)
  }, [])
  const toggle = () => {
    setOpen(!open)
    setFrame({ explorer: !open })
  }
  const side0 = frameNow().side
  return (
    <article className="ide" aria-label={t.title} ref={el}>
      <div className="ibar">
        {!t.keys && (
          <button type="button" className="path" aria-expanded={open} onClick={toggle} aria-label={`${[t.area.title, t.theme.title].filter(Boolean).join(', ')}: show the files`}>
            <i className="xi" />
            <span>{t.area.title}</span>
            {t.theme.title && (
              <>
                <i className="sl">/</i>
                <span>{t.theme.title}</span>
              </>
            )}
          </button>
        )}
        <span className="tabs">
          <a className="tab" href={hrefOf(t.keys ? 'quarters/who' : `sim/${t.id}`, example)} aria-current={tab === 'file' ? 'page' : undefined}>
            {t.file}
          </a>
          {t.standard && (
            <a className={`tab${steps ? '' : ' off'}`} href={hrefOf(`sim/${t.id}/beside`, example)} aria-current={tab === 'beside' ? 'page' : undefined} aria-disabled={!steps || undefined}>
              Beside Standard Co.’s
            </a>
          )}
        </span>
        <span className="gap" />
        {legend && (
          <button type="button" className="lgb" aria-expanded={legend.open} onClick={legend.toggle}>
            Legend
          </button>
        )}
        {run && (
          <button type="button" className={`run${run.going ? ' going' : ''}`} onMouseDown={(e) => e.preventDefault()} onClick={run.onRun} aria-keyshortcuts={mac ? 'Meta+Enter' : 'Control+Enter'}>
            <i />
            <span>{run.going ? 'Skip' : 'Run'}</span>
            <Key k={RUN_KEY} />
          </button>
        )}
      </div>
      <div className={`ibody${open ? ' x' : ''}${side ? '' : ' solo'}${legend?.open ? ' lgopen' : ''}`} style={side && side0 ? ({ '--sidew': `${side0}px` } as React.CSSProperties) : undefined}>
        {open && <Explorer tree={taskTree(areas, t.id, example)} current={t.id} label="Tasks" find="Find a task" />}
        {children}
        {side}
      </div>
    </article>
  )
}
