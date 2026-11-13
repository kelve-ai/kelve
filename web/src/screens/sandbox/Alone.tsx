// Dot writes one alone: a task it hasn't seen, written from what it's
// learnt, by kelve's model on the person's key. Before: the brief, and
// Start. After: Dot's flow beside Standard's, and "Was that you?",
// answered by "That's mine", which makes it theirs to open and run, or by
// writing it again.

import { Key } from '../../ui/Key'
import { useEffect, useState } from 'react'
import type { AreaView, BesideRow, TaskView } from '../../api/types'
import { Loader } from '../../Loader'
import { useScreenKeys } from '../../ui/keys'
import { alone, beside, keep, keptFor, needsKey, save } from './data'
import { Diff } from './Beside'
import { Frame } from './Frame'
import { NeedsKey } from '../../ui/NeedsKey'

export function Alone({ t, areas, example, mine: made }: { t: TaskView; areas: AreaView[]; example?: boolean; mine: () => void }) {
  const [flow, setFlow] = useState<string | null>(t.dot)
  const [rows, setRows] = useState<BesideRow[]>()
  const [state, setState] = useState<'ready' | 'writing' | 'key'>('ready')
  const [said, setSaid] = useState<string>()
  const start = () => {
    if (state === 'writing') return
    setState('writing')
    setSaid(undefined)
    alone(t.id, example).then(
      (f) => {
        setFlow(f)
        setState('ready')
      },
      (e: Error) => {
        setState(needsKey(e) ? 'key' : 'ready')
        if (!needsKey(e)) setSaid(e.message)
      },
    )
  }
  // Dot's flow beside Standard's.
  useEffect(() => {
    if (flow) beside(t.id, flow, example).then((v) => setRows(v.rows), (e: Error) => setSaid(e.message))
  }, [t.id, flow, example])
  /** Dot's flow, made theirs: it opens in the file, to run. */
  const mine = () => {
    if (!flow) return
    keptFor(t)
    keep(t.id, { flow })
    save(t.id, flow, example)
    made()
  }
  useScreenKeys((k) => {
    if (k.key !== '↵' || k.writing || state === 'key') return false
    if (flow) mine()
    else start()
    return true
  })
  return (
    <Frame t={t} areas={areas} tab="file" steps={false} example={example}>
      <section className="fcol" aria-label={t.title}>
        <div className="scroll">
          {flow ? (
            <>
              {rows ? <Diff t={t} rows={rows} dot example={example} /> : <Loader label="Loading" />}
              <div className="fin">
                <h2 className="was">Was that you?</h2>
                <p className="acts">
                  <button type="button" className="btn btn-p" onClick={mine}>
                    That’s mine<Key k="↵" />
                  </button>
                  <button type="button" className="btn btn-g" onClick={start} disabled={state === 'writing'}>
                    Again
                  </button>
                </p>
              </div>
            </>
          ) : (
            <div className="pre2">
              <div className="brief">
                <p>{t.brief}</p>
                <p className="lq">
                  <b>{t.who}</b>“{t.ask}”
                </p>
              </div>
              <div className="acts">
                {state === 'writing' ? (
                  <Loader size="small" label="Writing" />
                ) : (
                  <button type="button" className="btn btn-p" onClick={start}>
                    Start<Key k="↵" />
                  </button>
                )}
              </div>
              {state === 'key' && <NeedsKey what="Writing it" kept={start} />}
              {said && <p className="said" role="status">{said}</p>}
            </div>
          )}
        </div>
      </section>
    </Frame>
  )
}
