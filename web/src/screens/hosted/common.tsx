// What kelve.ai's screens share: asking kelve, the account, signing in (board SignIn), a page's address written in place, and
// a key pasted in, shown masked, from wherever they're needed.

import { useEffect, useId, useRef, useState } from 'react'
import { get, inExample, post } from '../../api/client'
import type { HandleView, HostedSignIn, HostedView, ScoreSquare, TaskSquare } from '../../api/types'
import { Btn, NOT_A_LOGIN, Spinner } from '../../ui/kit'
import { useLoad } from '../../useLoad'
import '../../styles/hosted.css'

/**
 * Asks kelve to do something. The example can't be changed, so there it
 * reads what the same address would answer instead, to show what comes next.
 */
export const send = <T,>(path: string, body: unknown = {}) => (inExample() ? get<T>(path) : post<T>(path, body))

/** The account on kelve.ai, fetched again whenever settings change. */
export const useHosted = () => useLoad<HostedView>('/api/hosted', ['settings'])

/** A link as people read it: `kelve.ai/@sam`, `kelve.ai/s/k3x9`. */
export const shortLink = (link: string) => link.replace(/^https?:\/\//, '')

/** A score's gain as it's said everywhere: "+18%". */
export const pctOf = (n: number) => `${n < 0 ? '−' : '+'}${Math.abs(n)}%`

/** "November 2026". */
export const monthOf = (at: string) => new Date(at).toLocaleDateString('en-GB', { month: 'long', year: 'numeric' })

/** "1 run", "3 runs". */
export const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`

/** How many better, the same and worse, said for a row of squares. */
export function tally(squares: Array<TaskSquare | ScoreSquare>) {
  const n = (s: string) => squares.filter((x) => x === s).length
  return { better: n('better'), same: n('same'), worse: n('worse') }
}

/** "10 better, 1 the same and 1 worse than a standard agent". */
export function saidOf(squares: Array<TaskSquare | ScoreSquare>) {
  const t = tally(squares)
  return `${t.better} better, ${t.same} the same and ${t.worse} worse than a standard agent`
}

const GITHUB = (
  <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="M9 19c-5 1.5-5-2.5-7-3m14 6v-3.9a3.4 3.4 0 0 0-.9-2.6c3.1-.4 6.4-1.5 6.4-7A5.4 5.4 0 0 0 20 4.8 5 5 0 0 0 19.9 1S18.7.6 16 2.5a13.4 13.4 0 0 0-7 0C6.3.6 5.1 1 5.1 1A5 5 0 0 0 5 4.8a5.4 5.4 0 0 0-1.5 3.8c0 5.4 3.3 6.6 6.4 7a3.4 3.4 0 0 0-.9 2.5V22" />
  </svg>
)
const GOOGLE = (
  <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="M20 12a8 8 0 1 1-2.3-5.7M20 12h-8" />
  </svg>
)
const OUT = (
  <svg className="out" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="M14 4h6v6M20 4l-9 9M18 14v6H4V6h6" />
  </svg>
)

/** Starts signing in with GitHub or Google, in a new tab: what went wrong, if anything. */
export async function signIn(provider: 'github' | 'google'): Promise<string | undefined> {
  try {
    const at = await post<HostedSignIn>('/api/hosted/signin', { provider })
    window.open(at.address, '_blank', 'noopener')
    return undefined
  } catch (e) {
    return (e as Error).message
  }
}

/**
 * Signing in to kelve.ai, over the page: GitHub or Google, in a tab of its
 * own, then back here. Once kelve is signed in, `onDone`.
 */
export function SignInSheet({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
  const hosted = useHosted()
  const h = hosted.data
  const [said, setSaid] = useState<string>()
  const id = useId()
  const sheet = useRef<HTMLElement>(null)
  const close = useRef(onClose)
  useEffect(() => {
    close.current = onClose
  })
  useEffect(() => {
    if (h?.signedIn) onDone()
  }, [h?.signedIn, onDone])
  // Focus goes in, Escape closes it, and focus goes back where it was.
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null
    sheet.current?.querySelector<HTMLElement>('button')?.focus()
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') close.current()
    }
    window.addEventListener('keydown', key)
    return () => {
      window.removeEventListener('keydown', key)
      before?.focus()
    }
  }, [])
  const go = (p: 'github' | 'google') => void signIn(p).then((s) => (s ? setSaid(s) : hosted.reload()))
  const stop = () => void post('/api/hosted/signin/stop').then(hosted.reload, () => {})
  return (
    <div className="scrim" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <section className="sheet hs-sheet" role="dialog" aria-modal="true" aria-labelledby={id} ref={sheet}>
        <div className="hs-sheet-top">
          <h2 id={id}>Sign in to kelve.ai</h2>
        </div>
        <div className="hs-why">
          <p>For a verified score, and a page for your agent.</p>
          <p>Your work never leaves, and nothing is public until you share it.</p>
        </div>
        {h?.waiting ? (
          <div className="hs-row">
            <Spinner>Finish signing in, in the browser tab that opened.</Spinner>
            <Btn kind="quiet" onClick={stop}>Cancel</Btn>
          </div>
        ) : (
          <div className="hs-ways">
            <button type="button" className="btn btn-s wide" onClick={() => go('github')}>{GITHUB}Continue with GitHub{OUT}</button>
            <button type="button" className="btn btn-s wide" onClick={() => go('google')}>{GOOGLE}Continue with Google{OUT}</button>
            <Btn kind="quiet" onClick={onClose}>Not now</Btn>
          </div>
        )}
        {said && <p className="hs-alert" role="alert">{said}</p>}
      </section>
    </div>
  )
}


/** An address as kelve.ai would take it, from a name: "Sam’s agent" is `sams-agent`. */
export function addressOf(name: string) {
  return (
    name
      .toLowerCase()
      .replace(/[’']/g, '')
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '')
      .slice(0, 24)
      .replace(/-+$/g, '') || 'my-agent'
  )
}

/**
 * The address, written in the sentence and changed in place: no box. It's
 * checked as it's typed, and what kelve.ai says follows it.
 */
export function AddressInPlace({ value, onChange, onDone, check }: { value: string; onChange: (v: string) => void; onDone: () => void; check: HandleView | null }) {
  const fresh = check && check.handle === value.trim().replace(/^@/, '').toLowerCase()
  const tone = !value.trim() || !fresh ? 'none' : check.available ? 'ok' : 'no'
  return (
    <>
      <span className={`hs-inplace ${tone}`}>
        <span className="pre" aria-hidden="true">
          kelve.ai/@
        </span>
        <input
          {...NOT_A_LOGIN}
          value={value}
          size={Math.max(value.length, 4)}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && tone === 'ok') onDone()
          }}
          maxLength={30}
          spellCheck={false}
          aria-label="Your agent’s page’s address"
          aria-describedby="hs-inplace-status"
        />
      </span>{' '}
      <span id="hs-inplace-status" className={`hs-inplace-said ${tone}`} role="status" aria-live="polite">
        {tone === 'ok' && (check?.why ?? 'You can have that one.')}
        {tone === 'no' && (
          <>
            {check?.why ?? 'Someone has that one.'}
            {check && check.instead.length > 0 && (
              <>
                {' Try '}
                {check.instead.map((x, i) => (
                  <span key={x}>
                    {i > 0 && (i === check.instead.length - 1 ? ' or ' : ', ')}
                    <button type="button" className="hs-sug-in" onClick={() => onChange(x)}>
                      {x}
                    </button>
                  </span>
                ))}
                .
              </>
            )}
          </>
        )}
      </span>
    </>
  )
}

/** The beginnings of keys and tokens, shown in the clear so a key can be told from another. */
const PREFIXES = ['sk-ant-oat01-', 'sk-ant-api03-', 'sk-or-v1-', 'sk-proj-', 'sk-ant-', 'sk-or-', 'sk-test-', 'sk-', 'AIza']

/** A key as it's shown: its kind's beginning, then dots. */
export function masked(key: string): string {
  if (!key) return ''
  const pre = PREFIXES.find((p) => key.startsWith(p) && key.length > p.length) ?? ''
  return pre + '•'.repeat(Math.min(16, Math.max(1, key.length - pre.length)))
}

/**
 * A key or token, pasted in: a plain text field, never a password one, so a
 * browser never offers to save it as a login, shown masked as it's kept
 * (`sk-or-••••`). A key is pasted or typed in, and taken out whole.
 */
export function KeyField({ value, onChange, className, placeholder, label, inputRef, autoFocus }: {
  value: string
  onChange: (key: string) => void
  className?: string
  placeholder?: string
  label: string
  inputRef?: React.Ref<HTMLInputElement>
  autoFocus?: boolean
}) {
  const own = useRef<HTMLInputElement>(null)
  const key = useRef(value)
  key.current = value
  const change = useRef(onChange)
  change.current = onChange
  useEffect(() => {
    const el = own.current
    if (!el) return
    // What's typed or pasted changes the key, never what's shown: all of it
    // chosen, or nothing there yet, and it's replaced; else it's added to.
    const before = (e: InputEvent) => {
      const all = el.selectionStart === 0 && el.selectionEnd === el.value.length
      if (e.inputType.startsWith('delete')) {
        e.preventDefault()
        change.current('')
      } else if (e.inputType.startsWith('insert') && e.inputType !== 'insertFromPaste') {
        const text = (e.data ?? e.dataTransfer?.getData('text/plain') ?? '').replace(/\s/g, '')
        e.preventDefault()
        change.current(all ? text : key.current + text)
      }
    }
    const paste = (e: ClipboardEvent) => {
      e.preventDefault()
      const text = (e.clipboardData?.getData('text/plain') ?? '').trim()
      const all = el.selectionStart === 0 && el.selectionEnd === el.value.length
      change.current(all ? text : key.current + text)
    }
    el.addEventListener('beforeinput', before)
    el.addEventListener('paste', paste)
    return () => {
      el.removeEventListener('beforeinput', before)
      el.removeEventListener('paste', paste)
    }
  }, [])
  const setRefs = (el: HTMLInputElement | null) => {
    own.current = el
    if (typeof inputRef === 'function') inputRef(el)
    else if (inputRef) (inputRef as React.MutableRefObject<HTMLInputElement | null>).current = el
  }
  return (
    <input
      {...NOT_A_LOGIN}
      ref={setRefs}
      className={className}
      type="text"
      inputMode="text"
      spellCheck={false}
      autoCapitalize="off"
      autoCorrect="off"
      autoFocus={autoFocus}
      value={masked(value)}
      // Anything a browser changes without saying so first (a drop, say): the key is what was added.
      onChange={(e) => {
        const now = e.target.value
        const shown = masked(value)
        if (now.length < shown.length) onChange('')
        else onChange(now.startsWith(shown) ? value + now.slice(shown.length) : now)
      }}
      placeholder={placeholder}
      aria-label={label}
    />
  )
}
