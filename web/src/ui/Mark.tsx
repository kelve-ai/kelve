// kelve's mark: Dot, the red square with its two eyes, as brand/ has it.
// From 16 px up it has its eyes, on a 32 grid: 4 by 8, at 8 and 20 across,
// 10 down. Smaller, beside a line of words, it's the square alone.
//
// On the page (`ground` left as it is) it's kelve's red, and Dot's coral when
// the page is dark (app.css). On a ground of its own it's that ground's: the
// eyes in the art's ink, or holes in one colour, so it's one shape.

export type Ground = 'page' | 'light' | 'dark' | 'ink' | 'paper'

const FILL: Record<Exclude<Ground, 'page'>, string> = { light: '#c8361f', dark: '#e0553a', ink: '#1a1917', paper: '#fbfaf7' }
/** The square, its corners a fifth of its side, and the eyes, as one shape with holes. */
const HOLES = 'M6.4 0h19.2a6.4 6.4 0 0 1 6.4 6.4v19.2a6.4 6.4 0 0 1-6.4 6.4H6.4A6.4 6.4 0 0 1 0 25.6V6.4A6.4 6.4 0 0 1 6.4 0zM8.6 10a.6.6 0 0 0-.6.6v6.8a.6.6 0 0 0 .6.6h2.8a.6.6 0 0 0 .6-.6v-6.8a.6.6 0 0 0-.6-.6zm12 0a.6.6 0 0 0-.6.6v6.8a.6.6 0 0 0 .6.6h2.8a.6.6 0 0 0 .6-.6v-6.8a.6.6 0 0 0-.6-.6z'

/** kelve's mark, `size` pixels square. It says nothing to a screen reader: what it stands beside does. */
export function Mark({ size = 16, ground = 'page' }: { size?: number; ground?: Ground }) {
  const fill = ground === 'page' ? 'currentColor' : FILL[ground]
  if (size < 16) {
    return (
      <svg className="mark" width={size} height={size} viewBox="0 0 16 16" aria-hidden="true">
        <rect width="16" height="16" rx="3.2" fill={fill} />
      </svg>
    )
  }
  return (
    <svg className="mark" width={size} height={size} viewBox="0 0 32 32" aria-hidden="true">
      {ground === 'ink' || ground === 'paper' ? (
        <path d={HOLES} fill={fill} fillRule="evenodd" />
      ) : (
        <>
          <rect width="32" height="32" rx="6.4" fill={fill} />
          <g className="mark-eyes" fill="#221f1c">
            <rect x="8" y="10" width="4" height="8" rx="0.6" />
            <rect x="20" y="10" width="4" height="8" rx="0.6" />
          </g>
        </>
      )}
    </svg>
  )
}
