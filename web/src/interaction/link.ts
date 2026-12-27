// A state of the page as an address: `?view=engine&paint=viola&winter=1`. Names only. What a link asks for holds for this visit and is
// never remembered as the visitor's own setting. No DOM here.
import type { PaintPreset } from '../contracts';
import type { Controls } from './controls';
import type { ViewName } from './director';
import { PAINTS } from './keys';

/** Two views of See inside: slowed down, and the shift from 2nd to 3rd in it. */
type Inside = 'xray' | 'shift';
export type LinkView = Inside | Exclude<ViewName, 'seat'> | 'cockpit';

/** The views of the page by the name they have in a link. */
const VIEW_OF: Record<Exclude<LinkView, Inside>, ViewName> = {
  engine: 'engine', cockpit: 'seat', passenger: 'passenger', front34: 'front34', front: 'front', side: 'side', rear34: 'rear34', rear: 'rear', top: 'top', wheel: 'wheel',
};
/** Where the page stands without being asked. */
const HOME: ViewName = 'front34';
const PLAIN: PaintPreset = 'verde_ermes';

/** `verde_ermes` is `verde` in a link. */
const shortly = (paint: PaintPreset) => paint.split('_')[0];
const isView = (name: string | null): name is LinkView => name !== null && (name === 'xray' || name === 'shift' || Object.hasOwn(VIEW_OF, name));

export interface State {
  view: LinkView | null;
  paint: PaintPreset | null;
  winter: boolean;
}

/** What is asked for. Whatever else stands there is passed over. */
export function askedBy(query: URLSearchParams): State {
  const view = query.get('view');
  const paint = query.get('paint');
  return {
    view: isView(view) ? view : null,
    paint: (Object.keys(PAINTS) as PaintPreset[]).find((name) => shortly(name) === paint) ?? null,
    winter: ['', '1'].includes(query.get('winter') ?? 'no'),
  };
}

/** The address of a state. What the page does by itself is left out. */
export function addressOf({ origin, pathname }: Pick<Location, 'origin' | 'pathname'>, { view, paint, winter }: State): string {
  const query = new URLSearchParams();
  if (view && view !== HOME) query.set('view', view);
  if (paint && paint !== PLAIN) query.set('paint', shortly(paint));
  if (winter) query.set('winter', '1');
  const words = query.toString();
  return `${origin}${pathname}${words && `?${words}`}`;
}

/** A camera turned by hand has no name, so the link then opens where the page always does. */
export function stateOf({ inside, shift, winter, director: { current }, app }: Controls): State {
  const named = (Object.keys(VIEW_OF) as (keyof typeof VIEW_OF)[]).find((name) => VIEW_OF[name] === current) ?? null;
  return { view: shift.on ? 'shift' : inside ? 'xray' : named, paint: app.view.paint, winter };
}

/** Goes there once the entrance is over. `complete`: all shaders are there, the glass casings' among them. */
export function goTo(controls: Controls, { view, paint }: State, complete: Promise<unknown>): void {
  if (paint) controls.setPaint(paint);
  // Whoever has turned the camera meanwhile keeps it.
  const isFree = () => controls.director.current === HOME;
  if (!view || !isFree()) return;
  if (view === 'xray' || view === 'shift') {
    // The nearest thing to it where casings cannot turn to glass.
    if (!controls.app.seesInside) controls.director.show('engine');
    else void complete.then(() => { if (isFree()) controls.lookInside(view === 'shift'); });
    return;
  }
  const name = VIEW_OF[view];
  if (name === 'seat' || name === 'passenger') controls.sitDown(name);
  else controls.director.show(name);
}
