// What the person writes, straight in the page: markdown, live, on CodeMirror
// (ui/WriterEditor.tsx). The editor is fetched the first time something's
// written, so the pages where nothing is never carry it; until it's in, the
// place to write shows, with its placeholder, and takes the words then.

import { type CSSProperties, forwardRef, lazy, Suspense } from 'react'
import type { Extension } from '@codemirror/state'
import type { EditorView } from '@codemirror/view'
import '../styles/writer.css'

export type WriterHandle = {
  focus(): void
  insertCode(code: string, lang: string | null, label: string | null): void
  value(): string
  /** The editor itself, for what a page adds to it. */
  view(): EditorView | null
}

export type WriterProps = {
  value: string
  placeholder: string
  label: string
  autoFocus?: boolean
  /** Room while empty, in lines. Once there's text it fits the text. */
  minLines?: number
  onChange: (markdown: string) => void
  /** Cmd+Enter or Ctrl+Enter. */
  onCommit?: () => void
  /** Esc, and leaving it empty. */
  onLeave?: () => void
  onBlur?: () => void
  /** Empty, it closes as it's left, unless this says not to: to select lines to add, say. */
  stays?: () => boolean
  /** What a page adds: it comes first, so its keys are asked first. Given once. */
  extensions?: Extension
  /** Its text moved or changed size: for what a page lays out beside its lines. */
  onLayout?: () => void
}

const Editor = lazy(() => import('./WriterEditor'))

export const Writer = forwardRef<WriterHandle, WriterProps>(function Writer(props, ref) {
  const lines = { '--wr-lines': props.minLines ?? 1 } as CSSProperties
  return (
    <Suspense
      fallback={
        <div className="wr wr-coming" style={lines} aria-busy="true" aria-label={props.label}>
          {props.value || <span className="cm-placeholder">{props.placeholder}</span>}
        </div>
      }
    >
      <Editor {...props} ref={ref} />
    </Suspense>
  )
})
