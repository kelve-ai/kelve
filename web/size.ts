// How much the web app weighs: the one script every page loads first,
// `dist/assets/index-*.js`, gzipped, as a browser gets it. Over the budget it
// fails, so a change that puts something heavy, an editor or a grammar, say,
// in front of every page is caught in CI (`bun run size`, after `bun run build`).
// What a page uses is fetched as it's used, with `lazy()` and `import()`
// (ui/Writer.tsx, ui/highlight.ts, reader/code.ts).

import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'

/** The most `index-*.js` may weigh, gzipped, in bytes. */
const BUDGET = 400 * 1024

const assets = join(import.meta.dirname, 'dist', 'assets')
const index = readdirSync(assets).filter((f) => /^index-.*\.js$/.test(f))
if (index.length !== 1) {
  console.error(`Expected one dist/assets/index-*.js, found ${index.length}. Run bun run build first.`)
  process.exit(1)
}
const bytes = gzipSync(readFileSync(join(assets, index[0]))).length
const kb = (n: number) => `${(n / 1024).toFixed(0)} KB`
if (bytes > BUDGET) {
  console.error(`${index[0]} is ${kb(bytes)} gzipped, over the ${kb(BUDGET)} budget. Load what only some pages use with lazy() or import().`)
  process.exit(1)
}
console.log(`${index[0]} is ${kb(bytes)} gzipped, within the ${kb(BUDGET)} budget.`)
