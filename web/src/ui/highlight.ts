// Colours for code an entry quotes, in the language kelve says it's in
// (core's `code::LANGUAGES`). Only these languages are known; HCL,
// Terraform's language, is kelve's own, as highlight.js has none. Each
// language, and highlight.js itself, is fetched the first time code in it is
// shown, so the pages that show no code never carry them: until it's in, the
// code reads plain. Highlight.js escapes what it's given, so its output holds
// only its own spans.

import { useEffect, useState } from 'react'
import type { HLJSApi, Language, LanguageFn } from 'highlight.js'

/** HCL, Terraform's language: comments, strings with their `${…}` parts, heredocs, a block's type and an attribute's name. */
function hcl(hljs: HLJSApi): Language {
  const code = { keyword: 'for in if else endif endfor', literal: 'true false null' }
  const part = { scope: 'subst', begin: /[$%]\{/, end: /\}/, keywords: code, contains: [hljs.NUMBER_MODE] }
  return {
    name: 'HCL',
    keywords: code,
    contains: [
      hljs.HASH_COMMENT_MODE,
      hljs.C_LINE_COMMENT_MODE,
      hljs.C_BLOCK_COMMENT_MODE,
      { scope: 'string', begin: /<<-?\s*([A-Za-z_][\w-]*)/, end: /^\s*[A-Za-z_][\w-]*\s*$/ },
      { scope: 'string', begin: '"', end: '"', contains: [hljs.BACKSLASH_ESCAPE, part] },
      hljs.NUMBER_MODE,
      { scope: 'attr', match: /(?<=^\s*)[A-Za-z_][\w-]*(?=\s*=(?!=))/ },
      { scope: 'keyword', match: /(?<=^\s*)[A-Za-z_][\w-]*(?=\s+(?:"|\{|[A-Za-z_][\w-]*\s*\{))/ },
      { scope: 'title.function', match: /[A-Za-z_][\w-]*(?=\()/ },
    ],
  }
}

type Loader = () => Promise<{ default: LanguageFn }>
const own = (fn: LanguageFn): Loader => () => Promise.resolve({ default: fn })

/** Each language kelve colours, and where its grammar comes from. */
const LANGUAGES: Record<string, Loader> = {
  bash: () => import('highlight.js/lib/languages/bash'),
  c: () => import('highlight.js/lib/languages/c'),
  clojure: () => import('highlight.js/lib/languages/clojure'),
  cmake: () => import('highlight.js/lib/languages/cmake'),
  coffeescript: () => import('highlight.js/lib/languages/coffeescript'),
  cpp: () => import('highlight.js/lib/languages/cpp'),
  crystal: () => import('highlight.js/lib/languages/crystal'),
  csharp: () => import('highlight.js/lib/languages/csharp'),
  css: () => import('highlight.js/lib/languages/css'),
  d: () => import('highlight.js/lib/languages/d'),
  dart: () => import('highlight.js/lib/languages/dart'),
  diff: () => import('highlight.js/lib/languages/diff'),
  dockerfile: () => import('highlight.js/lib/languages/dockerfile'),
  elm: () => import('highlight.js/lib/languages/elm'),
  erlang: () => import('highlight.js/lib/languages/erlang'),
  fortran: () => import('highlight.js/lib/languages/fortran'),
  fsharp: () => import('highlight.js/lib/languages/fsharp'),
  gherkin: () => import('highlight.js/lib/languages/gherkin'),
  go: () => import('highlight.js/lib/languages/go'),
  groovy: () => import('highlight.js/lib/languages/groovy'),
  haskell: () => import('highlight.js/lib/languages/haskell'),
  ini: () => import('highlight.js/lib/languages/ini'),
  java: () => import('highlight.js/lib/languages/java'),
  javascript: () => import('highlight.js/lib/languages/javascript'),
  json: () => import('highlight.js/lib/languages/json'),
  julia: () => import('highlight.js/lib/languages/julia'),
  kotlin: () => import('highlight.js/lib/languages/kotlin'),
  lisp: () => import('highlight.js/lib/languages/lisp'),
  livescript: () => import('highlight.js/lib/languages/livescript'),
  lua: () => import('highlight.js/lib/languages/lua'),
  markdown: () => import('highlight.js/lib/languages/markdown'),
  objectivec: () => import('highlight.js/lib/languages/objectivec'),
  ocaml: () => import('highlight.js/lib/languages/ocaml'),
  pascal: () => import('highlight.js/lib/languages/delphi'),
  perl: () => import('highlight.js/lib/languages/perl'),
  php: () => import('highlight.js/lib/languages/php'),
  powershell: () => import('highlight.js/lib/languages/powershell'),
  properties: () => import('highlight.js/lib/languages/properties'),
  protobuf: () => import('highlight.js/lib/languages/protobuf'),
  python: () => import('highlight.js/lib/languages/python'),
  r: () => import('highlight.js/lib/languages/r'),
  ruby: () => import('highlight.js/lib/languages/ruby'),
  rust: () => import('highlight.js/lib/languages/rust'),
  scala: () => import('highlight.js/lib/languages/scala'),
  scheme: () => import('highlight.js/lib/languages/scheme'),
  sql: () => import('highlight.js/lib/languages/sql'),
  stylus: () => import('highlight.js/lib/languages/stylus'),
  swift: () => import('highlight.js/lib/languages/swift'),
  tcl: () => import('highlight.js/lib/languages/tcl'),
  typescript: () => import('highlight.js/lib/languages/typescript'),
  vbnet: () => import('highlight.js/lib/languages/vbnet'),
  verilog: () => import('highlight.js/lib/languages/verilog'),
  vhdl: () => import('highlight.js/lib/languages/vhdl'),
  xml: () => import('highlight.js/lib/languages/xml'),
  yaml: () => import('highlight.js/lib/languages/yaml'),
  terraform: own(hcl),
  hcl: own(hcl),
}

/** Highlight.js, once the first language is in. */
let hljs: HLJSApi | null = null
const loading = new Map<string, Promise<void>>()
const listeners = new Set<() => void>()

/** Whether kelve colours this language. */
export const colours = (lang: string | null | undefined): lang is string => !!lang && Object.hasOwn(LANGUAGES, lang)

/** Whether a language's grammar is in, so `highlight` can colour it now. */
export const ready = (lang: string) => !!hljs?.getLanguage(lang)

/** Fetches a language's grammar, once; settles when it's in, or if it can't be. */
export function load(lang: string): Promise<void> {
  if (!colours(lang) || ready(lang)) return Promise.resolve()
  let going = loading.get(lang)
  if (!going) {
    going = Promise.all([import('highlight.js/lib/core'), LANGUAGES[lang]()]).then(
      ([core, grammar]) => {
        hljs ??= core.default
        hljs.registerLanguage(lang, grammar.default)
        listeners.forEach((fn) => fn())
      },
      () => {
        // Left plain: a page that can't fetch a grammar still reads.
      },
    )
    loading.set(lang, going)
  }
  return going
}

/**
 * Whether code in a language can be coloured now: fetches its grammar if
 * it isn't in, and says so once it is, so what's shown colours then.
 */
export function useColours(lang: string | null | undefined): boolean {
  const [, bump] = useState(0)
  const now = colours(lang) && ready(lang)
  useEffect(() => {
    if (!colours(lang)) return
    const on = () => bump((n) => n + 1)
    // In by now, but not when this was drawn: it came before this could
    // listen, so draw it again, coloured.
    if (ready(lang)) {
      if (!now) on()
      return
    }
    listeners.add(on)
    void load(lang)
    return () => {
      listeners.delete(on)
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lang])
  return now
}

/**
 * Each line coloured as HTML, the lines highlighted together so a comment or
 * string that spans lines stays coloured across them. Spans open at a line's
 * end are closed there and opened again on the next. Nothing until the
 * language is in (`useColours`).
 */
export function highlight(lines: string[], lang: string): string[] | null {
  if (!hljs || !ready(lang)) return null
  const html = hljs.highlight(lines.join('\n'), { language: lang, ignoreIllegals: true }).value
  const out: string[] = []
  let open: string[] = []
  for (const line of html.split('\n')) {
    let text = open.join('') + line
    for (const tag of line.match(/<span[^>]*>|<\/span>/g) ?? []) {
      if (tag === '</span>') open.pop()
      else open.push(tag)
    }
    text += '</span>'.repeat(open.length)
    out.push(text)
  }
  open = []
  return out
}
