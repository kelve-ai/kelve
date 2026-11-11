// Home, the one page (board Ways): the work your agent handed over last and
// its decision log, and the personas (LoopHome). Until kelve's own model has
// a key, home says one thing: that it needs one, with the way to Settings.

import { hrefOf } from '../routes'
import { useModelReady } from '../loop'
import { useScreenKeys } from '../ui/keys'
import { LoopHome } from './loop/LoopHome'
import '../styles/persona.css'

export function Home({ example }: { example?: boolean }) {
  const ready = useModelReady(example)
  if (ready === undefined) return <div className="s" aria-busy="true" />
  return ready ? <LoopHome example={example} /> : <NeedsKey example={example} />
}

/** With no key for kelve's model: what it's for, and the way to add one. */
function NeedsKey({ example }: { example?: boolean }) {
  const to = hrefOf('settings/model', example)
  useScreenKeys((k) => {
    if (k.writing || k.key !== '↵') return false
    location.hash = to
    return true
  })
  return (
    <div className="s" style={{ paddingTop: 160 }}>
      <h1 className="s-h">kelve needs a key for its model</h1>
      <p className="s-quiet" style={{ margin: '18px 0 0' }}>
        kelve reads what your agent did with a model of its own, on your Anthropic or OpenAI key. Add one in Settings, and what your agent decided shows up here as it hands work over.
      </p>
      <p style={{ margin: '22px 0 0' }}>
        <a className="s-go" href={to}>Add a key in Settings<span className="s-k" aria-hidden="true">↵</span></a>
      </p>
    </div>
  )
}
