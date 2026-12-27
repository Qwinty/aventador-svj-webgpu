// Everything on the car that opens. The value written here is what the pose and the sound both use.
import type { ControlField } from '../generated/abi';
import type { SharedState } from '../shared';
import { Spring } from './spring';

interface Travel { field: keyof typeof ControlField; index: number; /** Natural frequency, 1/s: about 5.5 / rate seconds to close or open. */ rate: number }

export const OPENINGS = {
  doorL: { field: 'door', index: 0, rate: 3.6 },
  doorR: { field: 'door', index: 1, rate: 3.6 },
  // On gas struts.
  hood: { field: 'front_hood', index: 0, rate: 3.2 },
  // Lifted off by hand: the clips let go in a third of a second, then the cover rises out of the picture.
  deck: { field: 'engine_deck', index: 0, rate: 1.8 },
  // Electric flaps: the car moves them in under half a second.
  alaFrontL: { field: 'ala', index: 0, rate: 14 },
  alaFrontR: { field: 'ala', index: 1, rate: 14 },
  alaRearL: { field: 'ala', index: 2, rate: 14 },
  alaRearR: { field: 'ala', index: 3, rate: 14 },
  cover: { field: 'start_cover', index: 0, rate: 13 },
  button: { field: 'start_button', index: 0, rate: 45 },
} as const satisfies Record<string, Travel>;
export type OpeningName = keyof typeof OPENINGS;

export class Openings {
  private readonly springs = Object.fromEntries(
    Object.entries(OPENINGS).map(([name, o]) => [name, new Spring(o.rate)]),
  ) as Record<OpeningName, Spring>;

  constructor(private readonly shared: SharedState) {}

  set(name: OpeningName, open: number): void { this.springs[name].goal = open; }
  toggle(name: OpeningName): void { this.set(name, this.isOpen(name) ? 0 : 1); }
  /** Open or on its way there. */
  isOpen(name: OpeningName): boolean { return this.springs[name].goal > 0.5; }
  value(name: OpeningName): number { return this.springs[name].value; }
  isMoving(name: OpeningName): boolean { return this.springs[name].value !== this.springs[name].goal; }

  /** Whether anything moved. */
  update(dt: number): boolean {
    let moved = false;
    for (const name of Object.keys(OPENINGS) as OpeningName[]) {
      if (!this.springs[name].update(dt)) continue;
      const { field, index } = OPENINGS[name];
      this.shared.setControl(field, this.springs[name].value, index);
      moved = true;
    }
    return moved;
  }
}
