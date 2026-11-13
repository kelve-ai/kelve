// One clock for everything that moves. The card, a room, the workshop and
// the move between the card and a room all read the time from it and are
// moved by it in the same frame, so nothing slides against anything else.
//
// It runs on the browser's frames. Tests stop it and step it: stopped, it
// moves only when it's told to, so a picture can be drawn at any moment, the
// same every time (nothing in the pictures is random: everything that looks
// it is seeded). Under reduced motion it holds still: each picture is drawn
// once as a still, and again only when something about it changes, and a
// move goes straight to its end.

/** Called once a frame with the clock's time, in milliseconds, and how long since the last frame. */
export type Tick = (now: number, dt: number) => void

/** Whether the person has asked for less motion. */
export function prefersStill(): boolean {
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches
}

export class Clock {
  /** The time, in milliseconds since the clock was made. */
  now = 0
  /** Whether it runs on its own, on the browser's frames. */
  running = false
  /** Held still, for reduced motion: nothing moves by itself, and moves go straight to their end. */
  readonly still: boolean
  private ticks = new Set<Tick>()
  private raf = 0
  private last = -1
  private kicked = 0

  constructor(o: { still?: boolean; start?: boolean } = {}) {
    this.still = o.still ?? prefersStill()
    if (o.start !== false && !this.still) this.start()
  }

  /** Calls `fn` every frame, from now; the function it gives back stops it. */
  add(fn: Tick): () => void {
    this.ticks.add(fn)
    return () => {
      this.ticks.delete(fn)
    }
  }

  /** Runs on the browser's frames. */
  start(): void {
    if (this.running || typeof requestAnimationFrame !== 'function') return
    this.running = true
    this.last = -1
    const loop = (ts: number) => {
      if (!this.running) return
      this.raf = requestAnimationFrame(loop)
      // A tab that comes back after a while goes on from where it was, not from where it would have got to.
      const dt = this.last < 0 ? 0 : Math.min(250, ts - this.last)
      this.last = ts
      this.tick(dt)
    }
    this.raf = requestAnimationFrame(loop)
  }

  /** Stops it where it is. */
  stop(): void {
    this.running = false
    if (this.raf) cancelAnimationFrame(this.raf)
    this.raf = 0
  }

  /** Moves it on by `ms` (a frame, by default) and draws: for tests, and for a stopped clock. */
  step(ms = 1000 / 60): void {
    this.tick(ms)
  }

  /** Moves it on by `ms` in frames of `frame` ms, drawing each: what that long would have looked like. */
  run(ms: number, frame = 1000 / 60): void {
    for (let t = 0; t < ms - 1e-6; t += frame) this.tick(Math.min(frame, ms - t))
  }

  /** Draws everything at the time it is now, once, at the next frame: when something changes on a clock that isn't running. */
  kick(): void {
    if (this.running || this.kicked || typeof requestAnimationFrame !== 'function') return
    this.kicked = requestAnimationFrame(() => {
      this.kicked = 0
      this.tick(0)
    })
  }

  /** Draws everything at the time it is now, at once. */
  draw(): void {
    this.tick(0)
  }

  private tick(dt: number): void {
    this.now += dt
    for (const fn of [...this.ticks]) fn(this.now, dt)
  }
}

let shared: Clock | null = null

/** The page's one clock, made the first time it's asked for. */
export function theClock(): Clock {
  if (!shared) shared = new Clock()
  return shared
}
