/** A critically damped spring, exact for any time step. `rate` in 1/s: it settles in about 5.5 / rate seconds. */
export class Spring {
  value = 0;
  goal = 0;
  private speed = 0;

  constructor(private readonly rate: number) {}

  /** Whether the value changed. */
  update(dt: number): boolean {
    if (this.value === this.goal) return false;
    const { rate, goal } = this;
    const away = this.value - goal;
    const push = this.speed + rate * away;
    const decay = Math.exp(-rate * dt);
    this.value = goal + (away + push * dt) * decay;
    this.speed = (this.speed - rate * push * dt) * decay;
    if (Math.abs(this.value - goal) < 2e-4 && Math.abs(this.speed) < 2e-3) {
      this.value = goal;
      this.speed = 0;
    }
    return true;
  }
}
