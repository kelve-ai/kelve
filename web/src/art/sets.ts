// The sets. A set is a room at its full size: the quarters and the log (the
// same rooms as on the card, in the same colours, drawn large). The sandbox
// is the workshop, and a session in the log is the person's own place
// (workshop/). Every set is 72 rows with its floor on row 54, as the
// workshop is, so a pixel is one size in every room. `s` is what the card
// remembers (whose colours, what is on the shelf, whether it is on).
//
// The prototype's sets.js, typed.

import { FLOOR, H, ITEMS } from './agent'
import { flick, type CardState } from './card'
import { K } from './palette'
import { A, disk, glow, P, R, rng, rows } from './pixels'

/** A scene's props: whatever its set reads. */
export type Props = Record<string, number | string | null | undefined>

/** What a set is drawn from: its props. */
export interface SetScene {
  p: Props
}

export interface SetDef {
  /** How wide it is, in pixels; every set is 72 tall. */
  w: number
  draw(sc: SetScene, now: number, s: CardState): void
  /** Drawn over everyone in it. */
  front?(sc: SetScene, now: number, s: CardState): void
}

export type SetId = 'quarters' | 'log'

/* ---------- its quarters ---------- */
const quarters: SetDef = {
  w: 122,
  draw(_sc, now, s) {
    const col = s.col, e = now - (s.offAt == null ? -1e9 : s.offAt), lit = s.off ? e < 140 && e > 70 : flick(e)
    R(0, 0, 122, FLOOR, K.plum1); R(0, 0, 122, 4, K.plum0); for (let x = 30; x < 122; x += 31) R(x, 4, 1, 31, '#463049'); R(0, 36, 122, 18, K.plum0); R(0, 35, 122, 1, K.plum2)
    R(0, FLOOR, 122, 18, '#2c1f35'); R(0, FLOOR, 122, 1, K.plum2); for (let x = 9; x < 122; x += 17) R(x, FLOOR + 1, 1, 17, '#35263e'); R(0, FLOOR + 9, 122, 1, '#35263e')
    /* a porthole of its own */
    disk(22, 20, 9, K.plum2); disk(22, 20, 8, K.night0); P(19, 17, K.hull3); P(25, 23, K.gold); P(21, 25, K.hull2); P(27, 16, K.hull2); P(17, 21, K.teal2); if (Math.floor(now / 900) % 3) P(24, 18, K.paper)
    R(40, 10, 19, 14, K.gold); R(41, 11, 17, 12, K.sky); R(41, 18, 17, 5, K.green); R(46, 16, 6, 2, K.green); R(52, 12, 3, 3, K.lamp)
    /* the shelf: a plant, and whatever it has brought home */
    R(68, 28, 40, 1, K.wood2); R(70, 29, 1, 2, K.wood1); R(105, 29, 1, 2, K.wood1)
    R(71, 23, 5, 5, K.coralD); R(71, 23, 5, 1, K.coral); R(72, 17, 1, 6, K.green); R(74, 19, 1, 4, K.green); R(73, 15, 1, 3, K.greenL); P(75, 18, K.greenL)
    if (s.shelf.wrench) rows(83, 23, ITEMS.wrench.art, ITEMS.wrench.map)
    if (s.shelf.menu) rows(93, 25, ITEMS.menu.art, ITEMS.menu.map)
    /* the bed, with a blanket in its own colour */
    R(116, 30, 3, 24, K.wood1); R(76, 46, 42, 4, K.wood0); R(77, 50, 2, 4, K.wood0); R(114, 50, 2, 4, K.wood0)
    R(78, 42, 38, 4, K.cream); R(78, 40, 26, 6, col[0]); R(78, 40, 26, 1, col[2]); R(78, 45, 26, 1, col[1]); R(106, 38, 9, 4, K.paper)
    /* a lamp, and its light */
    if (lit) glow(8, 32, 15, K.lamp, 0.04)
    R(3, 45, 12, 1, K.wood2); R(8, 46, 1, 8, K.wood1); R(8, 38, 1, 7, K.goldD); R(4, 32, 9, 5, lit ? K.lamp : K.plum2); R(5, 31, 7, 1, lit ? K.lamp : K.plum2); R(4, 36, 9, 1, lit ? K.gold : K.plum0)
    R(22, FLOOR + 3, 46, 4, col[1]); R(24, FLOOR + 4, 42, 2, col[0]); for (let i = 0; i < 42; i += 4) P(25 + i, FLOOR + 4, col[2])
  },
  front(_sc, now, s) {
    const e = now - (s.offAt == null ? -1e9 : s.offAt)
    if (s.off && !(e < 140 && e > 70)) A(0, 0, 122, H, '#0c0c1e', 0.5)
  },
}

/* ---------- the log: where the ship keeps what happened outside it ----------
   The room on the card, drawn large: shelves of sessions, a ladder to reach
   them, and a desk with a lamp to read one at. Nothing is worked on here. A
   session opens out to the place it happened in. */
const LOGC = ['#a5523f', K.goldD, '#2e7c85', K.hull2, K.cream, '#8a4f6c', K.pcb]
const log: SetDef = {
  w: 122,
  draw() {
    R(0, 0, 122, FLOOR, '#3a2f40'); R(0, 0, 122, 4, '#2c2333'); for (let x = 28; x < 122; x += 31) R(x, 4, 1, 46, '#342a3a')
    R(0, 50, 122, 4, '#4a3d52'); R(0, 50, 122, 1, '#6a5a72')
    R(0, FLOOR, 122, 18, '#2a2231'); R(0, FLOOR, 122, 1, '#6a5a72'); for (let x = 7; x < 122; x += 19) R(x, FLOOR + 1, 1, 17, '#322838'); R(0, FLOOR + 9, 122, 1, '#322838')
    /* the shelves: every session it has had, a spine each */
    R(5, 7, 70, 46, '#2f2636'); R(4, 6, 72, 1, K.wood2); R(4, 7, 1, 47, K.wood0); R(75, 7, 1, 47, K.wood0)
    const r = rng(11)
    ;[17, 29, 41].forEach((sy, row) => {
      R(5, sy, 70, 1, K.wood1)
      let bx = 6
      while (bx < 72) {
        const h = 6 + ((r() * 4) | 0), w = r() < 0.28 ? 3 : 2, col = LOGC[(r() * LOGC.length) | 0]
        if (r() < 0.1) { bx += 3; continue }
        if (row === 1 && bx > 58) break
        R(bx, sy - h, w, h, col); P(bx, sy - h, 'rgba(255,255,255,0.18)'); if (w === 3) P(bx + 1, sy - h + 2, K.paper)
        bx += w + (r() < 0.16 ? 1 : 0)
      }
    })
    /* the newest, at the end of a row: files, one of them not quite pushed home */
    ;[61, 64, 67].forEach((x, i) => { R(x, 22 + (i === 2 ? 1 : 0), 2, 7 - (i === 2 ? 1 : 0), '#e3c27a'); P(x, 23 + (i === 2 ? 1 : 0), K.paper) })
    R(70, 21, 3, 8, '#e3c27a'); P(71, 23, K.paper); P(71, 25, K.red)
    /* and boxes of the old ones, along the floor */
    for (let i = 0; i < 6; i++) { const x = 7 + i * 11; R(x, 44, 9, 9, i % 3 === 1 ? '#8f7f6a' : '#a39178'); R(x, 44, 9, 1, '#bba98e'); R(x + 2, 47, 5, 3, K.paper); R(x + 3, 48, 3, 1, K.cloneD) }
    /* a ladder on a rail */
    R(4, 4, 84, 1, K.hull2); R(79, 4, 1, 50, K.wood2); R(86, 4, 1, 50, K.wood2); for (let y = 10; y < 52; y += 7) R(80, y, 6, 1, K.wood1)
    /* the desk: a session open on it, under a lamp */
    glow(108, 36, 17, K.lamp, 0.045)
    R(92, 45, 28, 2, K.wood1); R(92, 45, 28, 1, K.wood2); R(94, 47, 2, 7, K.wood0); R(116, 47, 2, 7, K.wood0)
    R(95, 42, 15, 3, K.paper); R(102, 41, 1, 4, K.cloneD); R(96, 43, 5, 1, K.cloneD); R(104, 43, 5, 1, K.cloneD); P(104, 42, K.red)
    R(116, 31, 1, 14, K.hull3); R(110, 30, 7, 1, K.hull3); R(107, 31, 6, 3, K.gold); R(108, 34, 4, 1, K.lamp); R(114, 44, 5, 1, K.hull3)
  },
}

export const SETS: Record<SetId, SetDef> = { quarters, log }
