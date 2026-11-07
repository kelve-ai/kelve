// What your agent gets better at first (board FirstSkillChoose): one kind of
// work, so what's taught goes deep and can be tested sooner. It only decides
// what debriefs ask about first: everything can still be taught. Chosen as you
// meet your agent, from home once there's work behind it, or to go on to what's next.

import { useEffect, useState } from 'react'
import { changed, post } from '../../api/client'
import type { FirstSkillChoice } from '../../api/types'
import { hrefOf } from '../../routes'
import { Character } from '../../ui/Character'
import { Btn } from '../../ui/kit'
import { useLoad } from '../../useLoad'

const EXAMPLE: FirstSkillChoice = {
  current: null,
  suggested: 'rust',
  kinds: [
    { name: 'rust', label: 'Rust', verified: true, common: true },
    { name: 'typescript', label: 'TypeScript', verified: false, common: true },
    { name: 'python', label: 'Python', verified: false, common: true },
    { name: 'go', label: 'Go', verified: false, common: true },
    { name: 'javascript', label: 'JavaScript', verified: false, common: true },
    { name: 'swift', label: 'Swift', verified: false, common: false },
    { name: 'docs', label: 'Docs', verified: false, common: false },
  ],
}

export function FirstSkill({ example, meeting }: { example?: boolean; meeting?: boolean }) {
  const loaded = useLoad<FirstSkillChoice>(example ? null : '/api/first-skill', ['settings'])
  const choice = example ? EXAMPLE : loaded.data
  const [chosen, setChosen] = useState<string | null>(null)
  const [more, setMore] = useState(false)
  const [said, setSaid] = useState<string>()
  const [saving, setSaving] = useState(false)
  useEffect(() => {
    if (choice && chosen === null) setChosen(choice.current ?? choice.suggested ?? null)
    // Once, as it arrives: after that it's theirs.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [choice])
  if (!choice) return loaded.error ? <p className="warn" role="alert">{loaded.error}</p> : <div className="fs" aria-busy="true" />
  const home = hrefOf('', example)
  const again = !!choice.current
  const at = choice.kinds.find((k) => k.name === chosen)
  const shown = choice.kinds.filter((k) => k.common || more || k.name === chosen)
  const go = async () => {
    if (!chosen) return
    if (example) {
      location.hash = home
      return
    }
    setSaving(true)
    setSaid(undefined)
    try {
      await post<FirstSkillChoice>('/api/first-skill', { work: chosen })
      changed('settings')
      location.hash = home
    } catch (e) {
      setSaid((e as Error).message)
      setSaving(false)
    }
  }
  return (
    <div className="fs">
      <div className="fs-l">
        <h1>{again ? 'What should it get better at next?' : 'What should it get better at first?'}</h1>
        <p className="fs-p">
          {again
            ? 'What it knows stays. Pick one kind of work to go on with, and what you test from here counts from now.'
            : 'Your agent starts out the same as everyone’s. Teach it one kind of work to begin with, so you can test what you’ve taught it sooner.'}
        </p>
        <div role="radiogroup" aria-label="What it gets better at">
          {shown.map((k) => (
            <button key={k.name} type="button" role="radio" aria-checked={k.name === chosen} className="fs-k" onClick={() => setChosen(k.name)}>
              <b>{k.label}</b>
              {k.verified && <span>Can earn a verified score</span>}
            </button>
          ))}
        </div>
        {!more && choice.kinds.some((k) => !k.common && k.name !== chosen) && <button type="button" className="fs-q fs-more" onClick={() => setMore(true)}>Something else</button>}
        <p className="fs-fine">You can still teach it anything. This only decides what your debriefs ask about first, and you can change it whenever you like.</p>
        <div className="fs-go">
          <Btn kind="primary" size="large" disabled={!chosen || saving} onClick={() => void go()}>{at ? `Start with ${at.label}` : 'Pick one to start'}</Btn>
          {meeting
            ? <a className="fs-q" href={home}>Ask me after its first piece of work</a>
            : <a className="fs-q" href={hrefOf('agent', example)}>Not now</a>}
        </div>
        {said && <p className="warn" role="alert">{said}</p>}
      </div>
      <div className="fs-r">
        {at && (
          <div className="fs-say">
            <p>{at.verified ? `${at.label} it is. You can get a verified score for this one, when we’re ready.` : `${at.label} it is. You’ll test me on your own work.`}</p>
          </div>
        )}
        <Character size={190} move={at ? 'wave' : 'idle'} />
      </div>
    </div>
  )
}
