// Drawing a pixel at a time. Everything in the pictures is drawn in code
// with these few shapes: no image files, no libraries. A canvas is drawn at
// one canvas pixel to one pixel of the art, and the page scales it up, so a
// pixel is one size wherever it is shown.
//
// Drawing is synchronous, so the context being drawn to is set once with
// `use` and the shapes draw to it, as the prototype's did: it keeps the
// drawing code as short as the pictures are small.

let c: CanvasRenderingContext2D | null = null

/** Draws what follows to this context. */
export function use(ctx: CanvasRenderingContext2D): void {
  c = ctx
}

/** The context being drawn to. */
export function ctx(): CanvasRenderingContext2D {
  if (!c) throw new Error('Nothing to draw to: call use(ctx) first.')
  return c
}

/** A rectangle, its corner on a whole pixel. */
export function R(x: number, y: number, w: number, h: number, col: string): void {
  const g = ctx()
  g.fillStyle = col
  g.fillRect(Math.round(x), Math.round(y), w, h)
}

/** A rectangle, see-through. */
export function A(x: number, y: number, w: number, h: number, col: string, a: number): void {
  const g = ctx()
  g.globalAlpha = a
  R(x, y, w, h, col)
  g.globalAlpha = 1
}

/** One pixel. */
export function P(x: number, y: number, col: string): void {
  R(x, y, 1, 1, col)
}

/** Rows of art, a character a pixel, coloured by `map` ('.' and anything unmapped are left clear). */
export function rows(x: number, y: number, art: readonly string[], map: Readonly<Record<string, string | undefined>>): void {
  art.forEach((row, j) => {
    for (let i = 0; i < row.length; i++) {
      const col = map[row[i]]
      if (col) P(x + i, y + j, col)
    }
  })
}

/** A disc a little square at the shoulders: the sets' and the workshop's. */
export function disc(cx: number, cy: number, r: number, col: string): void {
  for (let dy = -r; dy <= r; dy++) {
    const w = Math.round(Math.sqrt(r * r - dy * dy + r * 0.8))
    R(cx - w, cy + dy, w * 2 + 1, 1, col)
  }
}

/** A rounder disc: the card's. */
export function disk(cx: number, cy: number, r: number, col: string): void {
  for (let dy = -r; dy <= r; dy++) {
    const h = Math.floor(Math.sqrt(r * r - dy * dy) + 0.35)
    R(cx - h, cy + dy, 2 * h + 1, 1, col)
  }
}

/** Light, in rings that build on each other. */
export function glow(cx: number, cy: number, r: number, col: string, a: number): void {
  const g = ctx()
  for (let i = r; i > 0; i -= 2) {
    g.globalAlpha = a
    disk(cx, cy, i, col)
  }
  g.globalAlpha = 1
}

/** A line a pixel wide, from one point to another. */
export function line(x0: number, y0: number, x1: number, y1: number, col: string): void {
  x0 = Math.round(x0)
  y0 = Math.round(y0)
  x1 = Math.round(x1)
  y1 = Math.round(y1)
  const dx = Math.abs(x1 - x0), dy = -Math.abs(y1 - y0), sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1
  let e = dx + dy
  for (;;) {
    P(x0, y0, col)
    if (x0 === x1 && y0 === y1) break
    const e2 = 2 * e
    if (e2 >= dy) { e += dy; x0 += sx }
    if (e2 <= dx) { e += dx; y0 += sy }
  }
}

/** The same number every time for the same seed: nothing in a picture is left to chance. */
export function hash(n: number): number {
  let x = Math.imul((n | 0) ^ 0x9e3779b9, 0x85ebca6b)
  x ^= x >>> 13
  x = Math.imul(x, 0xc2b2ae35)
  x ^= x >>> 16
  return (x >>> 0) / 4294967296
}

/** A run of numbers from a seed, the same each time. */
export function rng(seed: number): () => number {
  return () => {
    seed = (seed * 1664525 + 1013904223) >>> 0
    return seed / 4294967296
  }
}

/* Letters, three pixels by five, for the signs on the card and in the street. */
const FONT: Record<string, string> = {
  A: '010101111101101', C: '111100100100111', F: '111100110100100', I: '111010010010111', R: '110101110101101', E: '111100110100111',
  H: '101101111101101', K: '101101110101101', L: '100100100100111', S: '011100010001110', T: '111010010010010', U: '101101101101111',
  V: '101101101101010', B: '110101110101110', O: '010101101101010', D: '110101101101110', N: '101111111101101',
  '.': '000000000000010',
}

/** Words in the card's pixel letters (capitals and full stops only, and only those it has). */
export function text(s: string, x: number, y: number, col: string): void {
  for (const ch of s) {
    const f = FONT[ch]
    if (f) for (let i = 0; i < 15; i++) if (f[i] === '1') P(x + (i % 3), y + ((i / 3) | 0), col)
    x += 4
  }
}
