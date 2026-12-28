// How fast the wheels turn, for the blur that an open shutter gives them. The angles come from the sound thread, which hands them over
// in steps of its own, so one difference between two pictures says little: the speed is a mean over some of them.

/** Share of the newest picture in the mean. */
const NEWEST = 0.2;
/** Pictures without any change after which a wheel stands. One alone happens while it turns. */
const STANDS = 3;
/** The angles start again after many turns; no wheel turns so far between two pictures, radians. */
const WRAPPED = 40;

export class Turning {
  private last: readonly number[] = [];
  private speeds: readonly number[] = [0, 0, 0, 0];
  private readonly unmoved = [0, 0, 0, 0];

  /** Radians per second, of either sign, from the angles that a picture shows `dt` seconds after the one before. */
  read(angles: readonly number[], dt: number): readonly number[] {
    if (dt <= 0) return this.speeds;
    const { last, unmoved } = this;
    this.last = angles;
    this.speeds = this.speeds.map((speed, i) => {
      const step = angles[i] - (last[i] ?? angles[i]);
      unmoved[i] = step === 0 ? unmoved[i] + 1 : 0;
      if (unmoved[i] >= STANDS) return 0;
      if (Math.abs(step) > WRAPPED) return speed;
      return speed + (step / dt - speed) * (speed === 0 ? 1 : NEWEST);
    });
    return this.speeds;
  }
}
