// The words beside the two gears while See inside shows a shift.
import type { App } from '../contracts';
import { PartId } from '../generated/abi';
import type { Controls } from '../interaction/controls';
import type { Told } from '../interaction/shift';
import { h, latch, reword } from './dom';
import { projector } from './project';

const OLD: Record<Told['old'], string> = { in: 'holds', leaves: 'lets go', out: 'free' };
const NEXT: Record<Told['next'], string> = { out: 'free', waits: 'gets ready', comes: 'takes hold', in: 'holds' };
/** Below each gear, metres. */
const UNDER = { old: [0, 0.124, -0.148], next: [0, 0.124, -0.348] } as const;

function gearWords(name: string, [x, y, z]: readonly [number, number, number]) {
  const state = h('span', {});
  const node = h('div', { class: 'gear' }, h('b', {}, name), state);
  return {
    node,
    say(text: string) {
      reword(state, text);
      node.classList.toggle('free', text === 'free');
    },
    // The gear itself turns, its casing does not.
    where: (project: ReturnType<typeof projector>) => project(PartId.GearboxCasing, [x, y, z]),
    place(across: number, down: number) { node.style.transform = `translate(${across.toFixed(1)}px, ${down.toFixed(1)}px)`; },
  };
}

export function createShift(app: App, controls: Controls): HTMLElement {
  const old = gearWords('2nd gear', UNDER.old);
  const next = gearWords('3rd gear', UNDER.next);
  const layer = h('div', { class: 'shift' }, old.node, next.node, h('p', { role: 'status' }, 'From 2nd to 3rd gear, 60 times slower than in the car'));
  layer.hidden = true;
  const show = latch((shown: boolean) => { layer.hidden = !shown; });
  app.onFrameReady((frame) => {
    const { told } = controls.shift;
    show(told !== null);
    if (!told) return;
    const project = projector(frame, [innerWidth, innerHeight]);
    const places = [old.where(project), next.where(project)];
    // On one line.
    const down = Math.max(...places.map(({ y }) => y));
    [old, next].forEach((words, i) => words.place(places[i].x, down));
    old.say(OLD[told.old]);
    next.say(NEXT[told.next]);
  });
  return layer;
}
