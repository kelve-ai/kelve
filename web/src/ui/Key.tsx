// A key on the button it works: a small keycap inside it, `Start ↵`,
// `Skip esc`, `Home esc`. Only real keys, only on the button that key
// works, never in a sentence. A phone has none, so none is shown there
// (ui.css).

/** The keycap for `k`, inside a button or a link that key works. */
export function Key({ k }: { k: string }) {
  return (
    <kbd className="k" aria-hidden="true">
      {k}
    </kbd>
  )
}
