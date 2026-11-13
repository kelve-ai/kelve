// Move A, measured as n-ship's notes measure it: going from the card to
// each room and back, as a person does (the pointer rests on the room's name,
// a click, Dot's walk across the card, the move; then escape), every frame
// of the move is presented on time, and nothing is laid out while it moves.
//
// "Presented" is counted from the display compositor's own record of each
// frame it draws and swaps (a Chromium trace), not from a screencast:
// Chromium's screencast drops frames of its own (a quarter of a second
// after a walk, in n-ship and here alike) while the compositor shows it
// swapped every one.
//
// And the card and the room never move except by the move itself: a file,
// escape to its list, escape home, at 1,440 by 900 and 1,280 by 720 (n-ship
// once measured a list against the wider file it was leaving, and
// everything snapped 12 pixels as home settled).

import { expect, test, type Page } from '@playwright/test'

// Frames are timed on a machine running other tests beside these, so a move
// that a busy moment slowed is measured again, up to twice.
test.describe.configure({ mode: 'serial', retries: 2 })

type Ev = { name: string; ts: number; args?: { data?: { message?: string } } }

/** Stamps the trace where a move starts (its first frame) and ends (the frame it gets there). */
async function stampMoves(page: Page) {
  await page.evaluate(() => {
    const m = (window.__art!.handles.shell as { move: { set: (k: number) => void } }).move as unknown as { set: (k: number) => void; on: boolean; to: number }
    const set = m.set.bind(m)
    let going = false
    m.set = (k: number) => {
      set(k)
      if (m.on && !going) { going = true; console.timeStamp('art-move-start') }
      if (m.on && k === m.to) { going = false; console.timeStamp('art-move-end') }
    }
  })
}
const idle = (page: Page, mode: string) =>
  page.waitForFunction((md) => { const s = window.__art!.handles.shell as { mode(): string; busy(): boolean; move: { on: boolean } }; return s.mode() === md && !s.busy() && !s.move.on }, mode, { polling: 'raf' })

for (const room of ['quarters', 'sim', 'port', 'log'] as const) {
  test(`art: move A to ${room} and back presents every frame on time`, async ({ page, browser }, info) => {
    test.skip(info.project.name !== 'desktop', 'measured at a desktop’s size, in Chromium')
    await page.goto('/#/example/art/move?theme=light')
    await page.waitForFunction(() => window.__art?.ready === true)
    await page.waitForTimeout(500)
    await stampMoves(page)
    // Dot starts in the sandbox when the move is to the quarters, so every move here begins with the walk
    if (room === 'quarters') {
      await page.hover('.ag-places [data-go="sim"]')
      await page.click('.ag-places [data-go="sim"]')
      await idle(page, 'list')
      await page.keyboard.press('Escape')
      await idle(page, 'home')
    }
    await page.hover(`.ag-places [data-go="${room}"]`)
    await page.waitForTimeout(300)
    await browser.startTracing(page, { categories: ['devtools.timeline', 'viz'] })
    await page.click(`.ag-places [data-go="${room}"]`)
    await idle(page, 'list')
    await page.waitForTimeout(200)
    await page.keyboard.press('Escape')
    await idle(page, 'home')
    await page.waitForTimeout(200)
    const trace = JSON.parse((await browser.stopTracing()).toString()) as { traceEvents: Ev[] }
    const ev = trace.traceEvents
    const stamps = ev.filter((e) => e.name === 'TimeStamp' && /^art-move-/.test(e.args?.data?.message ?? '')).sort((a, b) => a.ts - b.ts)
    const marks = stamps.map((e) => e.args?.data?.message)
    expect(marks).toEqual(['art-move-start', 'art-move-end', 'art-move-start', 'art-move-end'])
    for (const [leg, i, ms] of [['in', 0, 400], ['out', 2, 340]] as const) {
      const t0 = stamps[i].ts, t1 = stamps[i + 1].ts
      const swaps = ev.filter((e) => e.name === 'Display::DrawAndSwap' && e.ts >= t0 && e.ts <= t1 + 17_000).map((e) => e.ts).sort((a, b) => a - b)
      const gaps = swaps.slice(1).map((t, j) => (t - swaps[j]) / 1000)
      const layouts = ev.filter((e) => e.name === 'Layout' && e.ts > t0 && e.ts < t1).length
      const worst = Math.max(...gaps)
      info.annotations.push({ type: `${room} ${leg}`, description: `${swaps.length} frames swapped over ${((t1 - t0) / 1000).toFixed(0)} ms, the longest gap ${worst.toFixed(1)} ms, ${layouts} layouts` })
      // every frame of the move, at 60 a second (a frame or two of slack for a busy machine)
      expect(swaps.length, `${leg}: frames swapped`).toBeGreaterThanOrEqual(Math.floor(ms / 16.7) - 2)
      expect(worst, `${leg}: the longest gap between frames`).toBeLessThan(35)
      expect(layouts, `${leg}: layouts while it moved`).toBe(0)
    }
  })
}

for (const size of [{ width: 1440, height: 900 }, { width: 1280, height: 720 }]) {
  for (const room of ['sim', 'log'] as const) {
    test(`art: a file, its list, home at ${size.width} by ${size.height} (${room}): nothing moves but the move`, async ({ page }, info) => {
      test.skip(info.project.name !== 'desktop', 'measured at a desktop’s size')
      await page.setViewportSize(size)
      await page.goto('/#/example/art/move?theme=light')
      await page.waitForFunction(() => window.__art?.ready === true)
      await page.waitForTimeout(300)
      // where the card and the room are, every frame
      await page.evaluate(() => {
        const sh = window.__art!.handles.shell as { mode(): string; move: { on: boolean; k: number } }
        const card = document.querySelector<HTMLElement>('.art-card')!, pic = document.querySelector<HTMLElement>('.art-pic')!
        const w = window as unknown as { __rec: unknown[] }
        w.__rec = []
        const tick = () => {
          const c = card.getBoundingClientRect(), p = pic.getBoundingClientRect()
          w.__rec.push({ mode: sh.mode(), on: sh.move.on, k: sh.move.k, cardO: +card.style.opacity, card: [c.x, c.y, c.width, c.height], pic: [p.x, p.y, p.width, p.height] })
          requestAnimationFrame(tick)
        }
        requestAnimationFrame(tick)
      })
      await page.click(`.ag-places [data-go="${room}"]`)
      await idle(page, 'list')
      await page.keyboard.press('Enter')
      await idle(page, 'file')
      await page.waitForTimeout(300)
      await page.keyboard.press('Escape')
      await idle(page, 'list')
      await page.waitForTimeout(300)
      await page.keyboard.press('Escape')
      await idle(page, 'home')
      await page.waitForTimeout(400)
      type Rec = { mode: string; on: boolean; k: number; cardO: number; card: number[]; pic: number[] }
      const rec = (await page.evaluate(() => (window as unknown as { __rec: unknown[] }).__rec)) as Rec[]
      const far = (a: number[], b: number[]) => Math.max(...a.map((v, i) => Math.abs(v - b[i])))
      const home = rec[0].card
      // the card is never seen anywhere but where home has it
      const seen = rec.filter((r) => r.cardO > 0.004)
      expect(seen.length).toBeGreaterThan(10)
      for (const r of seen) expect(far(r.card, home), `the card, ${r.mode}, k ${r.k.toFixed(3)}`).toBeLessThan(0.5)
      // at rest in a room, the room stays put from one frame to the next, except as the view changes
      for (let i = 1; i < rec.length; i++) {
        const a = rec[i - 1], b = rec[i]
        if (a.on || b.on || a.k !== 1 || b.k !== 1 || a.mode !== b.mode) continue
        expect(far(a.pic, b.pic), `the room, ${b.mode}, frame ${i}`).toBeLessThan(0.5)
      }
      // and once home is settled, nothing moves again
      const last = rec[rec.length - 1]
      expect(last.mode).toBe('home')
      expect(far(last.card, home)).toBeLessThan(0.5)
    })
  }
}
