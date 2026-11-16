// Change look (#/quarters/look): the naming screen again, from the
// quarters. Keep keeps the name, shape and colour and goes back; escape
// goes back with nothing changed.

import type { PersonaView } from '../api/types'
import { hrefOf, type PageProps } from '../routes'
import { Naming } from '../ship/Naming'
import { useLoad } from '../useLoad'

export function Look({ example }: PageProps) {
  const p = useLoad<PersonaView>('/api/persona', ['persona']).data
  if (!p) return <section className="namer" aria-busy="true" />
  return <Naming name={p.name} look={p.look} first={false} example={example} done={() => (location.hash = hrefOf('quarters', example))} />
}
