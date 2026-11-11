// Home, while kelve's own model has a key (board Ways): the work your agent
// handed over last, "Look over what it decided" (↵) and "or answer its three
// questions" (Q). Once, quietly, how often it followed your rules. While the
// log is being found, it says so; with nothing handed over yet, it says what
// will show up here.

import { useMemo } from 'react'
import type { LogView } from '../../api/types'
import { exampleLog } from '../../example/persona'
import { count, inSentence, times } from '../../loop'
import { useLoad } from '../../useLoad'
import { useScreenKeys } from '../../ui/keys'
import { asOf, hrefTo } from './Bits'
import '../../styles/persona.css'

/** In the example: the work as `as=loop…` draws it, or nothing handed over. */
function exampleLatest(as: string | null): LogView | null {
  if (as === 'loop-empty') return null
  return exampleLog(as === 'loop-reading' ? 'reading' : as === 'loop-rules' ? 'rules' : null)
}

export function LoopHome({ example }: { example?: boolean }) {
  const as = example ? asOf() : null
  const loaded = useLoad<LogView | null>(example ? null : '/api/log', ['debriefs', 'opened', 'asks', 'persona'])
  const fixture = useMemo(() => (example ? exampleLatest(as) : undefined), [example, as])
  const log = example ? fixture : loaded.data
  const ready = !!log && log.state === 'ready'
  const questions = log?.questions ?? 0
  const go = (path: string) => {
    location.hash = hrefTo(path, example)
  }
  useScreenKeys((k) => {
    if (!log || !ready || k.writing) return false
    if (k.key === '↵') {
      go(`log/${log.handover}`)
      return true
    }
    if (k.key === 'q' && questions > 0) {
      go(`log/${log.handover}/questions`)
      return true
    }
    return false
  })

  if (log === undefined) {
    if (loaded.error) return <div className="s"><p className="s-quiet" role="alert">{loaded.error}</p></div>
    return <div className="s" aria-busy="true" />
  }
  if (log === null) {
    return (
      <div className="s" style={{ paddingTop: 160 }}>
        <h1 className="s-h">Nothing handed over yet</h1>
        <p className="s-quiet" style={{ margin: '18px 0 0' }}>When your agent hands work over, what it decided shows up here.</p>
      </div>
    )
  }
  const rules = log.requests.flatMap((r) => r.steps).filter((s) => s.step === 'decision' && s.fromRecord != null).length
  return (
    <div className="s" style={{ paddingTop: 72 }}>
      <h1 className="s-h">Your agent handed over {inSentence(log.title)}</h1>
      {!ready ? (
        <p className={log.said ? 's-quiet' : 's-faint'} style={{ margin: '22px 0 0' }} role="status">{log.said ?? 'Reading what your agent did.'}</p>
      ) : (
        <>
          {rules > 0 && <p className="s-quiet" style={{ margin: '10px 0 0' }}>It followed your rules {times(rules)}.</p>}
          <p style={{ margin: '22px 0 0' }}>
            <a className="s-go" href={hrefTo(`log/${log.handover}`, example)}>Look over what it decided<span className="s-k" aria-hidden="true">↵</span></a>
          </p>
          {questions > 0 && (
            <p style={{ margin: '6px 0 0' }}>
              <a className="s-go s-quiet" href={hrefTo(`log/${log.handover}/questions`, example)} aria-keyshortcuts="Q">or answer its {questions === 1 ? 'one question' : `${count(questions)} questions`}<span className="s-k" aria-hidden="true">Q</span></a>
            </p>
          )}
        </>
      )}
    </div>
  )
}
