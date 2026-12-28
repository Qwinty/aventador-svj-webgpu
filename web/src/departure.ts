// How the body leaves the car: where each of its parts is on the way, and how much of it is still there. A pure function
// of the time, so it can turn round half way and a film can ask for any moment.
import type { Departure, Vec3 } from './contracts';
import { PART_COUNT, PartId, XRAY_ROLE } from './generated/abi';

/** The tub alone, once the rest is gone. */
export const TUB_S = 0.7;

/** Seconds from whole to gone. The plain fade is for those who want less motion. */
export const DEPARTURE_S: Record<Departure['way'], number> = { dissolve: 1.1, apart: 2.4 };

/** What leaves in one piece. */
interface Piece {
  parts: readonly number[];
  /** Its turn: 0 goes first, 1 last. */
  turn: number;
  /** Where to, metres. */
  apart: Vec3;
  /** Which of `FADES` it goes with. */
  fade: number;
}
const run = (first: number, count: number): number[] => Array.from({ length: count }, (_, i) => first + i);

/** As a workshop would do it: covers and doors, then the skin, then glass and roof, then the cabin. */
const PIECES: readonly Piece[] = [
  { parts: [PartId.EngineDeck], turn: 0, apart: [0, 1.0, -0.5], fade: 0 },
  { parts: [PartId.FrontHood, ...run(PartId.HoodStrutBody, 4)], turn: 0.08, apart: [0, 0.9, 0.7], fade: 0 },
  { parts: [PartId.DoorL, PartId.DoorStrutBody, PartId.DoorStrutRod], turn: 0.16, apart: [1.3, 0, 0], fade: 0 },
  { parts: [PartId.DoorR, PartId.DoorStrutBody + 1, PartId.DoorStrutRod + 1], turn: 0.16, apart: [-1.3, 0, 0], fade: 0 },
  { parts: [PartId.RearWingStatic, PartId.AlaRearL, PartId.AlaRearR], turn: 0.28, apart: [0, 0.7, -1.0], fade: 0 },
  { parts: [PartId.NoseSkin, PartId.LampStatic, PartId.AlaFrontL, PartId.AlaFrontR], turn: 0.38, apart: [0, 0, 1.4], fade: 1 },
  { parts: [PartId.TailSkin, PartId.TailLamps], turn: 0.38, apart: [0, 0, -1.4], fade: 1 },
  { parts: [PartId.FenderSkin], turn: 0.5, apart: [1.2, 0, 0.3], fade: 1 },
  { parts: [PartId.FenderSkin + 1], turn: 0.5, apart: [-1.2, 0, 0.3], fade: 1 },
  { parts: [PartId.FlankSkin, PartId.SideIntakeL], turn: 0.56, apart: [1.2, 0, -0.2], fade: 1 },
  { parts: [PartId.FlankSkin + 1, PartId.SideIntakeR], turn: 0.56, apart: [-1.2, 0, -0.2], fade: 1 },
  { parts: [PartId.GlazingStatic, PartId.RoofSkin], turn: 0.72, apart: [0, 1.1, 0], fade: 2 },
  // Plain sheets that nobody sees on the whole car: they fade where they are, while the panels draw the eye.
  { parts: [PartId.BayLiner, PartId.UnderbodyStatic], turn: 0.5, apart: [0, 0, 0], fade: 1 },
  // Fades where it is: the closed roof of the tub stands right over it.
  { parts: [PartId.ShellStatic, PartId.InteriorStatic, PartId.BrakePedal, PartId.TunnelTrim, ...run(PartId.StartCover, 6)], turn: 1, apart: [0, 0, 0], fade: 3 },
];
/** The bare carbon, when it is to go as well: last, with the cabin. What the lift holds goes with what holds it. */
const TUB: Piece = { parts: [PartId.Tub, PartId.TubTunnel, PartId.TubShell, ...run(PartId.LiftRing, 3)], turn: 1, apart: [0, 0, 0], fade: 3 };
/** Bare chassis under skin and lining, which would show through the glass of the whole car. It is there before the first
 *  panel uncovers it. */
export const COMES: ReadonlySet<number> = new Set([PartId.TubShell, PartId.TubFrame]);
/** From this share of the whole time on. */
const COME = 0.08;

export const TUB_PARTS: ReadonlySet<number> = new Set(TUB.parts);

const ALL = [...PIECES, TUB];
/** The piece a part leaves with, or -1. */
export const PIECE_OF: readonly number[] = Array.from({ length: PART_COUNT }, (_, part) => ALL.findIndex((p) => p.parts.includes(part)));
export const LEAVES: ReadonlySet<number> = new Set(ALL.flatMap((p) => p.parts));

/** Share of the whole time that one piece is on its way. */
const TRAVEL = 0.52;
/** When pieces fade, in shares of the whole time. Those that fade together do so by the same number: a picture has four samples a
 *  pixel, so at most three such numbers may be under way at a time (`seatsOf`), and each costs up to a millisecond. */
const FADES: readonly (readonly [from: number, to: number])[] = [[0.3, 0.54], [0.5, 0.75], [0.64, 0.866], [0.78, 1]];

const clamp = (x: number) => Math.min(1, Math.max(0, x));
/** Starts gently and is still under way where the piece fades. */
const ease = (u: number) => u * u * (3 - 2 * u);
/** What is left of something that fades where it stands. The old pictures it is blended with still show it for some frames, so its end is
 *  slower than that of `ease`. */
const lingers = (u: number) => (1 - u) ** 3 * (1 + 3 * u);

/** What is left of everything. */
export interface Presence {
  /** 0 gone .. 1 whole, per part. */
  parts: Float32Array<ArrayBuffer>;
  /** Pieces that have left their place, one bit each. */
  moved: number;
  /** Pieces that do not leave, one bit each: casings of glass fade as well, and that is no leaving. */
  stay: number;
}

/** Role of the casings that turn to glass. */
export const CASING = 1;

/** Moves the leaving parts of `pose` and says what is left of them; null while the body is whole. A part that is gone
 *  gets an empty matrix, which every pass takes for out of view. */
export function depart(pose: Float32Array, body: Departure | undefined): Presence | null {
  if (!body || body.gone <= 0) {
    for (const part of COMES) pose.fill(0, part * 16, part * 16 + 16);
    return null;
  }
  const parts = new Float32Array(PART_COUNT).fill(1);
  if (body.gone < COME) for (const part of COMES) parts[part] = body.gone / COME;
  const tubGone = body.gone >= 1 ? body.tubGone ?? (body.tub ? 0 : 1) : 0;
  const stays = body.gone >= 1 ? tubGone === 0 : body.tub;
  const presence: Presence = { parts, moved: 0, stay: stays ? 1 << PIECES.length : 0 };
  for (const part of tubGone > 0 && tubGone < 1 ? TUB.parts : []) parts[part] = lingers(tubGone);
  for (const piece of stays || tubGone < 1 && body.gone >= 1 ? PIECES : ALL) {
    const way = ease(clamp((body.gone - piece.turn * (1 - TRAVEL)) / TRAVEL));
    const [from, to] = body.way === 'dissolve' ? [0, 1] : FADES[piece.fade];
    const faded = clamp((body.gone - from) / (to - from));
    const share = body.way === 'dissolve' || piece.fade === 3 ? lingers(faded) : 1 - ease(faded);
    const [x, y, z] = body.way === 'apart' ? piece.apart.map((d) => d * way) : [0, 0, 0];
    if (Math.hypot(x, y, z) > 0) presence.moved |= 1 << PIECE_OF[piece.parts[0]];
    for (const part of piece.parts) {
      const m = part * 16;
      if (body.gone >= 1 || share <= 0) {
        parts[part] = 0;
        pose.fill(0, m, m + 16);
        continue;
      }
      parts[part] = Math.min(parts[part], share);
      pose[m + 12] += x;
      pose[m + 13] += y;
      pose[m + 14] += z;
    }
  }
  if (body.inside > 0) XRAY_ROLE.forEach((role, part) => { if (role === CASING) parts[part] = Math.min(parts[part], 1 - body.inside); });
  return presence;
}

/** Whether some parts are neither whole nor gone. */
export const halfThere = (presence: Presence | null): boolean => presence !== null && presence.parts.some((share) => share > 0 && share < 1);

/** The four samples of a pixel while parts are half there: how much each counts, and which of them show a part, one bit each. */
export interface Seats { shares: [number, number, number, number]; shows: Uint32Array<ArrayBuffer> }
const WHOLE: Seats = { shares: [0.25, 0.25, 0.25, 0.25], shows: new Uint32Array(PART_COUNT).fill(15) };

/** One seat for everything that is there at all, one without what is farthest on its way, and so on; the last shows only what
 *  stays. A seat counts as much as its first part has more of itself left than the last one that is missing in it. Samples to
 *  spare go to those that count most, for smoother edges. */
export function seatsOf(presence: Presence | null): Seats {
  if (!presence || !halfThere(presence)) return WHOLE;
  const steps = [...new Set([...presence.parts].filter((share) => share > 0 && share < 1))].sort((a, b) => a - b).concat(1);
  if (steps.length > 4) throw new Error('more than three shares at a time');
  const seats = steps.map((share, i) => ({ share, counts: share - (steps[i - 1] ?? 0), samples: 1 }));
  for (let spare = 4 - seats.length; spare > 0; spare--) seats.reduce((a, b) => (b.counts / b.samples > a.counts / a.samples ? b : a)).samples++;
  const samples = seats.flatMap(({ share, counts, samples: n }) => Array<{ share: number; counts: number }>(n).fill({ share, counts: counts / n }));
  return {
    shares: samples.map((s) => s.counts) as Seats['shares'],
    shows: Uint32Array.from(presence.parts, (share) => samples.reduce((bits, s, k) => (share >= s.share ? bits | (1 << k) : bits), 0)),
  };
}

/** Pieces that rays pass by, one bit each: those of which more than half is gone. */
export const piecesGone = ({ parts, stay }: Presence): number => ALL.reduce((bits, { parts: [part] }, i) => (parts[part] < 0.5 ? bits | (1 << i) : bits), 0) & ~stay;

/** The lamps come up while the last panels fade: the whole car never shows them. */
const HALL_FROM = 0.55;

/** How far the lamps have come up, 0 .. 1. */
export const bareness = (body: Departure | undefined): number => ease(clamp(((body?.gone ?? 0) - HALL_FROM) / (1 - HALL_FROM)));

/** The strength of the hall's lamps with this much of the body gone. `bare`: how much stronger each burns once it is gone. */
export function hallFor(hall: readonly number[] | undefined, body: Departure | undefined, bare: readonly number[]): readonly number[] | undefined {
  const up = bareness(body);
  return up === 0 ? hall : bare.map((gain, k) => (hall?.[k] ?? 1) * (1 + (gain - 1) * up));
}
