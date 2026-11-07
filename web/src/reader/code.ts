// Code as kelve writes it, through CodeMirror, in the Writer (ui/WriterEditor.tsx):
// its languages, each fetched the first time code in it is written; and
// highlighting, full or quiet, where only strings, constants, comments and
// definitions have colours.

import type { EditorState } from '@codemirror/state'
import { ensureSyntaxTree, HighlightStyle, LanguageDescription, LanguageSupport, StreamLanguage, type StreamParser, syntaxHighlighting } from '@codemirror/language'
import { tags as t } from '@lezer/highlight'
import { hcl } from './hcl'

/** A grammar, as CodeMirror has it: a language's own, or a simpler one read line by line. */
export type Grammar = LanguageSupport | StreamLanguage<unknown>

type Load = () => Promise<Grammar>
/** A simpler grammar, from `@codemirror/legacy-modes`. */
const simpler = (parser: () => Promise<StreamParser<unknown>>): Load => () => parser().then((p) => StreamLanguage.define(p))

/**
 * The grammar for each language kelve names (`core::code::language`), and
 * where it comes from: each is fetched the first time code in it is shown,
 * so the pages that show no code never carry them.
 */
const GRAMMARS: Record<string, Load> = {
  rust: () => import('@codemirror/lang-rust').then((m) => m.rust()),
  typescript: () => import('@codemirror/lang-javascript').then((m) => m.javascript({ typescript: true, jsx: true })),
  javascript: () => import('@codemirror/lang-javascript').then((m) => m.javascript({ jsx: true })),
  python: () => import('@codemirror/lang-python').then((m) => m.python()),
  go: () => import('@codemirror/lang-go').then((m) => m.go()),
  markdown: () => import('@codemirror/lang-markdown').then((m) => m.markdown()),
  php: () => import('@codemirror/lang-php').then((m) => m.php()),
  c: simpler(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.c)),
  cpp: simpler(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.cpp)),
  csharp: simpler(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.csharp)),
  dart: simpler(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.dart)),
  java: simpler(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.java)),
  kotlin: simpler(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.kotlin)),
  objectivec: simpler(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.objectiveC)),
  scala: simpler(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.scala)),
  clojure: simpler(() => import('@codemirror/legacy-modes/mode/clojure').then((m) => m.clojure)),
  cmake: simpler(() => import('@codemirror/legacy-modes/mode/cmake').then((m) => m.cmake)),
  coffeescript: simpler(() => import('@codemirror/legacy-modes/mode/coffeescript').then((m) => m.coffeeScript)),
  lisp: simpler(() => import('@codemirror/legacy-modes/mode/commonlisp').then((m) => m.commonLisp)),
  crystal: simpler(() => import('@codemirror/legacy-modes/mode/crystal').then((m) => m.crystal)),
  css: simpler(() => import('@codemirror/legacy-modes/mode/css').then((m) => m.css)),
  d: simpler(() => import('@codemirror/legacy-modes/mode/d').then((m) => m.d)),
  diff: simpler(() => import('@codemirror/legacy-modes/mode/diff').then((m) => m.diff)),
  dockerfile: simpler(() => import('@codemirror/legacy-modes/mode/dockerfile').then((m) => m.dockerFile)),
  elm: simpler(() => import('@codemirror/legacy-modes/mode/elm').then((m) => m.elm)),
  erlang: simpler(() => import('@codemirror/legacy-modes/mode/erlang').then((m) => m.erlang)),
  fortran: simpler(() => import('@codemirror/legacy-modes/mode/fortran').then((m) => m.fortran)),
  gherkin: simpler(() => import('@codemirror/legacy-modes/mode/gherkin').then((m) => m.gherkin)),
  groovy: simpler(() => import('@codemirror/legacy-modes/mode/groovy').then((m) => m.groovy)),
  haskell: simpler(() => import('@codemirror/legacy-modes/mode/haskell').then((m) => m.haskell)),
  json: simpler(() => import('@codemirror/legacy-modes/mode/javascript').then((m) => m.json)),
  julia: simpler(() => import('@codemirror/legacy-modes/mode/julia').then((m) => m.julia)),
  livescript: simpler(() => import('@codemirror/legacy-modes/mode/livescript').then((m) => m.liveScript)),
  lua: simpler(() => import('@codemirror/legacy-modes/mode/lua').then((m) => m.lua)),
  fsharp: simpler(() => import('@codemirror/legacy-modes/mode/mllike').then((m) => m.fSharp)),
  ocaml: simpler(() => import('@codemirror/legacy-modes/mode/mllike').then((m) => m.oCaml)),
  pascal: simpler(() => import('@codemirror/legacy-modes/mode/pascal').then((m) => m.pascal)),
  perl: simpler(() => import('@codemirror/legacy-modes/mode/perl').then((m) => m.perl)),
  powershell: simpler(() => import('@codemirror/legacy-modes/mode/powershell').then((m) => m.powerShell)),
  properties: simpler(() => import('@codemirror/legacy-modes/mode/properties').then((m) => m.properties)),
  protobuf: simpler(() => import('@codemirror/legacy-modes/mode/protobuf').then((m) => m.protobuf)),
  r: simpler(() => import('@codemirror/legacy-modes/mode/r').then((m) => m.r)),
  ruby: simpler(() => import('@codemirror/legacy-modes/mode/ruby').then((m) => m.ruby)),
  scheme: simpler(() => import('@codemirror/legacy-modes/mode/scheme').then((m) => m.scheme)),
  bash: simpler(() => import('@codemirror/legacy-modes/mode/shell').then((m) => m.shell)),
  sql: simpler(() => import('@codemirror/legacy-modes/mode/sql').then((m) => m.standardSQL)),
  stylus: simpler(() => import('@codemirror/legacy-modes/mode/stylus').then((m) => m.stylus)),
  swift: simpler(() => import('@codemirror/legacy-modes/mode/swift').then((m) => m.swift)),
  tcl: simpler(() => import('@codemirror/legacy-modes/mode/tcl').then((m) => m.tcl)),
  ini: simpler(() => import('@codemirror/legacy-modes/mode/toml').then((m) => m.toml)),
  vbnet: simpler(() => import('@codemirror/legacy-modes/mode/vb').then((m) => m.vb)),
  verilog: simpler(() => import('@codemirror/legacy-modes/mode/verilog').then((m) => m.verilog)),
  vhdl: simpler(() => import('@codemirror/legacy-modes/mode/vhdl').then((m) => m.vhdl)),
  xml: simpler(() => import('@codemirror/legacy-modes/mode/xml').then((m) => m.xml)),
  yaml: simpler(() => import('@codemirror/legacy-modes/mode/yaml').then((m) => m.yaml)),
  // HCL, Terraform's language, is kelve's own, and always in.
  terraform: simpler(() => Promise.resolve(hcl as StreamParser<unknown>)),
  hcl: simpler(() => Promise.resolve(hcl as StreamParser<unknown>)),
}

/** The grammars in, by language, and those on their way. */
const defined = new Map<string, Grammar>()
const loading = new Map<string, Promise<Grammar | null>>()
const described = new Map<string, LanguageDescription>()

/** Whether kelve has a grammar for this language. */
export const knows = (lang: string | null | undefined): lang is string => !!lang && Object.hasOwn(GRAMMARS, lang)

/** A state with its code parsed, as far as a few milliseconds go, so it's
 * coloured from the first paint rather than a moment after. */
export function parsed(state: EditorState): EditorState {
  ensureSyntaxTree(state, state.doc.length, 50)
  return state
}

/** Fetches a language's grammar, once: it, or none for a language kelve doesn't know or couldn't fetch. */
export function loadGrammar(lang: string | null | undefined): Promise<Grammar | null> {
  if (!knows(lang)) return Promise.resolve(null)
  const had = defined.get(lang)
  if (had) return Promise.resolve(had)
  let going = loading.get(lang)
  if (!going) {
    going = GRAMMARS[lang]().then(
      (g) => {
        defined.set(lang, g)
        return g
      },
      () => null,
    )
    loading.set(lang, going)
  }
  return going
}

/**
 * A language as a markdown grammar asks for one, for the code in a fence:
 * fetched as the fence is parsed. One for each language, so it's fetched once.
 */
export function describe(lang: string): LanguageDescription | null {
  if (!knows(lang)) return null
  let d = described.get(lang)
  if (!d) {
    d = LanguageDescription.of({
      name: lang,
      load: async () => {
        const g = await loadGrammar(lang)
        if (!g) throw new Error(`kelve couldn’t fetch the grammar for ${lang}.`)
        return g instanceof LanguageSupport ? g : new LanguageSupport(g)
      },
    })
    described.set(lang, d)
  }
  return d
}

/**
 * Highlighting. Full, the default: keywords, types, properties and calls
 * have colours too, as an IDE colours them. Quiet: what you scan for has a
 * colour, and nothing else; keywords are plain, comments stand out a
 * little. No bold or italic either way.
 */
export const colours = syntaxHighlighting(HighlightStyle.define([
  { tag: [t.string, t.special(t.string), t.regexp, t.character, t.inserted], color: 'var(--c-string)' },
  { tag: [t.number, t.bool, t.null, t.atom, t.constant(t.variableName), t.constant(t.name)], color: 'var(--c-const)' },
  { tag: [t.comment, t.lineComment, t.blockComment, t.docComment], color: 'var(--c-comment)' },
  {
    tag: [t.definition(t.variableName), t.function(t.definition(t.variableName)), t.definition(t.typeName), t.definition(t.propertyName), t.definition(t.className), t.macroName],
    color: 'var(--c-def)',
  },
  { tag: t.heading, color: 'var(--ink)' },
  { tag: t.link, color: 'var(--c-def)' },
  // Full highlighting only: in quiet, these are the code's own colour.
  { tag: [t.keyword, t.controlKeyword, t.operatorKeyword, t.definitionKeyword, t.moduleKeyword, t.modifier, t.self], color: 'var(--hl-keyword)' },
  { tag: [t.typeName, t.className, t.namespace], color: 'var(--hl-type)' },
  { tag: [t.propertyName, t.attributeName, t.labelName], color: 'var(--hl-attr)' },
  { tag: [t.function(t.variableName), t.function(t.propertyName)], color: 'var(--hl-call)' },
  { tag: [t.operator, t.punctuation, t.bracket], color: 'var(--hl-punct)' },
]))
