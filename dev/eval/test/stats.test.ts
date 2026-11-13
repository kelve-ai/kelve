import assert from 'node:assert/strict'
import { test } from 'bun:test'
import { fisher, median, random, shuffle } from '../lib/stats'

test('Fisher’s exact test gives the research’s figure: 6 of 8 against 1 of 8 is p = 0.02', () => {
  const p = fisher(6, 8, 1, 8)
  assert.ok(p > 0.015 && p < 0.025, String(p))
  assert.equal(fisher(0, 8, 0, 8), 1)
  assert.ok(fisher(8, 8, 0, 8) < 0.001)
})

test('a draw from a seed is the same every time', () => {
  const xs = Array.from({ length: 20 }, (_, i) => i)
  assert.deepEqual(shuffle(xs, random(7)), shuffle(xs, random(7)))
  assert.notDeepEqual(shuffle(xs, random(7)), shuffle(xs, random(8)))
  assert.equal(median([3, 1, 2]), 2)
})
