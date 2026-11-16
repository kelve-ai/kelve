// A small character, for a line of a file: Dot, or one of Standard Co.'s, drawn
// from its look as an SVG of pixels.

import { DOT, GREY_LOOK, look as lookOf, type Look } from '../../art'

export function Mini({ standard, name, size = 18 }: { standard?: boolean; name?: string; size?: number }) {
  const L: Look = standard ? GREY_LOOK : lookOf(DOT)
  const { col, ex, ey } = L
  const kind = ex[1] - ex[0] < 4 ? 0 : L.eyes % 3
  const px: Array<[number, number, string]> = []
  L.rows.forEach((row, y) => [...row].forEach((ch, x) => ch !== '.' && px.push([x, y, ch === '#' ? col[0] : ch === 'd' ? col[1] : col[2]])))
  const eyes: Array<Array<[number, number]>> = [
    [[ex[0], ey], [ex[0], ey + 1], [ex[1], ey], [ex[1], ey + 1]],
    [[ex[0], ey + 1], [ex[1], ey + 1]],
    [[ex[0] - 1, ey + 1], [ex[0], ey + 1], [ex[1], ey + 1], [ex[1] + 1, ey + 1]],
  ]
  for (const [x, y] of eyes[kind]) px.push([x, y, '#221f1c'])
  return (
    <svg className="mini" width={size} height={size} viewBox="0 0 11 11" shapeRendering="crispEdges" role="img" aria-label={standard ? 'One of Standard Co.’s agents' : name}>
      {px.map(([x, y, f], i) => (
        <rect key={i} x={x} y={y} width="1.03" height="1.03" fill={f} />
      ))}
    </svg>
  )
}
