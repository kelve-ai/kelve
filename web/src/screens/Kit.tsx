// Every control kelve's screens are built from (ui/kit.tsx), on one page in
// the example, #/example/kit, so the states gallery and the screenshot tests
// show each, light and dark. `as=toast` shows the toast.

import { useState } from 'react'
import { Header } from '../Header'
import { Btn, CopyLine, Segmented, Toast, Toggle } from '../ui/kit'

export function Kit() {
  const as = new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')
  const [provider, setProvider] = useState<'anthropic' | 'openai'>('anthropic')
  const [runs, setRuns] = useState(true)
  return (
    <div className="app">
      <Header example />
      <main className="app-main kit">
        <h1>Controls</h1>

        <section aria-labelledby="kit-buttons">
          <h2 id="kit-buttons">Buttons</h2>
          <div className="kit-row">
            <Btn kind="primary">Keep it</Btn>
            <Btn>Check it</Btn>
            <Btn kind="quiet">Remove it</Btn>
            <Btn disabled>Can’t yet</Btn>
          </div>
          <div className="kit-row">
            <Btn kind="primary" size="small">Keep it</Btn>
            <Btn size="small">Check it</Btn>
            <Btn kind="quiet" size="small">Disconnect</Btn>
          </div>
        </section>

        <section aria-labelledby="kit-choices">
          <h2 id="kit-choices">Choices</h2>
          <div className="kit-row">
            <Segmented label="Whose model" value={provider} onChange={setProvider} options={[{ value: 'anthropic', label: 'Anthropic' }, { value: 'openai', label: 'OpenAI' }]} />
          </div>
          <div className="kit-row">
            <Toggle on={runs} onChange={setRuns} label="Let kelve start your agent for comparisons" />
            <span>Let kelve start your agent for comparisons</span>
          </div>
          <div className="kit-field">
            <CopyLine text="kelve setup" />
            <CopyLine words text="Open kelve." />
          </div>
        </section>
      </main>
      {as === 'toast' && <Toast action={{ label: 'Undo', run: () => {} }}>kelve’s hook is out of Codex’s settings.</Toast>}
    </div>
  )
}
