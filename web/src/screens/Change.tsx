// Work handed over with no question (board DebriefTeachNoDebrief): the
// viewer, as the whole page, and a way to ask about it anyway. Work with a
// debrief is its question's page now, so an old address leads there.

import { useEffect, useMemo, useState } from 'react'
import { post } from '../api/client'
import type { DebriefChangeView } from '../api/types'
import { exampleChange } from '../example/debriefs'
import { hrefOf } from '../routes'
import { useLoad } from '../useLoad'
import { filesInOrder, type Hot, Viewer } from './Viewer'

const fileParam = () => new URLSearchParams(location.hash.split('?')[1] ?? '').get('file')

export function Change({ id, example, handover }: {
  id: string
  example?: boolean
  /** Work handed over with no debrief: `id` is the handover's. */
  handover?: boolean
}) {
  // With a debrief, the work is its question.
  useEffect(() => {
    if (!handover) location.replace(hrefOf(`q/${id}`, example))
  }, [id, example, handover])
  return handover ? <Handed id={id} example={example} /> : null
}

function Handed({ id, example }: { id: string; example?: boolean }) {
  const local = example || id === 'example'
  const from = `/api/handovers/${id}`
  const loaded = useLoad<DebriefChangeView>(local ? null : `${from}/change`, ['debriefs'])
  const change = local ? exampleChange(id) : loaded.data
  const files = useMemo(() => filesInOrder(change), [change])
  const [chosen, setChosen] = useState<string | null>(fileParam)
  const [copied, setCopied] = useState(false)
  const [asking, setAsking] = useState(false)
  // A line gone to, as a name's definition: it has the bar.
  const [hot, setHot] = useState<Hot | null>(null)
  const file = chosen ?? files[0]?.path ?? null
  const pick = (p: string) => {
    setHot(null)
    setChosen(p)
    history.replaceState(null, '', `${location.hash.split('?')[0]}?file=${encodeURIComponent(p)}`)
  }
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.key !== '[' && e.key !== ']') return
      if (e.metaKey || (e.ctrlKey && !e.altKey) || e.defaultPrevented) return
      if (e.target instanceof Element && e.target.closest('input, textarea, select, [contenteditable="true"]')) return
      e.preventDefault()
      const at = files.findIndex((f) => f.path === file)
      const next = files[(at + (e.key === '[' ? -1 : 1) + files.length) % files.length]
      if (next) pick(next.path)
    }
    window.addEventListener('keydown', on)
    return () => window.removeEventListener('keydown', on)
  }, [files, file])
  if (!change) {
    if (loaded.error) return <p className="cv-error" role="alert">{loaded.error}</p>
    return <div className="cv" aria-busy="true" />
  }
  return (
    <div className="dt handover">
      <Viewer
        from={from}
        local={!!local}
        handover
        change={change}
        item={null}
        hot={hot}
        refs={[]}
        zoom="file"
        file={file}
        full
        drawer
        head={
          <div className="hand">
            <div className="hand-t">
              <a className="lk" href={hrefOf('', example)}>← Back to home</a>
              <h1>{change.title}</h1>
            </div>
            <div className="ag"><div className="say-line"><span>{change.files === 0 ? 'Nothing has changed, so there’s nothing to ask about.' : 'It was small, so kelve didn’t ask about it.'}</span></div></div>
            {change.files > 0 && (
              <button
                type="button"
                className="pa strong"
                disabled={asking}
                onClick={() => {
                  setAsking(true)
                  void post<{ id: string }>(`${from}/debrief`).then((d) => { location.hash = hrefOf(`q/${d.id}`, example) }).finally(() => setAsking(false))
                }}
              >
                Ask about it
              </button>
            )}
          </div>
        }
        onZoom={() => {}}
        onFile={(p, line) => {
          pick(p)
          if (line) setHot({ path: p, from: line, to: line })
        }}
        onFull={() => {}}
        onDrawer={() => {}}
        onStep={(by) => {
          const at = files.findIndex((f) => f.path === file)
          const next = files[(at + by + files.length) % files.length]
          if (next) pick(next.path)
        }}
        onHover={() => {}}
        onPin={() => {}}
        onCopy={() => {
          void navigator.clipboard?.writeText(location.href).then(() => {
            setCopied(true)
            setTimeout(() => setCopied(false), 1600)
          }, () => {})
        }}
        copied={copied}
      />
    </div>
  )
}
