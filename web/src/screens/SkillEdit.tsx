// Editing a skill by hand (board SkillEdit): its SKILL.md on the left, the
// skill as it reads on the right, as you type. kelve checks it before it's
// saved and says what's wrong in sentences; nothing is written till it's
// right. A part you add or reword isn't checked yet, and the toast offers to
// check it. With no name, it's a new skill of your own.

import { useEffect, useState } from 'react'
import { ApiError, post } from '../api/client'
import type { SkillSaved, SkillView } from '../api/types'
import { Wait } from './SkillsWait'
import { hrefOf } from '../routes'
import { Toast } from '../ui/kit'
import { Writer } from '../ui/Writer'
import { useLoad } from '../useLoad'

/** A new skill, to write over. */
const NEW = `---
name: my-skill
description: What it’s for. Use when …
---

# My skill

## How you like it

### The rule itself, in a few words
A sentence or two on why.
`

/** A skill's front matter: its lines, and how far it goes in the text. */
function frontOf(text: string): { lines: string[]; length: number } | null {
  const m = text.match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n?/)
  return m ? { lines: m[1].split(/\r?\n/), length: m[0].length } : null
}

const withFront = (text: string, lines: string[]) => `---\n${lines.join('\n')}\n---\n${text.slice(frontOf(text)?.length ?? 0)}`

const isMac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform)

export function SkillEdit({ name, example }: { name?: string; example?: boolean }) {
  const skill = useLoad<SkillView>(name ? `/api/skills/${encodeURIComponent(name)}` : null, [])
  const [draft, setDraft] = useState<string | null>(null)
  const [saved, setSaved] = useState<string | null>(null)
  const [problems, setProblems] = useState<string[]>([])
  const [done, setDone] = useState<SkillSaved | null>(null)
  useEffect(() => {
    if (!done) return
    const t = window.setTimeout(() => setDone(null), 8000)
    return () => window.clearTimeout(t)
  }, [done])
  if (name && !skill.data) return <Wait error={skill.error} example={example} />
  const initial = name ? (skill.data?.markdown ?? '') : NEW
  const text = draft ?? initial
  const title = name ? (skill.data?.title ?? name) : 'A new skill'
  const back = hrefOf(name ? `skills/${skill.data?.id ?? name}` : 'skills', example)
  const dirty = text !== (saved ?? initial)

  const front = frontOf(text)
  const save = async () => {
    try {
      const r = await post<SkillSaved>(name ? `/api/skills/${encodeURIComponent(name)}` : '/api/skills', { markdown: text })
      if (!r.saved) {
        setProblems(r.problems)
        return
      }
      setProblems([])
      setSaved(text)
      if (!name) location.hash = hrefOf(`skills/${r.id}`, example)
      else setDone(r)
    } catch (e) {
      setProblems([e instanceof ApiError ? e.message : 'Something went wrong. Try again in a moment.'])
    }
  }
  const toast =
    done && (
      <Toast
        action={
          done.unchecked > 0
            ? { label: done.unchecked === 1 ? 'Check it' : 'Check them', run: () => (location.hash = `${hrefOf(`skills/${done.id}`, example)}?check`) }
            : undefined
        }
      >
        {done.unchecked === 0 ? 'Saved.' : done.unchecked === 1 ? 'Saved. 1 part isn’t checked yet.' : `Saved. ${done.unchecked} parts aren’t checked yet.`}
      </Toast>
    )

  return (
    <div
      className="sk-edit sk-edit-doc"
      onKeyDownCapture={(e) => {
        if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') {
          e.preventDefault()
          void save()
        }
      }}
    >
      <div className="sk-edit-top">
        <a className="pa" href={back}>← {name ? title : 'Skills'}</a>
        {dirty && <span className="ed-go"><button type="button" className="pa strong" onClick={() => void save()}>Save</button><span className="sc">{isMac ? 'Cmd+S' : 'Ctrl+S'}</span></span>}
        {!dirty && saved != null && <span role="status" className="sk-status">Saved</span>}
      </div>
      <h1 className="sr-only">{name ? `Editing ${title}` : title}</h1>
      {problems.length > 0 && (
        <p className="sk-edit-said" role="alert">{problems.join(' ')}</p>
      )}
      {front && (
        <div className="sk-fm">
          {front.lines.map((line, i) => {
            const at = line.indexOf(':')
            const key = at > 0 ? line.slice(0, at) : ''
            return key ? (
              <label key={key}>
                {key}:
                <input
                  value={line.slice(at + 1).trim()}
                  spellCheck={false}
                  onChange={(e) => setDraft(withFront(text, front.lines.map((l, j) => (j === i ? `${key}: ${e.target.value}` : l))))}
                />
              </label>
            ) : null
          })}
        </div>
      )}
      <Writer
        value={front ? initial.slice(frontOf(initial)?.length ?? 0).replace(/^\n+/, '') : initial}
        placeholder="Write the skill."
        label={name ? `Editing ${title}` : title}
        autoFocus={!name}
        onChange={(t) => setDraft(front ? `${text.slice(0, front.length)}\n${t}` : t)}
        onCommit={() => void save()}
      />
      {toast}
    </div>
  )
}
