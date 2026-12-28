// How warm the water and the oil of the engine are, what the dash says of it, and how much power the control unit leaves. The car
// stands: no wind passes the radiators, so whoever holds gas and brake together on the lift makes more heat than their fans take away.
// No DOM here.
//
// From photographs of the SVJ's dash: the scale of the oil (50, 130, 170 C, red from 154 on) and the look of the warning.
// Chosen, because no source for the L539 was found: thermostat, fans, limits and heat, all usual for such engines.
import { smoothstep } from './curve';
import { IDLE_RPM } from './generated/abi';
import type { SharedState } from './shared';

const ROOM_C = 25;
/** The engine has run a while ago, and with it off nothing gets colder than this, or whoever looks round first would find the marker of
 *  the oil at the end of its scale for a minute. */
const START_C = 60;
/** The thermostat begins to open, and is open. */
const [OPENS_C, OPEN_C] = [84, 94];
/** Fans, warning lamp, and power cut: on from the first on, off from the second down. */
const FANS_C = [98, 92] as const;
const WARNS_C = [112, 109] as const;
const CUTS_C = [118, 104] as const;
/** The oil cuts the power where its scale turns red, and is well again here. */
const OIL_CUTS_C = [154, 138] as const;
/** Below this the lamp is blue. */
const COLD_C = 75;

/** kJ/K. Water that the shut thermostat keeps in the engine, and all of it with the radiators and the metal round it. The first is a
 *  fifth of what a real engine would have (about 100): that one needs five minutes at idle, and a visitor would see a gauge that stands
 *  still. The second is less, too (about 300). */
const [SMALL_LOOP, WHOLE_LOOP] = [21, 230] as const;
const OIL = 18;
/** kW into the water: always, for each rpm, and for each kW at the crank, which is less than none in overrun. */
const [STEADY, PER_RPM, PER_KW] = [9.5, 0.004, 0.36] as const;
/** Radiators, kW/K: in still air, with the fans on, and what is left of either when the pump stands. */
const [STILL_AIR, FANNED, PUMP_STANDS] = [0.21, 1.25, 0.35] as const;
/** Oil: half the drag of the engine in `drivetrain.rs`, Nm; the pistons' share for each kW at the crank; to the water through its
 *  cooler, kW/K at idle and with the engine off. */
const friction = (rpm: number) => 0.5 * (36 + 0.0046 * rpm + 3.4e-7 * rpm * rpm);
const [PISTONS, COOLER, COOLER_STANDS] = [0.05, 0.34, 0.02] as const;

/** Opening of the plates while the power is cut: about 120 kW of 430. It holds the revs, and the fans take away more than its heat. */
const LEFT = 0.06;
/** `pedal_power` of the drive modes in `drivetrain.rs`: how the pedal opens the plates. */
const PEDAL = [2.3, 1.8, 1.4] as const;
/** The power goes and comes in so many seconds. */
const FADES_S = 2.5;
/** So long without a picture, seconds, and the page was hidden: the foot was off the gas. After the second nothing changes any more. */
const [HIDDEN_S, FOREVER_S] = [1, 7200] as const;
const STEP_S = 1;

/** On the dash: nothing, the water is cold, hot, or so hot that the power is cut. */
export const LAMP = { none: 0, cold: 1, hot: 2, cut: 3 } as const;
type Lamp = (typeof LAMP)[keyof typeof LAMP];
/** Finer than a texel of the dash; each step is a new picture. */
const MARKS = 400;
/** Where on its scale the oil stands, 0 .. 1. 130 C are printed in the middle. */
const markOf = (oil: number) => Math.round(Math.min(1, Math.max(0, oil < 130 ? (oil - 50) / 160 : 0.5 + (oil - 130) / 80)) * MARKS) / MARKS;
/** `Frame.heat`: the mark of the oil, and twice the lamp. */
export const heatOf = (oil: number, lamp: Lamp): number => markOf(oil) + 2 * lamp;
/** What every still shows unless it asks for something else, water and oil: older ones have the oil at 0.62 of its scale. */
export const IN_STILLS: readonly [number, number] = [90, 139.6];

const holds = (on: boolean, celsius: number, [from, to]: readonly [number, number]) => celsius >= from || (on && celsius > to);

export class Cooling {
  water = START_C;
  oil = START_C;
  /** The control unit holds the power back. */
  cut = false;
  /** The furthest it follows the pedal, 0 .. 1. */
  power = 1;
  /** `heatOf` what the dash shows. With the engine off the marker rests, and with it the picture. */
  heat = heatOf(START_C, LAMP.none);
  /** How far the power is gone, 0 .. 1. */
  private gone = 0;
  private fans = false;
  private warns = false;
  private last?: number;

  /** For pictures: the dash with these temperatures and the engine on. */
  show([water, oil]: readonly [number, number]): void {
    [this.water, this.oil] = [water, oil];
    this.fans = this.warns = this.cut = false;
    this.judge(0);
    this.heat = heatOf(oil, this.lamp);
  }

  /** `now`: seconds of the real clock, because a hidden page draws nothing while the engine goes on. */
  update(shared: Pick<SharedState, 'getControl' | 'snapshot'>, now: number): void {
    const before = this.last ?? now;
    this.last = Math.max(now, before);
    const seconds = Math.min(FOREVER_S, this.last - before);
    const hidden = seconds > HIDDEN_S;
    const on = shared.snapshot('engine_state') > 0;
    const rpm = hidden && on ? IDLE_RPM : shared.snapshot('rpm');
    const kw = hidden ? 0 : shared.snapshot('power_kw');
    const foot = hidden ? 0 : shared.getControl('throttle');
    const steps = Math.ceil(seconds / STEP_S);
    for (let i = 0; i < steps; i++) this.step(seconds / steps, on ? rpm : 0, kw, foot);
    this.power = LEFT ** (this.gone / PEDAL[shared.getControl('drive_mode')]);
    this.heat = on ? heatOf(this.oil, this.lamp) : this.heat % 2;
  }

  private get lamp(): Lamp {
    if (this.cut) return LAMP.cut;
    if (this.warns) return LAMP.hot;
    return this.water < COLD_C ? LAMP.cold : LAMP.none;
  }

  private step(dt: number, rpm: number, kw: number, foot: number): void {
    const { water, oil } = this;
    const turns = rpm > 0;
    const open = smoothstep(OPENS_C, OPEN_C, water);
    const radiated = (this.fans ? FANNED : STILL_AIR) * (turns ? open : PUMP_STANDS) * (water - ROOM_C);
    const passed = (turns ? COOLER * (rpm / IDLE_RPM) ** 0.8 : COOLER_STANDS) * (oil - water);
    const heated = turns ? Math.max(0, STEADY + PER_RPM * rpm + PER_KW * kw) : 0;
    const rubbed = turns ? Math.max(0, (friction(rpm) * rpm * Math.PI) / 30_000 + PISTONS * kw) : 0;
    this.water += ((heated + passed - radiated) / (SMALL_LOOP + (WHOLE_LOOP - SMALL_LOOP) * open)) * dt;
    if (!turns) this.water = Math.max(START_C, this.water);
    this.oil += ((rubbed - passed) / OIL) * dt;
    this.judge(foot);
    this.gone = Math.min(1, Math.max(0, this.gone + (this.cut ? dt : -dt) / FADES_S));
  }

  /** The power comes back only once the foot is off: with it on the gas it would come and go again and again. */
  private judge(foot: number): void {
    const { water, oil } = this;
    this.fans = holds(this.fans, water, FANS_C);
    this.warns = holds(this.warns, water, WARNS_C);
    this.cut = holds(this.cut, water, CUTS_C) || holds(this.cut, oil, OIL_CUTS_C) || (this.cut && foot > 0.05);
  }
}
