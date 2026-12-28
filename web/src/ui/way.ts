// The way from the empty page to the whole car, as line and note of the loading screens tell it (progress.ts): how far it is,
// what comes next and when. Every step counts as much as it takes. No DOM here.

/** Where the line stands and what is said under it. */
export interface Reached {
  /** Share of the waiting that is over, 0 to 1. */
  share: number;
  /** Where the next step ends, and in how many `seconds` that is expected: until then the line may creep towards it. */
  next: number;
  seconds: number;
  /** What is being made now. */
  words: string;
}

/** How much of the way to the next step is done after `u` times the time it should take: evenly at first, then slower and slower. */
export const creep = (u: number): number => (u < 1 ? 0.65 * u : 1 - 0.35 * Math.exp((-0.65 / 0.35) * (u - 1)));

/** When a step is finished, in seconds from the start, and what is said until then. */
type Step = readonly [name: string, at: number, words: string];
interface Plans { built: readonly Step[]; kept: readonly Step[] }

/** The first paint in index.html says the same. */
const LOADING = 'Loading the car';
const WHEELS = 'Building the wheels';
const ENGINE = 'Building the V12 engine';
const CABIN = 'Building the cabin';
const BODY = 'Shaping the body';
const SHADERS = 'Preparing your graphics card';
const LIGHT = 'Setting the light';

/** Shaders and everything else on the graphics card. It never comes as a step: whoever waits says himself that all is there. */
const LAST = 'light';
/** The three shaders that take longest, by the labels of their pipelines. The first picture waits for them, on a first visit for
 *  seconds after the car is built. How long depends on the visitor's computer more than anything else here, so they get more of
 *  the line than the laptop needs for them: it would stand at its end otherwise. */
const COMPILED = ['shade paint', 'shade', 'reflected car'];
/** Measured on the laptop, 2026-12-26, two visits each. After its last stage the body still gets its ray tree. */
const BIG: Plans = {
  built: [
    ['brakes', 1.0, LOADING], ['monocoque', 1.1, LOADING], ['suspension', 1.6, ENGINE], ['engine_bay', 2.5, ENGINE], ['cutaway', 3.1, ENGINE],
    ['wheels', 3.3, WHEELS], ['shell', 5.0, CABIN], ['cockpit', 5.3, CABIN], ['front', 6.0, BODY], ['trunk', 6.8, BODY],
    ['sides', 9.1, BODY], ['rear', 9.2, BODY], ['bay', 9.5, BODY], ['body', 11.1, 'Preparing the reflections'],
    ['shade paint', 12.6, SHADERS], ['shade', 14.1, SHADERS], ['reflected car', 16.6, SHADERS], [LAST, 17.4, LIGHT],
  ],
  kept: [
    ...['brakes', 'monocoque', 'suspension', 'wheels', 'engine_bay', 'cutaway', 'cockpit', 'body'].map((name, i): Step => [name, 0.05 * (i + 1), LOADING]),
    [LAST, 1.6, LOADING],
  ],
};
/** A phone's car comes in some 200 pieces: wheels, body, then the cabin. `built` on the laptop, `kept` on a OnePlus Ace 2. */
const SMALL: Plans = {
  built: [
    ['14 pieces', 4.7, LOADING], ['28 pieces', 6.9, WHEELS], ['56 pieces', 7.9, BODY], ['98 pieces', 9.2, BODY], ['140 pieces', 10.6, BODY],
    ['182 pieces', 11.5, CABIN], ['200 pieces', 12.8, CABIN], ['first picture', 13.4, LIGHT], [LAST, 14.8, LIGHT],
  ],
  kept: [['200 pieces', 3.6, LOADING], ['first picture', 5, LOADING], [LAST, 9, LIGHT]],
};

/** The same car behind the start screen of an upright phone, where the body comes first and one sees it from its first light on.
 *  Laptop, 2026-12-26. */
const DARK: Plans = {
  built: [
    ['first light', 2.3, LOADING], ['14 pieces', 3.5, LOADING], ['56 pieces', 4.8, WHEELS], ['98 pieces', 6.7, BODY], ['140 pieces', 7.6, BODY],
    ['182 pieces', 8.4, BODY], ['200 pieces', 9.7, CABIN], ['265 pieces', 10.9, LIGHT], [LAST, 11.4, LIGHT],
  ],
  kept: [['200 pieces', 3.6, LOADING], ['first light', 5, LOADING], [LAST, 9, LIGHT]],
};

/** Stages of the body. When it comes from an earlier visit it has none. */
const STAGES = ['shell', 'front', 'trunk', 'sides', 'rear', 'bay'];
/** By then a car kept from an earlier visit is there, counted from the loading screen, because on a busy computer the page itself
 *  starts late. If not, it is being built anew. */
export const KEPT_MS = { big: 2000, small: 7000 };
/** Steps shorter than this share are taken together, or the line would crawl whenever two parts change places. */
const SHORT = 0.04;

export class Way {
  private readonly begun: number;
  private steps: readonly Step[];
  private readonly come = new Set<string>();
  /** What the line had when the car turned out not to be kept: the rest of the way begins there. */
  private base = 0;
  private next = 0;

  /** `parts`: the build groups that will come, or for the small renderer how its car is seen: once it is there, or from the first light on. `kept`: an earlier visit should have left the car here. */
  constructor(private readonly parts: readonly string[] | 'small' | 'dark', private kept: boolean, private readonly tell: (at: Reached) => void, private readonly now = () => performance.now()) {
    this.begun = now();
    this.steps = this.plan();
    this.report();
  }

  /** A build group, a stage of the body, a pipeline, 'first picture' or 'first light'. */
  came(name: string): void {
    // Most pipelines are no step, and telling of them would only set the line off anew.
    if (this.come.has(name) || (name !== 'body' && !this.steps.some(([step]) => step === name) && !COMPILED.includes(name))) return;
    this.come.add(name);
    if (name === 'body') for (const stage of STAGES) this.come.add(stage);
    this.report();
  }

  /** So many pieces of the small car are there. */
  pieces(count: number): void {
    const before = this.come.size;
    for (const [name] of this.steps) if (name.endsWith(' pieces') && parseInt(name, 10) <= count) this.come.add(name);
    if (this.come.size !== before) this.report();
  }

  /** A kept car would be here by now: it is being built anew. */
  late(): void {
    if (!this.kept || [...this.come].some((name) => !COMPILED.includes(name))) return;
    this.kept = false;
    this.base = this.next;
    this.steps = this.plan();
    this.report();
  }

  private plan(): readonly Step[] {
    const { parts } = this;
    const plans = parts === 'small' ? SMALL : parts === 'dark' ? DARK : BIG;
    const steps = this.kept ? plans.kept : plans.built;
    return typeof parts !== 'string' ? steps.filter(([name]) => name === LAST || COMPILED.includes(name) || parts.includes(STAGES.includes(name) ? 'body' : name)) : steps;
  }

  private report(): void {
    const all = this.steps.at(-1)![1];
    const waiting = this.steps.map(([name, at, words], i) => ({ name, seconds: at - (this.steps[i - 1]?.[1] ?? 0), words })).filter(({ name }) => !this.come.has(name));
    const done = all - waiting.reduce((sum, { seconds }) => sum + seconds, 0);
    let ahead = 0;
    for (const { seconds } of waiting) if (ahead < SHORT * all) ahead += seconds;
    // This computer against the one it was measured on. At first there is little to compare.
    const pace = done === 0 ? 1 : ((this.now() - this.begun) / 1000 + 1) / (done + 1);
    const at = (seconds: number) => this.base + (1 - this.base) * (seconds / all);
    this.next = at(done + ahead);
    this.tell({ share: at(done), next: this.next, seconds: ahead * pace, words: waiting[0].words });
  }
}
