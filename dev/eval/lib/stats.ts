// The little statistics the eval needs: a seeded shuffle, so a draw can be
// made again, and Fisher's exact test, one-sided, for counts out of runs.

/** A random number source from a seed (mulberry32): the same seed, the same draws. */
export function random(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

export function shuffle<T>(items: T[], rand: () => number): T[] {
  const out = [...items]
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(rand() * (i + 1))
    ;[out[i], out[j]] = [out[j], out[i]]
  }
  return out
}

const logFact = (() => {
  const memo = [0]
  return (n: number) => {
    for (let i = memo.length; i <= n; i++) memo[i] = memo[i - 1] + Math.log(i)
    return memo[n]
  }
})()

/**
 * Fisher's exact test, one-sided: the chance of `a` or more of `n1` in the
 * first group, against `c` of `n2` in the second, if the two were alike.
 */
export function fisher(a: number, n1: number, c: number, n2: number): number {
  const k = a + c
  const n = n1 + n2
  const p = (x: number) => Math.exp(logFact(k) + logFact(n - k) + logFact(n1) + logFact(n2) - logFact(n) - logFact(x) - logFact(k - x) - logFact(n1 - x) - logFact(n2 - k + x))
  let sum = 0
  for (let x = a; x <= Math.min(k, n1); x++) if (k - x <= n2) sum += p(x)
  return Math.min(1, sum)
}

export function median(xs: number[]): number {
  if (!xs.length) return 0
  const s = [...xs].sort((a, b) => a - b)
  const m = Math.floor(s.length / 2)
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2
}

export const quantile = (xs: number[], q: number) => {
  if (!xs.length) return 0
  const s = [...xs].sort((a, b) => a - b)
  return s[Math.min(s.length - 1, Math.floor(q * s.length))]
}
