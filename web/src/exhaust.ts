// How hot the exhaust is, for the picture: heat from the gas, heat radiated and carried off by the air. The sound has a wall of its own
// (`exhaust_temp` in the snapshot), which follows the gas within a second or two. No DOM here.
//
// Sourced: density and heat capacity of Inconel 625 (Special Metals), emissivity of oxidised Inconel (NACA TN 4121), gas at idle and at
// full power (Heywood: 300 to 400 C and about 900 C; 536 and 762 C were measured at the head of a Rotax 912, Czarnigowski and others,
// 2019), heat transfer in pipes and how much more of it there is behind an engine (2.3 times in the manifold, 1.6 in the tailpipe, as
// reviewed in Computation 13/9/223), still air round a pipe (textbook), bore of the pipes (`engine_bay/exhaust.rs`).
// Chosen: thickness of the walls, how much of its surroundings each place sees, air pumped through without fuel, heat of the bangs.
import { smoothstep } from './curve';
import { IDLE_RPM } from './generated/abi';
import { ENGINE } from './interaction/driver';
import type { SharedState } from './shared';

const ROOM_K = 293;
const DENSITY = 8440;
/** J/(kg K) and emissivity, both nearly straight lines. */
const capacity = (k: number) => 410 + 0.244 * (k - 294);
const emissivity = (k: number) => 0.69 + 1.95e-4 * (k - 589);
const STEFAN = 5.67e-8;

/** Cylinders that share the pipe; its bore, m; heat transfer against steady flow; wall, m; share of what it radiates that does not come
 *  back from its hot neighbours; share of the bangs' heat that is free by then. The merge is a cone with the ends of three pipes inside.
 *  Behind it the can of a catalyst holds its filling, too. */
const ZONES = [
  { cylinders: 1, bore: 0.032, pulsing: 2.3, wall: 0.0012, sees: 0.85, bangs: 0 },
  { cylinders: 3, bore: 0.048, pulsing: 2.3, wall: 0.0024, sees: 0.7, bangs: 0.6 },
  { cylinders: 3, bore: 0.060, pulsing: 1.6, wall: 0.0031, sees: 0.6, bangs: 1 },
] as const;
/** Between two of them, inner surface, m2: a pipe of 0.45 m, and the neck of the cone. */
const [PIPE_AREA, NECK_AREA] = [0.045, 0.012] as const;
/** Exhaust gas at about 1,000 K: J/(kg K), W/(m K), Pa s. */
const [GAS_CP, CONDUCTS, VISCOSITY] = [1150, 0.0667, 4.24e-5] as const;
/** W/(m2 K) for each (kg/s) ** 0.8 of one cylinder: Nu = 0.027 Re ** 0.8 Pr ** 0.33. */
const PASSES = ZONES.map(({ cylinders, bore, pulsing }) =>
  (pulsing * 0.027 * 0.89 * CONDUCTS * ((4 * cylinders) / (Math.PI * bore * VISCOSITY)) ** 0.8) / bore);
/** W/(m2 K) for the fourth root of each kelvin above the room; and what an engine that turns adds by stirring the air of its bay. */
const RISES = ZONES.map(({ bore, wall }) => 1.32 / (bore + 2 * wall) ** 0.25);
const STIRRED = 5;

/** kg of mixture that fill all cylinders. */
const CHARGE = 6.498e-3 * 1.28;
/** Gas of an engine that hardly breathes, and at full power, K; between them it grows with the root of the flow. kg/s at full power. */
const [FAINT_K, FULL_K] = [720, 1180] as const;
const FULL_FLOW = (CHARGE * 8500) / 120;
/** Air that went through hot cylinders without fuel. */
const PUMPED_K = 480;
/** In neutral `drivetrain.rs` lights late: a charge pushes so much less, and what it does not push leaves as heat, K. */
const [LATE_PUSH, LATE_K] = [0.65, 170] as const;
/** Nm: the drag of the engine in `drivetrain.rs` with the pumping of unlit cylinders, and the most it pushes. */
const drag = (rpm: number) => 81 + 0.0046 * rpm + 3.4e-7 * rpm * rpm;
const push = (rpm: number) => 720 - 1.1e-5 * (rpm - 6750) ** 2;
/** Below the first the control unit never cuts the fuel; from the second on it may. */
const [ALWAYS_LIT, MAY_CUT] = [1150, 1500] as const;
/** W for each unit of `overrun_flash`. On the limiter in CORSA every fourth unlit charge of `gas.rs` holds fuel, about 150 a second of
 *  1.1 kJ each, and three quarters of it burn in the pipes; the flash is 0.6 there. No more than half of all charges can. */
const BANGS = 2.0e5;
const MOST_BANGS_K = 900;
/** A picture sees one firing, or one cut. The wall feels the mean of many: over so many seconds. */
const MEAN_S = 1;

/** So long without a picture, seconds, and the page was hidden: the engine idled, no foot was on the gas. After the second nothing
 *  changes any more. */
const [HIDDEN_S, FOREVER_S] = [1, 7200] as const;
const IDLE_THROTTLE = 0.005;
const STEP_S = 1;

export class Exhaust {
  /** K: the hottest place of the thin pipes at the head (outer side of their first bends), where three of them merge, and catalysts with
   *  the pipe behind. Mean of both banks. */
  kelvin: [number, number, number] = [ROOM_K, ROOM_K, ROOM_K];
  /** Means of the gas: kg/s, that times its temperature, and W of the bangs. */
  private flow = 0;
  private heat = 0;
  private bangs = 0;
  /** Of the engine, at the last look. */
  private state: number = ENGINE.off;
  private last?: number;

  /** `now`: seconds of the real clock, because the pipes cool on while the page sleeps or is hidden. */
  update(shared: Pick<SharedState, 'getControl' | 'snapshot'>, now: number): void {
    const before = this.last ?? now;
    this.last = Math.max(now, before);
    const seconds = Math.min(FOREVER_S, this.last - before);
    const was = this.state;
    this.state = shared.snapshot('engine_state');
    if (seconds === 0) return;
    const hidden = seconds > HIDDEN_S;
    // It idled if somebody saw it start or run, and it still does or is only now stopping. A start that wakes the page came after a sleep
    // without the engine.
    const idled = this.state >= ENGINE.running && (was === ENGINE.cranking || was === ENGINE.running);
    const rpm = hidden ? (idled ? IDLE_RPM : 0) : this.state === ENGINE.off ? 0 : shared.snapshot('rpm');
    const throttle = hidden ? IDLE_THROTTLE : shared.snapshot('throttle_effective');
    // As in `vapour.ts`: the plates limit the charge the more, the faster the engine asks for it.
    const filling = Math.min(1, ((throttle + 0.004) * 28 * 850) / Math.max(rpm, 200));
    const flow = (CHARGE * filling * rpm) / 120;
    const late = hidden || shared.snapshot('gear') !== 0 ? 0 : smoothstep(0.05, 0.5, throttle);
    const pushed = hidden ? 0 : (shared.snapshot('torque') + drag(rpm)) / (push(rpm) * filling * (1 - (1 - LATE_PUSH) * late));
    const lit = Math.min(1, Math.max(0, pushed, 1 - smoothstep(ALWAYS_LIT, MAY_CUT, rpm)));
    const burnt = FAINT_K + (FULL_K - FAINT_K) * Math.sqrt(flow / FULL_FLOW) + LATE_K * late;
    const heat = flow * (PUMPED_K + (burnt - PUMPED_K) * lit);
    const bangs = hidden ? 0 : Math.min(BANGS * shared.snapshot('overrun_flash'), MOST_BANGS_K * GAS_CP * flow);
    const steps = Math.ceil(seconds / STEP_S);
    for (let i = 0; i < steps; i++) this.step(seconds / steps, flow, heat, bangs, rpm > 0 ? STIRRED : 0);
  }

  private step(dt: number, flow: number, heat: number, bangs: number, stirred: number): void {
    const follow = 1 - Math.exp(-dt / MEAN_S);
    this.flow += (flow - this.flow) * follow;
    this.heat += (heat - this.heat) * follow;
    this.bangs += (bangs - this.bangs) * follow;
    // The last breath of an engine that stands carries nothing.
    const flows = this.flow > 1e-5;
    const each = this.flow / 12;
    const rush = flows ? each ** 0.8 : 0;
    const banged = flows ? this.bangs / (this.flow * GAS_CP) : 0;
    const [pipes, merges, cats] = this.kelvin;
    // On its way the gas comes nearer to the walls, or takes their heat along.
    const atPipes = flows ? this.heat / this.flow : pipes;
    const cooled = (area: number, zone: 0 | 1) => flows ? Math.exp((-PASSES[zone] * rush * area) / (each * ZONES[zone].cylinders * GAS_CP)) : 1;
    const atMerges = pipes + (atPipes - pipes) * cooled(PIPE_AREA, 0);
    const atCats = merges + (atMerges - merges) * cooled(NECK_AREA, 1);
    const next = (zone: 0 | 1 | 2, k: number, gas: number) => {
      const { wall, sees, bangs: free } = ZONES[zone];
      const above = k - ROOM_K;
      const gained = PASSES[zone] * rush * (gas + free * banged - k);
      const lost = sees * emissivity(k) * STEFAN * (k ** 4 - ROOM_K ** 4) + (RISES[zone] * above ** 0.25 + stirred) * above;
      return Math.max(ROOM_K, k + ((gained - lost) / (wall * DENSITY * capacity(k))) * dt);
    };
    this.kelvin = [next(0, pipes, atPipes), next(1, merges, atMerges), next(2, cats, atCats)];
  }
}
