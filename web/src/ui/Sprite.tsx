// The agent, drawn large or small: its look, pixel by pixel, as the art
// draws it on the card.

import type { Look } from '../art'

/** Its eyes: tall, low or wide, as the art draws them. */
const EYES = (ex: readonly [number, number], ey: number, kind: number): Array<[number, number]> =>
  [
    [[ex[0], ey], [ex[0], ey + 1], [ex[1], ey], [ex[1], ey + 1]],
    [[ex[0], ey + 1], [ex[1], ey + 1]],
    [[ex[0] - 1, ey + 1], [ex[0], ey + 1], [ex[1], ey + 1], [ex[1] + 1, ey + 1]],
  ][kind] as Array<[number, number]>

export function Sprite({ look, size = 22, label }: { look: Look; size?: number; label: string }) {
  const kind = look.ex[1] - look.ex[0] < 4 ? 0 : look.eyes % 3
  const px: Array<[number, number, string]> = []
  look.rows.forEach((row, y) =>
    [...row].forEach((ch, x) => {
      if (ch !== '.') px.push([x, y, ch === '#' ? look.col[0] : ch === 'd' ? look.col[1] : look.col[2]])
    }),
  )
  for (const [x, y] of EYES(look.ex, look.ey, kind)) px.push([x, y, '#221f1c'])
  return (
    <span className="sprite" role="img" aria-label={label} style={{ '--sz': `${size}px` } as React.CSSProperties}>
      <svg viewBox="0 0 11 11" shapeRendering="crispEdges">
        {px.map(([x, y, fill], i) => (
          <rect key={i} x={x} y={y} width="1.03" height="1.03" fill={fill} />
        ))}
      </svg>
    </span>
  )
}
