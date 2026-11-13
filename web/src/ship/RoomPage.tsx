// A room's page, until its own is built (step 8 for the quarters, the log
// and Outside; the sandbox's, step 7): its name, beside the room.

import { ROOM_NAMES, type PageProps } from '../routes'

export function RoomPage({ room }: PageProps) {
  return (
    <section className="room-page" aria-label={ROOM_NAMES[room]}>
      <h1 className="room-h">{ROOM_NAMES[room]}</h1>
    </section>
  )
}
