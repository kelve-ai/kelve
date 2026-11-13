// The workshop's rig: a figure drawn from any look, what is over its head,
// and the things that fly, puff and spark.
//
// A look is the 11 by 11 grid the card's characters use (# body, d dark,
// l light), three colours and where its eyes sit. The rig reads the grid
// into parts it can move: whatever is thin at the top sways, the body leans,
// squashes and stretches a row at a time, the legs step. Arms are not in the
// grid: each is a line from a shoulder to a hand, set by an angle and a
// length, so any look can do every verb.
//
// The prototype's ws.js (its first half), typed.

import { FLOOR } from '../agent'
import { PAL, type Colours } from '../palette'
import { ctx, disc, line, P, R, rows } from '../pixels'

/** The workshop is 224 pixels wide, 72 tall, its floor on row 54; its film runs at 24 frames a second. */
export const RW = 224
export const FPS = 24
export const FR = 1000 / FPS

export interface RigShape {
  r: readonly string[]
  ey: number
  ex?: readonly [number, number]
  small?: number
}

export const RIG_SHAPES: Record<'you' | 'std' | 'help' | 'helps', RigShape> = {
  you: { r: ['.....#.....', '.....d.....', '.#########.', '.#l#######.', '.#########.', '.#########.', '.#########.', '.ddddddddd.', '...d...d...', '..dd...dd..', '...........'], ey: 4 },
  std: { r: ['...........', '...#####...', '..#l#####..', '.#l#######.', '.#########.', '.#########.', '.#########.', '.#########.', '..ddddddd..', '..dd...dd..', '...........'], ey: 4 },
  /* the helpers: a smaller one of each */
  help: { r: ['...#...', '.#####.', '.#l###.', '.#####.', '.#####.', '.ddddd.', '.d...d.'], ey: 3, ex: [2, 4], small: 1 },
  helps: { r: ['.......', '..###..', '.#l###.', '.#####.', '.#####.', '.ddddd.', '.d...d.'], ey: 3, ex: [2, 4], small: 1 },
}

/** A look, read into parts the rig can move. `kind` 0 is yours (eyes two tall); 1 a standard one's (one). */
export interface Rig {
  r: readonly string[]
  w: number
  ey: number
  ex: readonly [number, number]
  col: Colours
  kind: number
  top: number
  bottom: number
  legTop: number
  bodyTop: number
  left: number
  right: number
  small: boolean
  mid: number
}

export function makeRig(sh: RigShape, col: Colours, kind: number): Rig {
  const r = sh.r, n = r.length, w = r[0].length, cnt = r.map((row) => [...row].filter((ch) => ch !== '.').length), ey = sh.ey
  let bottom = n - 1
  while (cnt[bottom] === 0) bottom--
  let top = 0
  while (cnt[top] === 0) top++
  let legTop = bottom
  while (legTop - 1 > ey + 2 && cnt[legTop - 1] <= 4) legTop--
  let bodyTop = top
  while (bodyTop < ey - 1 && cnt[bodyTop] <= 3) bodyTop++
  let left = w, right = 0
  for (let y = ey; y <= Math.min(ey + 2, legTop - 1); y++)
    [...r[y]].forEach((ch, x) => {
      if (ch !== '.') {
        left = Math.min(left, x)
        right = Math.max(right, x)
      }
    })
  return { r, w, ey, ex: sh.ex ?? [3, 7], col, kind, top, bottom, legTop, bodyTop, left, right, small: !!sh.small, mid: (w - 1) / 2 }
}

/** The four figures the workshop knows by name; `you` is set to the person's look (`rigFor`). */
export const RIGS: Record<'you' | 'std' | 'help' | 'helps', Rig> = {
  you: makeRig(RIG_SHAPES.you, ['#e8684a', '#c44d33', '#f6a48d'], 0),
  std: makeRig(RIG_SHAPES.std, ['#a3a8be', '#7e839c', '#cdd1df'], 1),
  help: makeRig(RIG_SHAPES.help, ['#f08e6f', '#cf6a4c', '#fbc4b0'], 1),
  helps: makeRig(RIG_SHAPES.helps, ['#b6bbce', '#8b90a8', '#d9dce8'], 1),
}

/** The rig for a character's look: its grid, its colours and its eyes. */
export function rigFor(shape: { r: readonly string[]; ey: number; ex?: readonly [number, number] }, col: Colours, eyes: number): Rig {
  return makeRig({ r: shape.r, ey: shape.ey, ex: shape.ex }, col, eyes === 1 ? 1 : 0)
}

/** One frame of an item: its art, and which pixel of it sits on the hand. */
export interface ItemFrame {
  art: readonly string[]
  ax: number
  ay: number
  map?: Record<string, string>
}
/** Something a hand can hold: one frame, several, or drawn by code. */
export interface Item {
  art?: readonly string[]
  ax?: number
  ay?: number
  map?: Record<string, string>
  frames?: readonly ItemFrame[]
  noflip?: boolean
  draw?: (x: number, y: number, a: Fig, flip: boolean) => void
}
/** What a hand can hold, as the room's skin dresses it: filled in by the room for each frame it draws. */
export const ITEMS: Record<string, Item> = {}

const frameOf = (it: Item, i: number): ItemFrame => (it.frames ? it.frames[Math.max(0, Math.min(it.frames.length - 1, i))] : { art: it.art ?? [], ax: it.ax ?? 0, ay: it.ay ?? 0, map: it.map })

const GLYPH: Record<string, readonly string[]> = {
  '?': ['.###.', '...#.', '..#..', '.....', '..#..'], '!': ['..#..', '..#..', '..#..', '.....', '..#..'],
  '✓': ['.....', '....#', '#..#.', '.##..', '.....'],
}

/** An arm: its angle (0 pointing outward, 90 down, -90 up) and its length. */
export type ArmPose = readonly [number, number]

/**
 * The pose of one figure this frame. x (left of its grid), y (off the
 * floor), sqA and sqB (rows added or taken above and below the eyes), lean,
 * turn (-2..2), gx gy (gaze), eyes, aL aR, wk (steps walked), fL fR (a foot
 * lifted), hold hh hf (what is in which hand, and its frame), ant (how far
 * the top sways), and what is over its head (em, emk, emn, emt, emc, emd).
 */
export interface Fig {
  id: string
  look: Rig
  x: number
  y: number
  sqA: number
  sqB: number
  lean: number
  turn: number
  gx: number
  gy: number
  eyes: string
  aL: ArmPose
  aR: ArmPose
  wk: number
  fL: number
  fR: number
  hold: string | null
  hh: string
  hf: number
  em: string
  emk: number
  emn: number
  emt: number
  emc: number
  emd: number
  on: number
  in: number
  life: number
  dot: number
  grip: number
  grey: number
  ant: number
  /** A standard one: no bob, no reach. */
  stiff?: boolean
  gripAt?: [number, number]
  _top?: number
  _mid?: number
  _hands?: Record<string, [number, number]>
  _eyeY?: number
}

/** Draws one figure, as its pose says. */
export function figure(a: Fig): void {
  const L = a.look, col = L.col, x0 = Math.round(a.x)
  const hop = Math.round(a.y || 0), wk = a.wk || 0, sw = Math.floor(wk) % 2, f = wk - Math.floor(wk), moving = f > 0.001
  const bob = moving && !a.stiff && f > 0.3 && f < 0.8 ? 1 : 0
  /* body rows, from the top: squash takes the row over the eyes, stretch repeats the row under them */
  let list: number[] = []
  for (let y = L.bodyTop; y < L.legTop; y++) list.push(y)
  const sqA = Math.round(a.sqA || 0), sqB = Math.round(a.sqB || 0)
  if (sqA < 0) list = list.filter((y) => y !== L.ey - 1)
  if (sqA > 0) list.splice(list.indexOf(L.ey - 1), 0, L.ey - 1)
  for (let k = 0; k < sqB; k++) list.splice(list.indexOf(L.ey + 2), 0, L.ey + 2)
  if (sqB < 0) list = list.filter((y) => y !== L.ey + 2)
  const nl = L.bottom - L.legTop + 1, by = FLOOR - 1 - nl - hop - bob, n = list.length, lean = Math.round(a.lean || 0)
  const off = (i: number) => (n > 1 ? Math.round((lean * (n - 1 - i)) / (n - 1)) : 0)
  const yOf = (i: number) => by - (n - 1 - i)
  const px = (x: number, y: number, colr: string) => P(x0 + x, y, colr)
  const tone = (ch: string) => (ch === '#' ? col[0] : ch === 'd' ? col[1] : col[2])
  /* legs: the one that swings lifts and reaches; the other is planted */
  const lift = (side: number) => {
    let l = side ? a.fR || 0 : a.fL || 0
    if (moving && sw === side && f > 0.12 && f < 0.72) l = Math.max(l, 1)
    return Math.round(l)
  }
  const dir = Math.sign(a.turn || 0)
  for (let y = L.legTop; y <= L.bottom; y++)
    for (let x = 0; x < L.w; x++) {
      const ch = L.r[y][x]
      if (ch === '.') continue
      const side = x > L.mid ? 1 : 0, lf = lift(side), reach = moving && !a.stiff ? (sw === side ? (f > 0.45 ? dir : 0) : f > 0.45 ? -dir : 0) : 0
      if (lf && y === L.legTop && nl > 1) continue
      px(x + reach, FLOOR - 1 - (L.bottom - y) - hop - lf, tone(ch))
      if (bob && !lf && y === L.legTop) px(x + reach, FLOOR - 2 - (L.bottom - y) - hop, tone(ch))
    }
  /* the body */
  list.forEach((gy, i) => {
    const row = L.r[gy], o = off(i), y = yOf(i)
    for (let x = 0; x < L.w; x++) if (row[x] !== '.') px(x + o, y, tone(row[x]))
  })
  /* whatever is thin at the top follows the body late */
  const sway = a.ant || 0, nt = L.bodyTop - L.top
  for (let y = L.top; y < L.bodyTop; y++) {
    const k = (L.bodyTop - y) / nt, row = L.r[y]
    for (let x = 0; x < L.w; x++) if (row[x] !== '.') px(x + off(0) + Math.round(sway * k), yOf(0) - (L.bodyTop - y), tone(row[x]))
  }
  /* eyes */
  const ei = list.indexOf(L.ey), eo = off(ei), eyY = yOf(ei), t = Math.round(a.turn || 0), gx = Math.round(a.gx || 0), gy = Math.round(a.gy || 0)
  let e0 = L.ex[0], e1 = L.ex[1]
  if (!L.small) {
    if (t === 1 || t === -1) { e0 += t; e1 += t }
    if (t === 2) { e0 += 2; e1 += 1 }
    if (t === -2) { e0 -= 1; e1 -= 2 }
  } else {
    e0 += Math.sign(t)
    e1 += Math.sign(t)
  }
  e0 += gx
  e1 += gx
  const lo = L.left + 1, hi = L.right - 1
  if (e1 > hi) { e0 -= e1 - hi; e1 = hi }
  if (e0 < lo) { e1 += lo - e0; e0 = lo }
  for (const [x, dy] of [[e0 - 1, 2], [e1 + 1, 2]]) if (!L.small && L.kind === 0 && x >= L.left && x <= L.right) px(x + eo, eyY + dy, col[2])
  const ink = PAL.ink, eyes = a.eyes || 'open'
  const eye = (x: number) => {
    const X = x + eo, Y = eyY + gy
    if (L.kind === 1) {
      if (eyes === 'shut') return
      px(X, Y + 1, ink)
      if (eyes === 'wide') px(X, Y, ink)
      return
    }
    if (eyes === 'shut') { px(X, Y + 1, col[1]); return }
    if (eyes === 'half') { px(X, Y + 1, ink); return }
    if (eyes === 'glad') { px(X - 1, Y + 1, ink); px(X, Y, ink); px(X + 1, Y + 1, ink); return }
    if (eyes === 'wide') { px(X, Y - 1, ink); px(X, Y, ink); px(X, Y + 1, ink); return }
    px(X, Y, ink)
    px(X, Y + 1, ink)
  }
  eye(e0)
  eye(e1)
  /* arms: a line from the shoulder to the hand */
  const si = list.indexOf(L.ey + 2) < 0 ? Math.min(n - 1, ei + 2) : list.indexOf(L.ey + 2), sy = yOf(si), so = off(si), hands: Record<string, [number, number]> = {}
  const arm = (side: number, pose: ArmPose | null | undefined) => {
    if (!pose) return
    const s = side ? 1 : -1, shx = x0 + (side ? L.right + 1 : L.left - 1) + so, ang = (pose[0] * Math.PI) / 180, len = pose[1]
    const hx = shx + s * Math.round(len * Math.cos(ang)), hy = sy + Math.round(len * Math.sin(ang))
    if (side && a.gripAt) {
      hands.R = a.gripAt
      line(shx, sy, a.gripAt[0], a.gripAt[1], col[0])
      return
    }
    hands[side ? 'R' : 'L'] = [hx, hy]
    if (len < 0.5) return
    line(shx, sy, hx, hy, col[0])
    P(hx, hy, len >= 2.5 ? col[2] : col[0])
  }
  arm(0, a.aL)
  arm(1, a.aR)
  hands.T = [x0 + Math.floor(L.w / 2) + off(0), yOf(0) - 1]
  /* an arm turned behind its back has whatever it holds behind it too */
  const hh = a.hh || 'R', hid = hh === 'L' ? a.aL : a.aR, behind = hh !== 'T' && hid && hid[0] > 100 && !a.gripAt
  if (a.hold && ITEMS[a.hold] && !behind) {
    const it = ITEMS[a.hold], h = hands[hh] ?? [x0 + L.right + 1, sy]
    const fr = frameOf(it, Math.round(a.hf || 0))
    const flip = hh === 'L' && !it.noflip
    if (it.draw) it.draw(h[0], h[1], a, flip)
    else {
      const art = flip ? fr.art.map((r) => [...r].reverse().join('')) : fr.art, ax = flip ? fr.art[0].length - 1 - fr.ax : fr.ax
      rows(h[0] - ax, h[1] - fr.ay, art, fr.map ?? it.map ?? {})
    }
  }
  a._top = yOf(0) - nt
  a._mid = x0 + Math.floor(L.w / 2) + off(0)
  a._hands = hands
  a._eyeY = eyY
}

/** What is over its head: a question, a thought, something said. */
export function figBubble(a: Fig): void {
  const em = a.em
  if (!em || em === 'none') return
  const k = a.emk == null ? 1 : a.emk
  if (k <= 0.02) return
  const cx = a._mid ?? 0, base = (a._top ?? 0) - 2 + (k < 0.99 ? 1 : 0)
  if (k < 0.5) { R(cx - 1, base - 3, 3, 3, PAL.cream); return }
  if (em === 'dots') {
    /* a thought: a small cloud, its dots arriving one by one */
    const x = cx - 6, y = Math.max(1, base - 9)
    R(x + 2, y, 9, 7, PAL.cream); R(x + 1, y + 1, 11, 5, PAL.cream); R(x + 3, y - 1, 3, 1, PAL.cream); R(x + 7, y - 1, 4, 1, PAL.cream)
    P(cx - 1, y + 8, PAL.cream); P(cx - 2, y + 8, PAL.cream); P(cx - 1, y + 10, PAL.cream2)
    const nd = a.emn || 0, lit = a.emc > 0.5
    for (let i = 0; i < 3; i++) if (nd > i + 0.01) R(x + 2 + i * 3, y + 2 + (nd - i < 0.5 ? 1 : 0), 2, 2, lit ? PAL.warm2 : PAL.ink)
    return
  }
  if (em === 'lines') {
    /* something said: lines of it, and a tail towards whoever hears */
    const x = cx - 5, y = Math.max(1, base - 9), nl = Math.round(a.emn || 0), d = a.emd || -1
    R(x + 1, y, 9, 8, PAL.cream); R(x, y + 1, 11, 6, PAL.cream); P(cx + d, y + 8, PAL.cream); P(cx + d * 2, y + 8, PAL.cream); P(cx + d * 2, y + 9, PAL.cream)
    const ws = [7, 5, 6]
    for (let i = 0; i < Math.min(3, nl); i++) {
      const ly = y + 1 + i * 2 + (nl === 1 ? 2 : nl === 2 ? 1 : 0)
      R(x + 2, ly, ws[i] - (a.emt ? 1 : 0), 1, PAL.ink)
      if (i < Math.round(a.emt || 0)) P(x + 9, ly, PAL.green2)
    }
    return
  }
  const g = GLYPH[em]
  if (!g) return
  const x = cx - 4, y = Math.max(1, base - 10)
  R(x + 1, y, 7, 9, PAL.cream); R(x, y + 1, 9, 7, PAL.cream); P(cx - 1, y + 9, PAL.cream); P(cx, y + 9, PAL.cream); P(cx - 1, y + 10, PAL.cream)
  rows(x + 2, y + 2, g, { '#': em === '✓' ? PAL.green2 : PAL.ink })
}

/* ---------- things that fly, puff and spark ----------
   Each is a few frames, drawn from how old it is. */
export interface FxEvent {
  kind: FxKind
  /** When it starts, in the clip. */
  t: number
  x: number
  y: number
  s?: number
  col?: string
  col2?: string
  rise?: number
  drift?: number
  dir?: number
  /** How many frames it lasts (a throw, a falling slip). */
  n?: number
  x1?: number
  y1?: number
  h?: number
  item?: string
  spin?: number
  bow?: number
}
type FxDef = { life: number; draw(o: FxEvent, f: number): void }
export const FX = {
  spark: { life: 4, draw(o, f) { const { x, y } = o, s = o.s ?? 1; if (f === 0) { P(x, y, PAL.cream); P(x - 1, y, PAL.warm); P(x + 1, y, PAL.warm); P(x, y - 1, PAL.warm); if (s > 1) { P(x - 2, y - 1, PAL.warm); P(x + 2, y - 1, PAL.warm); P(x, y - 2, PAL.cream) } } else { const d = f + s; [[-d, -f], [d, -f], [-f, -d], [f + 1, -d + 1]].forEach(([dx, dy], i) => { if (f < 3 || i % 2) P(x + dx, y + dy, f < 2 ? PAL.warm : PAL.warm2) }) } } },
  puff: { life: 10, draw(o, f) { const { x, y } = o, col = f < 4 ? o.col ?? PAL.cream2 : f < 7 ? o.col2 ?? PAL.k5 : PAL.k4, up = Math.round(f * (o.rise ?? 0.7)), dx = Math.round(f * (o.drift ?? 0.25)); if (f < 7) disc(x + dx, y - up, f < 2 ? 1 : 2, col); if (f > 1 && f < 9) { P(x + dx - 2 - (f >> 2), y - up + 1, col); P(x + dx + 3, y - up - 1 - (f >> 2), col) } if (f >= 7) { P(x + dx, y - up, col); P(x + dx + 2, y - up - 2, col) } } },
  dust: { life: 6, draw(o, f) { const { x, y } = o, d = -(o.dir ?? 1), col = f < 3 ? PAL.k5 : PAL.k4; P(x + d * f, y - (f >> 1), col); P(x + d * (f + 2), y, col); if (f < 4) P(x + d * (f + 1), y - 1 - (f >> 1), col) } },
  ring: { life: 6, draw(o, f) { const { x, y } = o, r = 2 + f, col = f < 3 ? o.col ?? PAL.teal : o.col2 ?? PAL.teal2; for (let i = 0; i < 12; i++) { if (f > 3 && i % 2) continue; const an = (i * Math.PI) / 6; P(x + Math.round(r * Math.cos(an)), y + Math.round(r * 0.6 * Math.sin(an)), col) } } },
  star: { life: 8, draw(o, f) { const { x, y } = o, col = o.col ?? PAL.cream, k = f % 4; P(x, y, col); if (k === 1 || k === 2) { P(x - 1, y, col); P(x + 1, y, col); P(x, y - 1, col); P(x, y + 1, col) } if (k === 2) { P(x - 2, y, PAL.warm); P(x + 2, y, PAL.warm); P(x, y - 2, PAL.warm); P(x, y + 2, PAL.warm) } } },
  /* something thrown: an arc from one place to another */
  toss: { life: 0, draw(o, f) { const n = o.n ?? 1, k = Math.min(1, f / n), x = o.x + ((o.x1 ?? o.x) - o.x) * k, y = o.y + ((o.y1 ?? o.y) - o.y) * k - (o.h ?? 0) * 4 * k * (1 - k), it = ITEMS[o.item ?? ''], fr = it.frames ? it.frames[o.spin ? f % it.frames.length : 0] : frameOf(it, 0); rows(Math.round(x) - fr.ax, Math.round(y) - fr.ay, fr.art, fr.map ?? it.map ?? {}) } },
  /* a slip of paper coming down like a leaf */
  leaf: { life: 0, draw(o, f) { const n = o.n ?? 1, k = Math.min(1, f / n), x = o.x + Math.round(Math.sin(k * Math.PI * 2.5) * 5 * (1 - k * 0.6)), y = o.y + ((o.y1 ?? o.y) - o.y) * (k * (0.4 + 0.6 * k)), it = ITEMS[o.item ?? ''], tilt = Math.cos(k * Math.PI * 2.5) > 0 ? 0 : 1, fr = frameOf(it, tilt); rows(x - 2, Math.round(y) - 2, fr.art, fr.map ?? it.map ?? {}) } },
  /* one frame of a fast swing, smeared */
  swish: { life: 1, draw(o) { const n = 5; for (let i = 0; i <= n; i++) { const k = i / n, x = o.x + ((o.x1 ?? o.x) - o.x) * k, y = o.y + ((o.y1 ?? o.y) - o.y) * k - Math.sin(k * Math.PI) * (o.bow ?? 2); P(Math.round(x), Math.round(y), i > 2 ? PAL.cream2 : PAL.k5) } } },
  smoke: { life: 14, draw(o, f) { const { x, y } = o, col = f < 5 ? PAL.k5 : f < 10 ? PAL.k4 : PAL.k3, up = Math.round(f * 0.9), w = Math.round(Math.sin(f * 0.9) * 1.5); disc(x + w, y - up, f < 3 ? 1 : f < 11 ? 2 : 1, col); if (f > 2 && f < 12) disc(x - w + 1, y - up + 3, 1, col) } },
} satisfies Record<string, FxDef>
export type FxKind = keyof typeof FX

/** Draws over the whole picture, see-through: for the lights going down and the simulation's shimmer. */
export function wash(x: number, y: number, w: number, h: number, rgba: string): void {
  const g = ctx()
  g.fillStyle = rgba
  g.fillRect(x, y, w, h)
}
