// What kelve asks where something needs its model and there's no key yet:
// one line, with the field, right where it's needed (spec §3). Kept, it
// says so to whoever asked, and what was waiting carries on.

import { useState } from 'react'
import { changed, post } from '../api/client'
import type { ModelView } from '../api/types'
import { useLoad } from '../useLoad'
import { Key } from './Key'
import { KeyField } from './KeyField'

/**
 * One line asking for the key to kelve's model: `what` needs it ("Learning
 * from this run"). `kept` is told once the key is kept.
 */
export function NeedsKey({ what, kept }: { what: string; kept: () => void }) {
  const model = useLoad<ModelView>('/api/settings/model', ['settings']).data
  const [key, setKey] = useState('')
  const [said, setSaid] = useState<string>()
  if (!model) return null
  const who = model.provider === 'openai' ? 'OpenAI' : 'Anthropic'
  const keep = () => {
    if (!key.trim()) return
    setSaid(undefined)
    post<ModelView>('/api/settings/model', { key: key.trim() }).then(
      () => {
        setKey('')
        changed('settings')
        kept()
      },
      (e: Error) => setSaid(e.message),
    )
  }
  return (
    <form
      className="needs-key"
      onSubmit={(e) => {
        e.preventDefault()
        keep()
      }}
    >
      <span className="needs-key-what">{what} needs your {who} key.</span>
      <KeyField className="needs-key-field" label={`Your ${who} API key`} placeholder={`Paste your ${who} API key`} value={key} onChange={setKey} />
      {key.trim() && (
        <button type="submit" className="act main">
          Keep it<Key k="↵" />
        </button>
      )}
      {said && <span className="needs-key-said" role="alert">{said}</span>}
    </form>
  )
}
