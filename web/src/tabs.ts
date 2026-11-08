// kelve's tabs in this browser, and showing work handed over in one. You can
// see it arrive on home anyway, so the kelve tab you used last goes to it,
// and no new tab opens. A browser won't bring that tab forward, so it's there
// when you look.

import { onShow, post } from './api/client'

type Said =
  /** Work was handed over, and this tab was last in sight then: the latest shows it. */
  { kind: 'mine'; opened: number; from: string; seen: number }

const me = Math.random().toString(36).slice(2)

/** What a tab shows, by kelve's address for it: `#/o/7` is 7. */
function showing(hash: string): number | null {
  const m = /^#\/o\/(\d+)(?:[/?]|$)/.exec(hash)
  return m ? Number(m[1]) : null
}

/** How long tabs take to agree which of them shows work handed over. */
const AGREEING = 200

/** Whether someone's in the middle of something here that moving would lose. */
function writing() {
  const at = document.activeElement
  if ((at instanceof HTMLInputElement || at instanceof HTMLTextAreaElement) && at.value !== '') return true
  // Writing in the page itself (ui/Writer.tsx), with words in it.
  if (at instanceof HTMLElement && at.isContentEditable && at.textContent?.trim()) return true
  // Meeting your agent, the first time: it stays, and home says what came once they're there (App.tsx).
  if (location.hash.startsWith('#/welcome')) return true
  // Reading a debrief is being in the middle of something: it stays, and says more has come.
  return !!document.querySelector('.dt:not(.handover) .rd')
}

/**
 * Joins kelve's other tabs in this browser: as work is handed over, they
 * agree which was used last, and that one shows it.
 */
export function joinTabs() {
  let channel: BroadcastChannel
  try {
    channel = new BroadcastChannel('kelve.tabs')
  } catch {
    return // No other tabs to hear: each shows what it's given, that's all.
  }
  const say = (said: Said) => channel.postMessage(said)
  // How recently this tab was in use, by when it was last focused.
  let used = document.hasFocus() ? Date.now() : 0
  window.addEventListener('focus', () => {
    used = Date.now()
  })
  let mine: { opened: number; beaten: boolean; at: number } | null = null
  // Opened since it was handed over, it's for something else.
  const born = Date.now()
  onShow((opened, handed) => {
    if (handed < born || mine?.opened === opened) return
    const at = document.hasFocus() ? Date.now() : used
    mine = { opened, beaten: false, at }
    say({ kind: 'mine', opened, from: me, seen: at })
    window.setTimeout(() => {
      const won = mine && mine.opened === opened && !mine.beaten
      mine = null
      if (!won) return
      void post('/api/tabs/showed', { opened }).catch(() => {})
      // What they're writing here stays: it's on home for when they're done.
      if (writing() && showing(location.hash) !== opened) window.dispatchEvent(new CustomEvent('kelve-more-work', { detail: `#/o/${opened}` }))
      if (!writing() && showing(location.hash) !== opened) location.hash = `#/o/${opened}`
    }, AGREEING)
  })

  channel.onmessage = (message: MessageEvent<Said>) => {
    const said = message.data
    if (said.kind === 'mine' && mine?.opened === said.opened && (said.seen > mine.at || (said.seen === mine.at && said.from > me))) mine.beaten = true
  }
}
