// Move A, as n-ship's notes check it, in the art's gallery (on kelve's own
// home, each room's page has the window to itself, so there's no room to
// rest in): going from the card to each room and back, as a person does
// (the pointer rests on the room's name, a click, Dot's walk across the
// card, the move; then escape), nothing is laid out while it moves; and the
// card and the room never move except by the move itself, at 1,440 by 900
// and 1,280 by 720 (n-ship once measured a list against the wider file it
// was leaving, and everything snapped 12 pixels as home settled).
//
// Neither depends on how busy the machine is. How many frames it presents,
// which does, is timed by itself: `bun run timing` (e2e/timing).

import { expect, test, type Page } from '@playwright/test'
import { MOVERS, settled, stampMoves, type Mover } from './moves'

type Ev = { name: string; ts: number; args?: { data?: { message?: string } } }

test.describe.configure({ mode: 'serial' })

/** The rooms a mover goes to by move A and rests in: on kelve's own home, every room's page has the window to itself, with no room to rest in. */
const roomsOf = (mover: Mover, rooms: readonly string[]) => (mover.name === 'home' ? [] : rooms)

for (const mover of MOVERS) {
  for (const room of roomsOf(mover, ['quarters', 'sim', 'port', 'log'])) {
    test(`${mover.name}: move A to ${room} and back lays nothing out while it moves`, async ({ page, browser }, info) => {
      test.skip(info.project.name !== 'desktop', 'measured at a desktop’s size, in Chromium')
      await mover.open(page)
      // Dot starts in the quarters, so a move there begins in another room, and every move begins with the walk
      if (room === 'quarters') await there(page, mover, mover.name === 'home' ? 'log' : 'sim')
      await stampMoves(page)
      await page.hover(mover.name_(room))
      await page.waitForTimeout(300)
      await browser.startTracing(page, { categories: ['devtools.timeline'] })
      await there(page, mover, room)
      const ev = (JSON.parse((await browser.stopTracing()).toString()) as { traceEvents: Ev[] }).traceEvents
      const stamps = ev.filter((e) => e.name === 'TimeStamp' && /^art-move-/.test(e.args?.data?.message ?? '')).sort((a, b) => a.ts - b.ts)
      expect(stamps.map((e) => e.args?.data?.message)).toEqual(['art-move-start', 'art-move-end', 'art-move-start', 'art-move-end'])
      for (const [leg, i] of [['in', 0], ['out', 2]] as const) {
        const layouts = ev.filter((e) => e.name === 'Layout' && e.ts > stamps[i].ts && e.ts < stamps[i + 1].ts).length
        expect(layouts, `${leg}: layouts while it moved`).toBe(0)
      }
    })
  }

  for (const size of [{ width: 1440, height: 900 }, { width: 1280, height: 720 }]) {
    for (const room of roomsOf(mover, ['sim', 'log'])) {
      test(`${mover.name}: to the ${room} and home at ${size.width} by ${size.height}: nothing moves but the move`, async ({ page }, info) => {
        test.skip(info.project.name !== 'desktop', 'measured at a desktop’s size')
        await page.setViewportSize(size)
        await mover.open(page)
        // where the card and the room are, every frame
        await page.evaluate(() => {
          const card = document.querySelector<HTMLElement>('.art-card')!, pic = document.querySelector<HTMLElement>('.art-pic')!
          const w = window as unknown as { __rec: unknown[] }
          w.__rec = []
          const tick = () => {
            const s = window.__mover!(), c = card.getBoundingClientRect(), p = pic.getBoundingClientRect()
            w.__rec.push({ at: s.at, on: s.move.on, k: s.move.k, cardO: +card.style.opacity, card: [c.x, c.y, c.width, c.height], pic: [p.x, p.y, p.width, p.height] })
            requestAnimationFrame(tick)
          }
          requestAnimationFrame(tick)
        })
        await page.click(mover.name_(room))
        await settled(page, 'room')
        // the gallery's stand-in opens a file in a frame as wide as the window, and escape goes back to its list
        if (mover.name === 'art') {
          await page.keyboard.press('Enter')
          await settled(page, 'file')
          await page.waitForTimeout(300)
          await page.keyboard.press('Escape')
          await settled(page, 'room')
        }
        await page.waitForTimeout(300)
        await page.keyboard.press('Escape')
        await settled(page, 'home')
        await page.waitForTimeout(400)
        type Rec = { at: string; on: boolean; k: number; cardO: number; card: number[]; pic: number[] }
        const rec = (await page.evaluate(() => (window as unknown as { __rec: unknown[] }).__rec)) as Rec[]
        const far = (a: number[], b: number[]) => Math.max(...a.map((v, i) => Math.abs(v - b[i])))
        const home = rec[0].card
        // the card is never seen anywhere but where home has it
        const seen = rec.filter((r) => r.cardO > 0.004)
        expect(seen.length).toBeGreaterThan(10)
        for (const r of seen) expect(far(r.card, home), `the card, ${r.at}, k ${r.k.toFixed(3)}`).toBeLessThan(0.5)
        // at rest in a room, the room stays put from one frame to the next, except as the view changes
        for (let i = 1; i < rec.length; i++) {
          const a = rec[i - 1], b = rec[i]
          if (a.on || b.on || a.k !== 1 || b.k !== 1 || a.at !== b.at) continue
          expect(far(a.pic, b.pic), `the room, ${b.at}, frame ${i}`).toBeLessThan(0.5)
        }
        // and once home is settled, nothing moves again
        const last = rec[rec.length - 1]
        expect(last.at).toBe('home')
        expect(far(last.card, home)).toBeLessThan(0.5)
      })
    }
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
