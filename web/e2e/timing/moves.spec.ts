// Move A, timed as n-ship's notes time it: going from the card to each
// room and back, as a person does (the pointer rests on the room's name, a
// click, Dot's walk across the card, the move; then escape), every frame of
// the move is presented on time. In the art's gallery: on kelve's own home,
// each room's page has the window to itself, so there's no room to rest in.
//
// "Presented" is counted from the display compositor's own record of each
// frame it draws and swaps (a Chromium trace), not from a screencast:
// Chromium's screencast drops frames of its own (a quarter of a second after
// a walk, in n-ship and here alike) while the compositor shows it swapped
// every one. How many frames a machine presents depends on how busy it is,
// so this runs by itself (`bun run timing`), never beside the screenshot
// tests; that nothing is laid out while it moves, which doesn't, is checked
// with them (e2e/looks/art-moves.spec.ts, e2e/looks/ship.spec.ts).

import { expect, test, type Page } from '@playwright/test'
import { MOVERS, settled, stampMoves, type Mover } from '../looks/moves'

type Ev = { name: string; ts: number; args?: { data?: { message?: string } } }

/** The rooms a mover goes to by move A and rests in: on kelve's own home, every room's page has the window to itself, with no room to rest in. */
const roomsOf = (mover: Mover, rooms: readonly string[]) => (mover.name === 'home' ? [] : rooms)

for (const mover of MOVERS) {
  for (const room of roomsOf(mover, ['quarters', 'sim', 'port', 'log'])) {
    test(`${mover.name}: move A to ${room} and back presents every frame on time`, async ({ page, browser }, info) => {
      await mover.open(page)
      // Dot starts in the quarters, so a move there begins in another room, and every move begins with the walk
      if (room === 'quarters') await there(page, mover, mover.name === 'home' ? 'log' : 'sim')
      await stampMoves(page)
      await page.hover(mover.name_(room))
      await page.waitForTimeout(300)
      await browser.startTracing(page, { categories: ['devtools.timeline', 'viz'] })
      await there(page, mover, room)
      const trace = JSON.parse((await browser.stopTracing()).toString()) as { traceEvents: Ev[] }
      const ev = trace.traceEvents
      const stamps = ev.filter((e) => e.name === 'TimeStamp' && /^art-move-/.test(e.args?.data?.message ?? '')).sort((a, b) => a.ts - b.ts)
      expect(stamps.map((e) => e.args?.data?.message)).toEqual(['art-move-start', 'art-move-end', 'art-move-start', 'art-move-end'])
      for (const [leg, i, ms] of [['in', 0, 400], ['out', 2, 340]] as const) {
        const t0 = stamps[i].ts, t1 = stamps[i + 1].ts
        const swaps = ev.filter((e) => e.name === 'Display::DrawAndSwap' && e.ts >= t0 && e.ts <= t1 + 17_000).map((e) => e.ts).sort((a, b) => a - b)
        const gaps = swaps.slice(1).map((t, j) => (t - swaps[j]) / 1000)
        const worst = Math.max(...gaps)
        info.annotations.push({ type: `${room} ${leg}`, description: `${swaps.length} frames swapped over ${((t1 - t0) / 1000).toFixed(0)} ms, the longest gap ${worst.toFixed(1)} ms` })
        // every frame of the move, at 60 a second, with a frame or two of slack
        expect(swaps.length, `${leg}: frames swapped`).toBeGreaterThanOrEqual(Math.floor(ms / 16.7) - 2)
        expect(worst, `${leg}: the longest gap between frames`).toBeLessThan(35)
      }
    })
  }
}

/** To a room by its name, and back home by escape, waiting until each has settled. */
async function there(page: Page, mover: Mover, room: string) {
  await page.click(mover.name_(room))
  await settled(page, 'room')
  await page.waitForTimeout(200)
  await page.keyboard.press('Escape')
  await settled(page, 'home')
  await page.waitForTimeout(200)
}
