// Signing in to the person's kelve account, from home's line or from
// Settings, Account. It happens in their browser, so there's nothing to
// type here: a moment while the browser has it, saying so, and then
// they're signed in.

import { changed, post } from '../api/client'

/** Starts signing in. In the example, nothing happens. */
export function signIn(example?: boolean) {
  if (example) return
  void post('/api/account/sign-in').then(() => changed('settings'), () => {})
}

/** While the browser has it: a small lit square, and where to go. */
export function Continuing() {
  return (
    <span className="continuing">
      <i className="lit" aria-hidden="true" />
      Continue in your browser
    </span>
  )
}
