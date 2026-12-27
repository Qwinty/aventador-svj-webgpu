// Another light in the hall. It does not switch: the lamps go over into the others one after another, so the hall never
// gets dark; `between` in gpu/lights.ts says how. Who changes their mind halfway gets the same way back.
import type { LightName, ViewSettings } from '../contracts';

export const CHANGE_S = 1.5;
/** With reduced motion. */
const PLAIN_S = 0.3;
const LIGHT = 'svj.light';

export const LIGHTS: Record<LightName, string> = { blades: 'Light blades', dusk: 'Dusk' };

/** The light of the last visit. A browser that blocks storage refuses even to be asked. */
export function rememberedLight(): LightName {
  try {
    const name = localStorage.getItem(LIGHT);
    return name !== null && Object.hasOwn(LIGHTS, name) ? (name as LightName) : 'blades';
  } catch { return 'blades'; }
}
function remember(name: LightName): void {
  try { localStorage.setItem(LIGHT, name); } catch { /* for this visit only */ }
}

export class LightChange {
  constructor(private readonly view: Pick<ViewSettings, 'light' | 'relight'>, private readonly setView: (patch: Partial<ViewSettings>) => void) {}

  start(to: LightName): void {
    const { light, relight } = this.view;
    if (to === light) return;
    remember(to);
    // With two of them, whoever chooses during a change wants to go back.
    this.setView({ light: to, relight: relight ?? { from: light, to, at: 0 } });
  }

  /** Once per frame. */
  update(dt: number, plain: boolean): void {
    const { light, relight } = this.view;
    if (!relight) return;
    const step = dt / (plain ? PLAIN_S : CHANGE_S);
    const at = relight.at + (light === relight.to ? step : -step);
    this.setView({ relight: at <= 0 || at >= 1 ? undefined : { ...relight, at } });
  }
}
