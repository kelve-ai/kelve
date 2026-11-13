// Home's page, under the card and the four rooms named under it: what a
// room with no job is, while it's pointed at, and, signed out, one faint
// line on what signing in gives, ending in the way to do it. Signing in
// happens in the browser: the line says so while it does, and fades once
// it's done, as the card's lead seats in its bracket.

import { useState } from 'react'
import type { Me } from '../api/types'
import { Continuing, signIn } from '../ui/signIn'

export function Home({ me, see, example }: { me: Me; see: string | null; example?: boolean }) {
  // Signed in already, there's no line at all; signed in here, it fades.
  const [out] = useState(!me.account.signedIn)
  return (
    <section className="hm" aria-label="Home">
      <p className="see" aria-live="polite">{see ?? ''}</p>
      {out && (
        <p className={`nudge${me.account.signedIn ? ' gone' : ''}`} aria-hidden={me.account.signedIn || undefined}>
          {me.account.opening || me.account.signedIn ? (
            <Continuing />
          ) : (
            <>
              New tasks and episodes as they come out, and Dot on every computer.{' '}
              <button type="button" onClick={() => signIn(example)}>
                Sign in
              </button>
            </>
          )}
        </p>
      )}
    </section>
  )
}
