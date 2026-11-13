// Three marks, the first time a task with Run is opened: what Dot has (the
// legend), Run, and the first offer, with its key. A mark is a few words
// beside the thing, and goes on the next key or press; the next comes then,
// and the one for an offer waits until one is showing. A phone has no tab
// key, so there's no mark for an offer there. Seen once, in this browser.

import { useEffect, type RefObject } from 'react'
import { frameNow, setFrame } from './data'

type Mark = { text: string; at: (root: HTMLElement) => Element | null; place: 'end' | 'under' | 'after' }

const MARKS: Mark[] = [
  { text: 'What {name} has', at: (r) => (narrow() ? r.querySelector('.lgb') : r.querySelector('.lg .lgs h3')), place: 'end' },
  { text: 'Plays it out, step by step', at: (r) => r.querySelector('.run'), place: 'under' },
  { text: 'An offer: tab takes it', at: (r) => r.querySelector('.ed-hl .gs:not(.tip)'), place: 'after' },
]

const narrow = () => matchMedia('(max-width: 760px)').matches
const touch = () => matchMedia('(hover: none)').matches

export function FirstMarks({ root, name }: { root: RefObject<HTMLElement | null>; name: string }) {
  useEffect(() => {
    const due = () => {
      const n = frameNow().marks
      return n !== null && n < MARKS.length && !(n === 2 && touch()) ? n : null
    }
    if (due() === null) return
    let el: HTMLParagraphElement | null = null
    let raf = 0
    const place = () => {
      raf = requestAnimationFrame(place)
      const n = due()
      const r = root.current
      if (n === null || !r) return stop()
      const m = MARKS[n]
      const target = m.at(r)
      const b = target?.getBoundingClientRect()
      if (!b || !b.width) {
        if (el) el.style.visibility = 'hidden'
        return
      }
      if (!el) {
        el = document.createElement('p')
        el.className = 'tmark'
        el.setAttribute('role', 'status')
        document.body.appendChild(el)
      }
      if (el.dataset.n !== String(n)) {
        el.dataset.n = String(n)
        el.textContent = m.text.replace('{name}', name)
      }
      const w = el.offsetWidth
      const vw = document.documentElement.clientWidth
      // Beside it: at the end of its line, under it, or after it; on a phone, under it.
      const fits = b.right + 14 + w < vw - 8
      const after = m.place === 'after' && fits
      const group = target?.closest('.lgs')?.getBoundingClientRect()
      let x = m.place === 'end' ? Math.min(group ? group.right - w : b.right + 12, vw - w - 8) : m.place === 'under' ? (b.right - w < 8 ? b.left : b.right - w) : after ? b.right + 14 : b.left
      if (narrow() && m.place === 'end') x = b.right - w
      const y = (m.place === 'end' && !narrow()) || after ? b.top + (b.height - el.offsetHeight) / 2 : b.bottom + (m.place === 'after' ? 4 : 8)
      el.style.left = `${Math.round(Math.max(8, x))}px`
      el.style.top = `${Math.round(y)}px`
      el.style.visibility = ''
    }
    // The next action: this one goes, and the next is due.
    const act = (e: Event) => {
      if (e instanceof KeyboardEvent && /^(Shift|Meta|Control|Alt|CapsLock)$/.test(e.key)) return
      if (!el || el.style.visibility === 'hidden') return
      const next = (frameNow().marks ?? 0) + 1
      setFrame({ marks: next >= MARKS.length || (next === 2 && touch()) ? null : next })
      el.remove()
      el = null
    }
    const stop = () => {
      cancelAnimationFrame(raf)
      el?.remove()
      el = null
      document.removeEventListener('keydown', act, true)
      document.removeEventListener('pointerdown', act, true)
    }
    document.addEventListener('keydown', act, true)
    document.addEventListener('pointerdown', act, true)
    raf = requestAnimationFrame(place)
    return stop
  }, [root, name])
  return null
}
