// The player: a script of steps (a session's, or a run's), built into clips
// before anything plays, so any step can be shown with the room as it stood
// then. What kelve gives changes the next step of that kind, and is carried
// over its head until then. A step can also replay a moment with the other
// one in it (`swap`): the room flickers, and it is as it was.
//
// The prototype's WS.Player (workshop.js), typed.

import { chan, initState, type Clip, type WsState } from './clip'
import type { Workshop } from './stage'
import { clipFor, type Step } from './verbs'

export interface Script {
  steps: Step[]
  init?: WsState
}

/** What the player tells the screen it plays in. */
export interface PlayerHooks {
  /** A step begins. */
  step?(i: number, s: Step): void
  /** What a step did shows (its `tail`). */
  tail?(i: number): void
  /** The moment what kelve gave is taken in. */
  told?(i: number): void
  /** It has stopped: at the end of the script (`done`), or paused. */
  rest?(i: number, done: boolean): void
  /** The step after this one: a screen showing only some lines plays only those. */
  next?(i: number): number
}

export interface Player {
  i: number
  playing: boolean
  readonly steps: Step[]
  readonly n: number
  /** Plays from step `i` on. */
  play(i?: number): void
  /** Shows step `i`, from the room as it stood then, and stops after it. */
  show(i: number): void
  pause(): void
  /** Stops for good. */
  kill(): void
  /** The room as it stands after the last step. */
  end(): WsState
}

const clone = (o: WsState): WsState => {
  const c: WsState = {}
  for (const k in o) { const v = o[k]; c[k] = Array.isArray(v) ? v.slice() : v }
  return c
}

export function player(stage: Workshop, script: Script, ui: PlayerHooks = {}): Player {
  const still = stage.clock.still, S = script.steps.map((s) => ({ ...s })), n = S.length, before: WsState[] = [], clips: Clip[] = [], marks: Record<string, WsState> = {}
  /* what kelve gives changes the next thing of that kind, and is carried until then */
  S.forEach((s, i) => {
    if (s.do !== 'kelve' || !s.then) return
    for (let j = i + 1; j < n; j++)
      if (S[j].do === s.then.next) {
        Object.assign(S[j], s.then, { do: S[j].do, told: i, sets: { ...S[j].sets, 'you.dot': 0 } })
        break
      }
  })
  let st = initState(script.init)
  const after = (s: WsState, cl: Clip) => { const o = clone(s); for (const k in cl.ch) o[k] = chan(cl, k, cl.dur + 1, o[k]); return o }
  S.forEach((s, i) => {
    if (s.swap && s.from) {
      /* the room flickers, and the moment is as it was, with the other one in it */
      st = clone(marks[s.from])
      st['you.on'] = s.swap === 'you' ? 1 : 0
      st['std.on'] = s.swap === 'std' ? 1 : 0
      st['std.x'] = st['you.x']
      st.sim = 1
      const p = clips[i - 1]
      p.ch.sim = [{ t0: p.dur, t1: p.dur + 220, v: 1, e: 'in' }]
      p.dur += 300
    }
    before[i] = clone(st)
    const c = clipFor(st, s)
    if (s.swap) c.ch.sim = [{ t0: 0, t1: 300, v: 0, e: 'out' }]
    if (s.do === 'kelve' && !s.then) c.ch['you.dot'] = [{ t0: c.dur, t1: c.dur, v: 0, e: 'snap' }]
    clips[i] = c
    st = after(st, c)
    if (s.mark) marks[s.mark] = clone(st)
  })
  let token = 0
  const P: Player = {
    i: -1, playing: false, steps: S, n,
    play(i = 0) { P.playing = !still; start(Math.max(0, Math.min(n - 1, i)), true) },
    show(i) { P.playing = false; start(i, true) },
    pause() { P.playing = false },
    kill() { dead = true; token++; stage.onFrame = null },
    end: () => clone(st),
  }
  let dead = false
  const start = (i: number, jump: boolean) => {
    const my = ++token, clip = clips[i]
    let tail = false, got = false
    if (jump) stage.set(clone(before[i]))
    P.i = i
    ui.step?.(i, S[i])
    if (still) { stage.set(clone(before[i])); stage.pose(clip, Math.min(clip.dur, clip.marks.key)); ui.tail?.(i); ui.rest?.(i, false); return }
    stage.onFrame = () => {
      if (my !== token || stage.clip !== clip) return
      if (!tail && stage.t >= clip.marks.tail) { tail = true; ui.tail?.(i) }
      if (!got && clip.marks.got != null && stage.t >= clip.marks.got) { got = true; ui.told?.(i) }
    }
    stage.play(clip, () => {
      if (my !== token || dead) return
      if (!tail) ui.tail?.(i)
      const nx = ui.next ? ui.next(i) : i + 1
      if (P.playing && nx < n) start(nx, nx !== i + 1 || !!S[nx].swap)
      else { const was = P.playing; P.playing = false; ui.rest?.(i, was && nx >= n) }
    })
  }
  return P
}
