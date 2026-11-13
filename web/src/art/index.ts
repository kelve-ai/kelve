// kelve's art: the card, its rooms, Dot and the standard agents, the
// workshop and its verbs, and the move between the card and a room. Plain
// TypeScript on canvas, with no framework, so any screen can mount it: each
// part takes the canvas (or the elements) it draws to, and is told what to
// show, played, stepped and disposed of.
//
//   clock.ts      one clock for everything, which tests stop and step
//   palette.ts    the colours; pixels.ts the shapes everything is drawn with
//   agent.ts      Dot, the standard agents and people: looks, poses, what they mean
//   card.ts       the card and its six rooms; day.ts the routine by the hour
//   stage.ts      a stage for the card or a room drawn large, and the walk across the card
//   sets.ts       the rooms drawn large: the quarters, Outside's room, the log, the street
//   workshop/     the sandbox and a session's real place: the rig, the room and its skins,
//                 clips, the verbs in four manners, the stage and the player
//   move.ts       move A, between the card and a room
//   scenes.ts     the scenes screens put on a stage, ready made

import './art.css'

export { Clock, theClock, prefersStill, type Tick } from './clock'
export { PAL, K, COLOURS, GREY, type Colours } from './palette'
export { A, P, R, ctx, disc, disk, glow, hash, line, rng, rows, text, use } from './pixels'
export { DOT, GREY_LOOK, SHAPES, ITEMS, MEANS, MOVE_NAMES, FLOOR, H, look, lookFrom, drawnLook, makeLook, drawAgent, drawPerson, drawBubble, startMove, type Actor, type Arm, type Emote, type Look, type LookKey, type MoveName, type Person } from './agent'
export { APP_ROOMS, SHIP, VIEW, drawFront, drawLive, drawStill, flick, floorOf, ox, roomAt, freshCard, type AppRoom, type CardState, type RoomId } from './card'
export { DAY, HAPPENINGS, greyRoom, happening, periodOf, pickHappening, type Doing, type Happening, type Pass, type Period } from './day'
export { SETS, type SetId } from './sets'
export { Stage, onCard, type Scene, type StageOptions } from './stage'
export { Move, roomOnCard, BIG, DOOR, ROAM, ROAM_BIG, SPOT, type Layers, type MoveOptions, type Places, type Rect } from './move'
export { Film, atDoor, castOf, cardState, lightRoom, mountCard, mountRoom, mountWorkshop, tourRoom, walkIn, walkIntoWorkshop, type CardShow, type CastMember, type FilmLine } from './scenes'
export { Workshop, workshopSpeed, type WorkshopOptions } from './workshop/stage'
export { player, type Player, type PlayerHooks, type Script } from './workshop/player'
export { clipFor, FLOW_VERBS, VERBS, type Step, type VerbName, type Way } from './workshop/verbs'
export { Clip, MANNER, initState, type Manner, type WsState } from './workshop/clip'
export { SKINS, GEO, type SkinId } from './workshop/room'
export { RW, FPS, FR } from './workshop/rig'
