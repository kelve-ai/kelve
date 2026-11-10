// The example's stand-in for a login shell, set up in a folder of a
// kelve's own: the sandbox's, or an end-to-end test's. kelve, given it as
// SHELL, asks it for the environment a skill check's runs start with, and
// gets what `exports` says a profile would export, and nothing of yours.

import { chmodSync, copyFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'

const quote = (value: string) => `'${value.replace(/'/g, `'\\''`)}'`

/**
 * Puts the stand-in login shell in `dir`, with a profile exporting
 * `exports`, and a folder for what the stand-in agent is told
 * (`KELVE_STAND_IN_DIR`: a file `signed-out` there, and it says its command
 * line isn't signed in). Where the shell is, and that folder.
 */
export function standInShell(dir: string, exports: Record<string, string> = {}): { shell: string; told: string } {
  mkdirSync(dir, { recursive: true })
  const shell = join(dir, 'login-shell')
  const told = join(dir, 'stand-in')
  mkdirSync(told, { recursive: true })
  copyFileSync(resolve(import.meta.dirname, 'bin/login-shell'), shell)
  chmodSync(shell, 0o755)
  const all = { KELVE_STAND_IN_DIR: told, ...exports }
  writeFileSync(`${shell}.profile`, Object.entries(all).map(([name, value]) => `export ${name}=${quote(value)}`).join('\n') + '\n')
  return { shell, told }
}
