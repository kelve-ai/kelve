// The art's gallery, at #/example/art: every scene, moving, on the page's
// one clock. #/example/art/<scene> shows one. `theme=light` or `theme=dark`
// draws it so; `t=<ms>` stops the clock and steps it to that moment, the
// same every time (the screenshot tests use it); `still` draws it as
// reduced motion does.

import { useEffect, useRef } from 'react'
import * as lib from '../index'
import { Clock } from '../index'
import { SCENES, type Ctx } from './scenes'
import './gallery.css'

declare global {
  interface Window {
    /** What the gallery's tests reach: its clock, and what its scenes hand out. */
    __art?: { clock: Clock; handles: Record<string, unknown>; ready: boolean; lib: typeof lib }
  }
}

function params() {
  const [path, query = ''] = location.hash.replace(/^#\/?/, '').split('?')
  const q = new URLSearchParams(query), t = q.get('t')
  return { only: path.split('/')[2] ?? '', theme: q.get('theme'), t: t == null ? null : Number(t), still: q.has('still'), query }
}

export function ArtGallery() {
  const p = params()
  const root = useRef<HTMLDivElement>(null)
  const list = p.only ? SCENES.filter((s) => s.id === p.only) : SCENES
  useEffect(() => {
    if (p.theme === 'light' || p.theme === 'dark') document.documentElement.dataset.theme = p.theme
    const stopped = p.t != null
    const clock = new Clock({ still: p.still || undefined, start: !stopped })
    const c: Ctx = { clock, stopped, handles: {} }
    const els = [...(root.current?.querySelectorAll<HTMLElement>('[data-scene]') ?? [])]
    const offs = els.map((el) => SCENES.find((s) => s.id === el.dataset.scene)!.mount(el, c))
    if (stopped) clock.run(p.t ?? 0)
    clock.draw()
    window.__art = { clock, handles: c.handles, ready: true, lib }
    return () => {
      clock.stop()
      offs.forEach((f) => f())
      delete window.__art
    }
    // The gallery is drawn once for its address; a new address is a new page.
  }, [])
  useEffect(() => {
    const on = () => location.reload()
    window.addEventListener('hashchange', on)
    return () => window.removeEventListener('hashchange', on)
  }, [])
  const q = p.query ? `?${p.query}` : ''
  return (
    <main className="ag" ref={root}>
      {!p.only && (
        <header className="ag-head">
          <h1>The art</h1>
          <p>Every picture kelve draws, on one clock. Light and dark, moving and stopped:</p>
          <p className="ag-ways">
            <a href={`#/example/art?theme=light`}>Light</a> <a href={`#/example/art?theme=dark`}>Dark</a> <a href={`#/example/art?t=2000${p.theme ? `&theme=${p.theme}` : ''}`}>Stopped</a> <a href={`#/example/art?still${p.theme ? `&theme=${p.theme}` : ''}`}>Reduced motion</a>
          </p>
          <nav className="ag-toc">{SCENES.map((s) => <a key={s.id} href={`#/example/art/${s.id}${q}`}>{s.title}</a>)}</nav>
        </header>
      )}
      {list.map((s) => (
        <section key={s.id} className="ag-scene" id={s.id}>
          <h2>{s.title}</h2>
          <p>{s.line}</p>
          <div className="ag-stage" data-scene={s.id} />
        </section>
      ))}
    </main>
  )
}
