import { PartId } from '../generated/abi';

/** The build groups that engine cover and body hide. */
export const MECHANICS = ['engine_bay', 'suspension', 'monocoque', 'cutaway'] as const;
export type Mechanics = (typeof MECHANICS)[number];
/** The bare carbon. It goes as well when asked to, but has the light of what stays. */
export const TUB = new Set<number>([PartId.Tub, PartId.TubTunnel, PartId.TubShell]);
/** The fixed skin in the pieces in which it leaves the car; `ShellStatic` is what goes last. */
export const SKINS = new Set<number>([PartId.ShellStatic, PartId.NoseSkin, PartId.FenderSkin, PartId.FenderSkin + 1, PartId.FlankSkin, PartId.FlankSkin + 1, PartId.RoofSkin, PartId.TailSkin]);
export const isMechanics = (group: string): group is Mechanics => (MECHANICS as readonly string[]).includes(group);
