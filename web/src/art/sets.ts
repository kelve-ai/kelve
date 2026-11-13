// The sets. A set is a room at its full size: the quarters, Outside's room
// (`port`, the way out) and the log (the same rooms as on the card, in the
// same colours, drawn large), and the street Outside leads to, for "The same
// table". The sandbox is the workshop, and a session in the log is the
// person's own place (workshop/). Every set is 72 rows with its floor on row
// 54, as the workshop is, so a pixel is one size in every room.
//
// Scenes send a set small commands ("hatch 1", "you emote ?"). Things answer
// when they are touched: the stage notes when each prop last changed
// (`sc.at`) and what it was before (`sc.was`). `s` is what the card
// remembers (whose colours, what is on the shelf, whether it is on).
//
// The prototype's sets.js, typed.

import { FLOOR, H, ITEMS } from './agent'
import { flick, type CardState } from './card'
import { K, PAL } from './palette'
import { A, disk, glow, P, R, rng, rows, text } from './pixels'

/** A scene's props: whatever its set reads (`hatch`, `book`, `board`, `card`, ...). */
export type Props = Record<string, number | string | null | undefined>

/** What a set is drawn from: its props, and when each last changed. */
export interface SetScene {
  p: Props
  at: Record<string, number>
}

export interface SetDef {
  /** How wide it is, in pixels; every set is 72 tall. */
  w: number
  draw(sc: SetScene, now: number, s: CardState): void
  /** Drawn over everyone in it. */
  front?(sc: SetScene, now: number, s: CardState): void
}

export type SetId = 'quarters' | 'port' | 'log' | 'bistro'

const num = (v: unknown, d = 0): number => (typeof v === 'number' ? v : d)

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

/* ---------- the way out ---------- */
const port: SetDef = {
  w: 122,
  draw(sc, now, s) {
    const open = sc.p.hatch == null ? s.hatch : num(sc.p.hatch), e = now - (sc.p.hatchAt == null ? -1e9 : num(sc.p.hatchAt))
    R(0, 0, 122, FLOOR, '#2a3856'); R(0, 0, 122, 4, '#1f2a44'); for (let x = 24; x < 96; x += 24) R(x, 4, 1, 46, '#243150'); R(0, 50, 122, 4, '#33436a'); R(0, 50, 122, 1, '#40527c')
    R(0, FLOOR, 122, 18, '#1e2840'); R(0, FLOOR, 122, 1, '#40527c'); for (let x = 4; x < 122; x += 14) R(x, FLOOR + 7, 7, 1, '#243150'); for (let x = 11; x < 122; x += 14) R(x, FLOOR + 13, 7, 1, '#243150')
    /* where it has been, and where it might go */
    R(8, 10, 40, 19, K.hull0); R(8, 10, 40, 1, K.hull2)
    for (let j = 0; j < 5; j++) for (let i = 0; i < 7; i++) if ((i * 7 + j * 3 + ((now / 1600) | 0) * (j + 1)) % 5 > 1) R(11 + i * 5, 13 + j * 3, 4, 1, j === 0 ? K.gold : K.goldD)
    R(10, 46, 26, 2, K.wood2); R(12, 48, 1, 6, K.wood0); R(33, 48, 1, 6, K.wood0)
    R(42, 43, 14, 11, K.coralD); R(42, 43, 14, 1, K.coral); R(46, 40, 6, 3, K.hull0); R(47, 41, 4, 2, '#2a3856'); R(48, 47, 2, 2, K.gold)
    for (let x = 78; x < 122; x += 4) R(x, FLOOR + 1, 2, 2, (x / 4) % 2 ? K.gold : K.ink)
    /* the hatch: daylight behind a shutter that is down, ajar, or up */
    R(95, 7, 24, 47, K.steelD); R(97, 9, 20, 45, K.skyL); R(97, 44, 20, 10, '#dccba9'); R(97, 43, 20, 1, '#b9a888')
    const shut = Math.round(45 * (1 - open))
    if (shut > 0) { R(97, 9, 20, shut, K.steel); for (let j = 2; j < shut - 1; j += 4) R(98, 9 + j, 18, 1, K.steelD); R(97, 9 + shut - 1, 20, 1, K.gold); if (shut > 12) R(105, 9 + shut - 6, 4, 2, K.steelD) }
    if (open > 0) { for (let j = Math.round(40 * (1 - open)); j < 40; j++) A(95 - j, 14 + j, j + 2, 1, K.sky, 0.11); A(96 - Math.round(64 * open), FLOOR, Math.round(64 * open), 3, K.sky, 0.28) }
    /* its lamp: red while it is shut; it catches before it holds green */
    R(103, 1, 8, 5, K.hull0); R(104, 2, 6, 3, open >= 0.9 ? (flick(e) ? K.green : '#2c5a3c') : open > 0 ? K.gold : Math.floor(now / 700) % 2 ? K.red : '#7c3a34')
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

/* ---------- outside: a street of restaurants, on a Friday evening ----------
   On the right, the place every standard agent found: five stars, a big
   window with table six in it, a host at a stand with a book, and a board.
   On the left, round the corner, a small café with one table by its window.
   Things here answer when they are touched: the book thickens as it is
   written in, the board says FULL, a card goes on the café's table once it
   is booked. */
const BI = { sky0: '#232b52', sky1: '#2e3864', sky2: '#454f80', sky3: '#77729a', green: '#2f4a3e', green2: '#24392f', green3: '#3f604f', gold: '#e9b44c', goldD: '#b98530', warm: '#f3c56b', room: '#5a3426', room2: '#8a5a3c', pave: '#b9b2a4', pave2: '#a8a092', kerb: '#8f887b', road: '#34374a', terra: '#c7704f', terra2: '#a85a3e', terra3: '#8a4a34', cream: '#f1e6ca', glass: '#f5d9a0', alley: '#1c2036', chalk: '#e9e4d6', board: '#2a2f2b', leaf: '#5f8f6f', leaf2: '#7fb38c' }
const star = (x: number, y: number, col: string) => rows(x, y, ['..#..', '#####', '.###.', '.#.#.'], { '#': col })
const sconce = (x: number) => { glow(x + 1, 16, 7, BI.warm, 0.05); R(x, 16, 3, 3, BI.goldD); R(x, 15, 3, 1, BI.warm) }
const chalk = (x: number, y: number, w: number) => { for (let i = 0; i < w; i++) if ((i * 7 + y) % 5) P(x + i, y + (i % 4 === 1 ? -1 : 0), BI.chalk) }
const bistro: SetDef = {
  w: 232,
  draw(sc, now) {
    const p = sc.p, fl = Math.floor(now / 380) % 2
    /* an evening sky, in bands, and its first stars */
    R(-40, -90, 312, 40, BI.sky0); R(-40, -50, 312, 22, BI.sky1); R(-40, -28, 312, 18, BI.sky2); R(-40, -10, 312, 14, BI.sky3)
    P(18, -62, PAL.cream); P(70, -40, PAL.cream2); P(204, -58, PAL.cream); P(250, -44, PAL.cream2)
    /* the pavement, the kerb, the road */
    R(-40, FLOOR, 312, 16, BI.pave); for (let x = -36; x < 272; x += 16) R(x, FLOOR + 1, 1, 9, BI.pave2); R(-40, FLOOR + 10, 312, 1, BI.pave2); R(-40, FLOOR, 312, 1, BI.kerb)
    R(-40, FLOOR + 14, 312, 2, BI.kerb); R(-40, FLOOR + 16, 312, 70, BI.road); for (let x = -30; x < 272; x += 24) R(x, FLOOR + 30, 10, 1, '#4a4e63')

    /* round the corner: a small café, nearly empty */
    R(-40, -16, 128, 2, BI.terra3); R(-40, -14, 128, 68, BI.terra); R(-40, 50, 128, 4, BI.terra2)
    text('CAFE', 21, -1, BI.cream)
    for (let i = 0; i < 10; i++) { R(8 + i * 4, 6, 4, 5, i % 2 ? BI.cream : BI.leaf); P(9 + i * 4, 11, i % 2 ? BI.cream : BI.leaf); P(10 + i * 4, 11, i % 2 ? BI.cream : BI.leaf) }
    R(8, 13, 40, 29, BI.terra2); R(9, 14, 38, 27, BI.glass); glow(28, 26, 12, '#fff1cf', 0.07); R(9, 34, 38, 7, '#e3c48a')
    R(20, 30, 16, 2, BI.room2); R(27, 32, 2, 8, BI.room)
    R(14, 27, 2, 13, BI.room); R(14, 34, 5, 1, BI.room); R(40, 27, 2, 13, BI.room); R(37, 34, 5, 1, BI.room)
    R(27, 27, 2, 3, BI.cream); P(27 + fl, 26, BI.warm)
    if (p.card === 'held') { R(21, 28, 4, 2, '#fffaf0'); P(22, 28, BI.room2) }
    R(7, 41, 42, 2, BI.terra3)
    R(54, 14, 14, 40, BI.terra3); R(55, 15, 12, 39, BI.room); R(56, 17, 10, 14, BI.glass); P(64, 36, BI.gold)
    R(74, 47, 8, 7, BI.terra3); R(75, 41, 2, 6, BI.leaf); R(78, 39, 2, 8, BI.leaf); R(80, 43, 2, 4, BI.leaf2); P(76, 40, BI.leaf2)

    /* between them, an alley, and a street lamp */
    R(88, -14, 8, 68, BI.alley)
    glow(92, 0, 11, BI.warm, 0.05); R(91, 1, 2, 53, '#3b3f55'); R(89, -3, 6, 2, '#3b3f55'); R(90, -1, 4, 2, BI.warm)

    /* the place everyone found */
    R(96, -42, 176, 2, BI.green3); R(96, -40, 176, 94, BI.green); R(96, 50, 176, 4, BI.green2)
    /* its sign, and its five stars */
    R(110, -1, 64, 11, BI.green2); R(110, 9, 64, 1, BI.goldD); text('BISTRO', 114, 2, BI.gold)
    for (let i = 0; i < 5; i++) star(140 + i * 6, 2, BI.gold)
    sconce(99); sconce(186)
    /* its big window, and table six in it, by the glass */
    R(104, 13, 58, 29, BI.goldD); R(105, 14, 56, 27, BI.room); glow(133, 27, 16, BI.warm, 0.06); R(105, 34, 56, 7, '#4a2a1e')
    R(132, 14, 1, 4, BI.goldD); R(129, 18, 7, 2, BI.gold); R(130, 20, 5, 1, BI.warm)
    R(121, 29, 24, 2, BI.cream); R(132, 31, 2, 9, BI.room2); R(117, 25, 2, 15, BI.room2); R(117, 33, 6, 1, BI.room2); R(147, 25, 2, 15, BI.room2); R(143, 33, 6, 1, BI.room2)
    R(132, 26, 2, 3, BI.cream); P(132 + fl, 25, BI.warm)
    R(103, 42, 60, 2, BI.green3)
    /* its door */
    R(194, 10, 18, 44, BI.goldD); R(195, 11, 16, 43, BI.room); R(197, 13, 12, 16, '#d9a560'); R(203, 13, 1, 16, BI.goldD); P(209, 34, BI.gold)
    /* the host's stand, and the book, thicker with every booking */
    const th = Math.max(1, Math.min(4, Math.ceil(num(p.book) / 11)))
    R(168, 39, 10, 15, '#3a2a22'); R(167, 38, 12, 2, BI.room2)
    R(168, 38 - th, 10, th, BI.cream); R(173, 38 - th, 1, th, PAL.cream2); if (th > 1) R(169, 38 - th, 3, 1, '#fffaf0')
    /* the board on the pavement */
    R(213, 32, 19, 20, '#6b4a3a'); R(214, 33, 17, 16, BI.board); R(213, 52, 2, 2, '#6b4a3a'); R(230, 52, 2, 2, '#6b4a3a')
    if (p.board === 'full') text('FULL', 215, 38, BI.chalk)
    else { chalk(216, 36, 11); chalk(216, 40, 13); chalk(216, 44, 8) }
  },
}

export const SETS: Record<SetId, SetDef> = { quarters, port, log, bistro }
