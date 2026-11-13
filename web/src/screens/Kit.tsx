// Every control kelve's screens are built from (ui/kit.tsx, a key on its
// button, ui/Key.tsx, and the one line asking for a key, ui/NeedsKey.tsx), on one page in
// the example, #/example/kit, so the states gallery and the screenshot tests
// show each, light and dark. `as=toast` shows the toast.

import { useState } from 'react'
import { Header } from '../Header'
import { Btn, CopyLine, Segmented, Toast } from '../ui/kit'
import { Key } from '../ui/Key'
import { NeedsKey } from '../ui/NeedsKey'

export function Kit() {
  const as = new URLSearchParams(location.hash.split('?')[1] ?? '').get('as')
  const [provider, setProvider] = useState<'anthropic' | 'openai'>('anthropic')
  return (
    <div className="app">
      <Header way={null} example />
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

        <section aria-labelledby="kit-words">
          <h2 id="kit-words">Words to act on, and their keys</h2>
          <p className="acts kit-row">
            <button type="button" className="act main">Start<Key k="↵" /></button>
            <button type="button" className="act">Skip<Key k="esc" /></button>
          </p>
          <div className="kit-field">
            <NeedsKey what="Learning from this run" kept={() => {}} />
          </div>
        </section>

        <section aria-labelledby="kit-choices">
          <h2 id="kit-choices">Choices</h2>
          <div className="kit-row">
            <Segmented label="Whose model" value={provider} onChange={setProvider} options={[{ value: 'anthropic', label: 'Anthropic' }, { value: 'openai', label: 'OpenAI' }]} />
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
