// The art's colours. Everything kelve draws in pixels takes its colours from
// here: the sets' dusk blues with one warm lamp and teal for anything
// simulated (`PAL`), and the card's own (`K`). They are the prototype's,
// n-ship's, to the digit, and the same on a light page and a dark one: the
// pictures carry their own light.

/** A set's colours, and the workshop's: dusk blues, one warm lamp, teal for anything simulated. */
export const PAL = {
  k0: '#11121f', k1: '#191b30', k2: '#232643', k3: '#2f335a', k4: '#454b7c', k5: '#6b73ae', f2: '#1b1d36',
  warm: '#f3c56b', warm2: '#d2923a', warm3: '#8a5f2e', cream: '#fff4dc', cream2: '#cfc5b0',
  teal: '#66d6c4', teal2: '#2f9590', teal3: '#17404c',
  red: '#e5564b', red2: '#8a3a3a', green: '#62c886', green2: '#2f7d55', amber: '#f0a63c',
  water: '#8fd2f7', water2: '#4f97d8',
  metal: '#b4bad0', metal2: '#858ba8', metal3: '#575c7c',
  tape: '#f0c94a', tape2: '#c29a2c', brass: '#d9a441', brass2: '#a87a2a',
  ink: '#221f1c', kelve: '#e0553a',
} as const

/** The card's colours: the cutaway of a graphics card. */
export const K = {
  night0: '#131127', night1: '#1a1836', night2: '#232045', night3: '#2e2a58',
  hull0: '#211e33', hull1: '#35314f', hull2: '#544f79', hull3: '#8a84b4', sect: '#6b6693',
  steel: '#b8bcd0', steelD: '#8187a4', steelL: '#dfe2ee',
  pcb: '#2f7a66', pcbD: '#225a4d', pcbL: '#49a487',
  gold: '#e9b44c', goldD: '#b98530', lamp: '#ffd98f',
  cream: '#f1e6ca', paper: '#fffaf0', ink: '#221f1c',
  coral: '#e8684a', coralD: '#c44d33',
  clone: '#b3b7c4', cloneD: '#8b90a2', cloneL: '#d6d9e2',
  teal0: '#10303b', teal1: '#1b4a55', teal2: '#3fa7a0', teal3: '#a6efe0',
  plum0: '#3b2944', plum1: '#4b3452', plum2: '#7a5a7c',
  wood0: '#6b4a3a', wood1: '#8f6447', wood2: '#b98a5e',
  orange: '#dc8540', green: '#58a36c', greenL: '#9bd4a6', red: '#e0553a',
  sky: '#bfe3ff', skyL: '#eef8ff', blue: '#4d8fe0', rose: '#df6f9c',
} as const

/** Three colours for a look: its body, its dark and its light. */
export type Colours = readonly [string, string, string]

/** The eight a character can be drawn in. */
export const COLOURS: readonly Colours[] = [
  ['#e8684a', '#c44d33', '#f6a48d'], ['#e9a83a', '#c98420', '#f7d384'], ['#58a36c', '#3d8454', '#9bd4a6'], ['#4d8fe0', '#346fc0', '#9cc3f3'],
  ['#8f73d9', '#7055bd', '#c0b0ef'], ['#df6f9c', '#bf4f7e', '#f3aac6'], ['#3fb3a8', '#2a8f86', '#9adfd6'], ['#5d5b6e', '#43414f', '#9896a8'],
]

/** The standard agents' grey, for all of them. */
export const GREY: Colours = ['#b3b7c4', '#8b90a2', '#d6d9e2']
