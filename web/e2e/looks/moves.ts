// What the tests of move A share: the two places it's measured, the art's
// gallery and kelve's own home in the example; how to tell where each is;
// and when a move starts and ends.

import type { Page } from '@playwright/test'

/** Where it is, as the page says: `home` or `room` (or the gallery's `file`), whether it's still, and its move. */
type At = { at: string; still: boolean; move: { set: (k: number) => void; on: boolean; to: number; k: number } }

declare global {
  interface Window {
    /** Where the move being measured is. */
    __mover?: () => At
  }
}

/** Where move A is measured. */
export const MOVERS = [
  {
    name: 'art',
    open: async (page: Page) => {
      await page.goto('/#/example/art/move?theme=light')
      await page.waitForFunction(() => window.__art?.ready === true)
      await page.evaluate(() => {
        const s = window.__art!.handles.shell as { mode(): string; busy(): boolean; move: At['move'] }
        window.__mover = () => ({ at: s.mode() === 'list' ? 'room' : s.mode(), still: !s.busy() && !s.move.on, move: s.move })
      })
      await page.waitForTimeout(500)
    },
    name_: (room: string) => `.ag-places [data-go="${room}"]`,
  },
  {
    name: 'home',
    open: async (page: Page) => {
      await page.goto('/#/example/home?theme=light')
      await page.waitForFunction(() => !!window.__ship)
      await page.evaluate(() => {
        const s = window.__ship!
        window.__mover = () => ({ at: s.view(), still: !s.busy() && !s.move.on, move: s.move as unknown as At["move"] })
      })
      await page.waitForTimeout(500)
    },
    name_: (room: string) => `.ship-places [data-go="${room}"]`,
  },
] as const

export type Mover = (typeof MOVERS)[number]

/** Waits, frame by frame, until it's at `at` and still. */
export function settled(page: Page, at: string) {
  return page.waitForFunction((want) => { const s = window.__mover!(); return s.at === want && s.still }, at, { polling: 'raf' })
}

/** Stamps the trace where each move starts (its first frame) and ends (the frame it gets there). */
export async function stampMoves(page: Page) {
  await page.evaluate(() => {
    const m = window.__mover!().move
    const set = m.set.bind(m)
    let going = false
    m.set = (k: number) => {
      set(k)
      if (m.on && !going) { going = true; console.timeStamp('art-move-start') }
      if (m.on && k === m.to) { going = false; console.timeStamp('art-move-end') }
    }
  })
}
