// Meeting your agent (board LoopFirstRun, "Meet your agent"): the moment
// after its first part holds, not before anything else. Three looks to
// start from, a name if you like, written in the page, and Done ↵, which
// goes home. A focus moment: Home Esc in the corner. Changing the look and
// name later is on Your agent.

import { useEffect, useRef, useState } from 'react'
import { changed, post } from '../../api/client'
import type { CharacterView } from '../../api/types'
import { hrefOf } from '../../routes'
import { Character, useMyCharacter } from '../../ui/Character'
import { Key } from '../../ui/keys'
import { NOT_A_LOGIN } from '../../ui/kit'
import { NOTHING_MADE } from '../../ui/pixels'
import { met, STARTS } from './looks'

export function Welcome({ example }: { example?: boolean }) {
  const mine = useMyCharacter()
  const [chosen, setChosen] = useState(STARTS[0].key)
  const [name, setName] = useState('')
  const [said, setSaid] = useState<string>()
  const [saving, setSaving] = useState(false)
  const named = useRef<HTMLInputElement>(null)
  // Met: from now on, the first part that holds opens the part, not this.
  useEffect(() => {
    met.now = true
    if (!example) void post('/api/settings', { hintSeen: 'met' }).then(() => changed('settings'), () => {})
  }, [example])
  useEffect(() => named.current?.focus({ preventScroll: true }), [])
  const done = async () => {
    if (example) {
      location.hash = hrefOf('', true)
      return
    }
    setSaving(true)
    setSaid(undefined)
    try {
      const look = STARTS.find((s) => s.key === chosen)!.look
      await post<CharacterView>('/api/character', { look, name })
      changed('settings')
      location.hash = hrefOf('')
    } catch (e) {
      setSaid((e as Error).message)
      setSaving(false)
    }
  }
  const placeholder = mine && !mine.named ? mine.name : 'Your agent'
  return (
    <form
      className="meet"
      onSubmit={(e) => {
        e.preventDefault()
        void done()
      }}
    >
      <h1>Meet your agent</h1>
      <p className="meet-lede">Its first part changed what it does, so it works your way now. Give it a look and a name, if you like.</p>
      <div className="meet-looks" role="radiogroup" aria-label="How it looks">
        {STARTS.map((s) => {
          const on = s.key === chosen
          return (
            <button key={s.key} type="button" role="radio" aria-checked={on} className="meet-lk" onClick={() => setChosen(s.key)}>
              <span aria-hidden="true"><Character size={112} move={on ? 'wave' : 'idle'} look={s.look} made={NOTHING_MADE} label={s.label} /></span>
              <span className="meet-label">{s.label}</span>
            </button>
          )
        })}
      </div>
      <input
        {...NOT_A_LOGIN}
        ref={named}
        className="meet-name"
        aria-label="Its name"
        value={name}
        placeholder={placeholder}
        maxLength={24}
        onChange={(e) => setName(e.target.value)}
        aria-describedby={said ? 'agent-name-said' : undefined}
      />
      {said && <p className="warn" id="agent-name-said" role="alert">{said}</p>}
      <button type="submit" className="meet-go" disabled={saving}><b>Done</b><Key k="↵" /></button>
    </form>
  )
}
