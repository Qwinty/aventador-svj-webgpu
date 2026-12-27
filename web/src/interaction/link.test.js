import { expect, test } from 'bun:test';
import { addressOf, askedBy, goTo, stateOf } from './link';
import { VIEWS } from './director';
import { PAINTS } from './keys';

const asked = (query) => askedBy(new URLSearchParams(query));
const HERE = { origin: 'https://car.example', pathname: '/' };
const NOTHING = { view: null, paint: null, winter: false };

test('every value of a link is understood', () => {
  for (const view of ['engine', 'shift', 'cockpit', 'xray', 'passenger', 'front34', 'front', 'side', 'rear34', 'rear', 'top', 'wheel']) expect(asked(`view=${view}`)).toEqual({ ...NOTHING, view });
  expect(['verde', 'viola', 'rosso', 'blu'].map((paint) => asked(`paint=${paint}`).paint)).toEqual(Object.keys(PAINTS));
  for (const winter of ['winter', 'winter=', 'winter=1']) expect(asked(winter).winter).toBe(true);
  expect(asked('view=cockpit&paint=viola&winter')).toEqual({ view: 'cockpit', paint: 'viola_pasifae', winter: true });
});

test('anything else is passed over', () => {
  for (const query of ['', 'view=', 'view=seat', 'view=toString', 'view=ENGINE', 'paint=pink', 'paint=verde_ermes', 'paint=__proto__', 'winter=0', 'winter=yes', 'harness=1&rest=off']) expect(asked(query)).toEqual(NOTHING);
});

test('an address holds names only, and nothing the page does by itself', () => {
  expect(addressOf(HERE, NOTHING)).toBe('https://car.example/');
  expect(addressOf(HERE, { view: 'front34', paint: 'verde_ermes', winter: false })).toBe('https://car.example/');
  expect(addressOf(HERE, { view: 'xray', paint: 'blu_nethuns', winter: true })).toBe('https://car.example/?view=xray&paint=blu&winter=1');
});

/** As much of the controls as a link touches. */
function controlsAt({ current = 'front34', seesInside = true, ...rest } = {}) {
  const did = [];
  return {
    did, inside: false, shift: { on: false }, winter: false, app: { seesInside, view: { paint: 'verde_ermes' } },
    director: { current, show: (name) => did.push(`show ${name}`) },
    sitDown: (side) => did.push(`sit ${side}`), setPaint: (paint) => did.push(`paint ${paint}`), lookInside: (shift) => did.push(shift ? 'shift' : 'inside'), ...rest,
  };
}

test('a copied state comes back as it was', () => {
  for (const current of Object.keys(VIEWS)) {
    for (const paint of Object.keys(PAINTS)) {
      const state = stateOf(controlsAt({ current, winter: true, app: { view: { paint } } }));
      const back = askedBy(new URL(addressOf(HERE, state)).searchParams);
      expect(back).toEqual({ view: current === 'front34' ? null : state.view, paint: paint === 'verde_ermes' ? null : paint, winter: true });
    }
  }
  expect(stateOf(controlsAt({ inside: true })).view).toBe('xray');
  expect(stateOf(controlsAt({ inside: true, shift: { on: true } })).view).toBe('shift');
  expect(stateOf(controlsAt({ current: null })).view).toBe(null);
});

test('it goes where the link says', async () => {
  const went = async (query, at) => {
    const controls = controlsAt(at);
    goTo(controls, asked(query), Promise.resolve());
    await Promise.resolve();
    return controls.did;
  };
  expect(await went('view=engine')).toEqual(['show engine']);
  expect(await went('view=cockpit&paint=viola')).toEqual(['paint viola_pasifae', 'sit seat']);
  expect(await went('view=xray')).toEqual(['inside']);
  expect(await went('view=shift')).toEqual(['shift']);
  // The small renderer has no glass casings: the nearest it has.
  for (const view of ['xray', 'shift']) expect(await went(`view=${view}`, { seesInside: false })).toEqual(['show engine']);
  // Somebody has turned the camera during the entrance.
  expect(await went('view=xray&paint=blu', { current: null })).toEqual(['paint blu_nethuns']);
});
