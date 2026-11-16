// Naming the agent: "Name it.", the agent drawn large with arrows for its
// shape, its name written in the page, its colours, and Keep. Arriving
// comes here after its five screens, and the quarters' Change look opens
// it again (#/quarters/look), where escape goes back with nothing changed.
// A name is needed: an empty one says so and waits.

import { useEffect, useRef, useState } from 'react'
import { changed, put } from '../api/client'
import type { Look as Drawn } from '../api/types'
import { COLOURS, DOT, look as keyLook, SHAPES, type LookKey } from '../art'
import { QUIET } from '../editor/editor'
import { Key } from '../ui/Key'
import { useScreenKeys } from '../ui/keys'
import { Sprite } from '../ui/Sprite'

/** The most letters a name has, as kelve keeps it. */
const NAME_LETTERS = 24

/** The shape and colour a kept look has, where it's one of these; else Dot's. */
export function keyOf(drawn: Drawn | null | undefined): LookKey {
  if (!drawn) return DOT
  const s = SHAPES.findIndex((sh) => sh.r.join() === drawn.rows.join())
  const c = COLOURS.findIndex((col) => col[0] === drawn.colours[0])
  return s < 0 || c < 0 ? DOT : { s, c, e: 0 }
}

/** A look as kelve keeps it, from its shape and colour. */
function drawnOf(k: LookKey): Drawn {
  const sh = SHAPES[k.s % SHAPES.length]
  return { rows: [...sh.r], colours: [...COLOURS[k.c % COLOURS.length]], eyeRow: sh.ey, eyeColumns: [...(sh.ex ?? [3, 7])] }
}

export function Naming({ name, look, first, example, done }: {
  name: string
  look: Drawn | null
  /** Arriving: it says the name and look can be changed later. */
  first: boolean
  example?: boolean
  /** Kept, or, from the quarters, left as it was. */
  done: (kept: boolean) => void
}) {
  const [key, setKey] = useState<LookKey>(() => keyOf(look))
  const [named, setNamed] = useState(name)
  const [said, setSaid] = useState(first ? 'You can change its name and look later, in its quarters.' : '')
  const field = useRef<HTMLInputElement>(null)
  const keeping = useRef(false)
  useEffect(() => {
    if (!matchMedia('(hover: none)').matches) field.current?.focus({ preventScroll: true })
  }, [])

  const shape = (d: number) => setKey((k) => ({ ...k, s: (k.s + d + SHAPES.length) % SHAPES.length }))
  const keep = async () => {
    const n = named.split(/\s+/).filter(Boolean).join(' ')
    if (!n) {
      setSaid('It needs a name first.')
      field.current?.focus()
      return
    }
    if (keeping.current) return
    keeping.current = true
    try {
      if (!example) {
        if (n !== name) await put('/api/persona/name', { name: n })
        const was = keyOf(look)
        if (!look || was.s !== key.s || was.c !== key.c) await put('/api/persona/look', { look: drawnOf(key), described: '' })
        changed('persona')
      }
      done(true)
    } catch (e) {
      setSaid((e as Error).message)
    } finally {
      keeping.current = false
    }
  }

  useScreenKeys((k) => {
    if (k.key === '↵') return void keep(), true
    if (k.key === 'esc' && !first) return done(false), true
    if (k.writing) return false
    if (k.key === '←') return shape(-1), true
    if (k.key === '→') return shape(1), true
    return false
  })

  return (
    <div className="namer">
      <h1 className="nmh">Name it.</h1>
      <div className="nm-who">
        <button type="button" className="arw" aria-label="Another shape" onClick={() => shape(-1)}>
          ‹
        </button>
        <Sprite look={keyLook(key)} size={132} label="Your agent" />
        <button type="button" className="arw" aria-label="Another shape" onClick={() => shape(1)}>
          ›
        </button>
      </div>
      <input
        {...QUIET}
        ref={field}
        className="nm"
        type="text"
        aria-label="Its name"
        placeholder="Name your agent"
        maxLength={NAME_LETTERS}
        value={named}
        onChange={(e) => setNamed(e.target.value)}
      />
      <div className="nm-sw" role="radiogroup" aria-label="Its colour">
        {COLOURS.map((c, i) => (
          <button
            key={c[0]}
            type="button"
            role="radio"
            aria-checked={key.c % COLOURS.length === i}
            aria-label={`Colour ${i + 1}`}
            style={{ '--c': c[0] } as React.CSSProperties}
            onClick={() => setKey((k) => ({ ...k, c: i }))}
          />
        ))}
      </div>
      <p className="nmq" aria-live="polite">
        {said}
      </p>
      <p className="acts">
        <button type="button" className="act main" onClick={() => void keep()}>
          Keep<Key k="↵" />
        </button>
      </p>
    </div>
  )
}
