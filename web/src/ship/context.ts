// The ship, for the pages beside it: the sandbox's areas dress its room as
// each is pointed at.

import { createContext, useContext } from 'react'
import type { ShipArt } from './art'

export const ShipContext = createContext<ShipArt | undefined>(undefined)

/** The ship the page is beside, if it's on one. */
export const useShip = () => useContext(ShipContext)
