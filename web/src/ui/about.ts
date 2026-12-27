// The card "About": what this is, what it is made of, who made it. Every number in it is counted: the sizes by the build from its own
// files, the triangles on the graphics card of this visit.
import type { App } from '../contracts';
import type { Controls } from '../interaction/controls';
import { addressOf, stateOf } from '../interaction/link';
import { LINKS, NOT_OFFICIAL } from '../links';
import { createCopy } from './copy';
import { h, latch, s } from './dom';
import { inWords, sizesHere } from './sizes';

/** The finished car has 4,836. */
const PARTS = 'Over 4,800 in the whole car';

const million = new Intl.NumberFormat('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
/** 6640123: '6.64 million'. */
export const triangles = (count: number): string => `${million.format(count / 1e6)} million`;

/** What draws the car at this moment. */
export const rendererWords = (isBig: boolean, isTraced: boolean): string =>
  (isBig ? `Desktop WebGPU${isTraced ? ' + progressive path tracer' : ', real time'}` : 'Small / mobile WebGPU');

const outside = (href: string, words: string) => h('a', { href, target: '_blank', rel: 'noopener noreferrer' }, words, h('span', { class: 'unseen' }, ', opens in a new tab'));

/** The mark that opens it: an i in a ring, as quiet as the snowflake it may stand beside. */
export const createAboutMark = (): HTMLButtonElement => h('button', { type: 'button', class: 'about', 'aria-label': 'About', title: 'About', 'aria-expanded': 'false', 'aria-controls': 'panel-about' },
  s('svg', { viewBox: '0 0 28 28', 'aria-hidden': 'true' }, s('circle', { cx: '14', cy: '14', r: '7.5' }), s('path', { d: 'M14 13V17.6M14 10.4V10.5' })));

export function createAbout(app: App, controls: Controls): { body: Node[]; sync(): void } {
  const close = h('button', { type: 'button', class: 'card-close', 'aria-label': 'Close' }, '×');
  close.onclick = () => controls.togglePanel('about');

  const [car, inside, renderer] = [h('dd', {}), h('dd', {}), h('dd', {})];
  const row = (name: string, value: Node | string) => [h('dt', {}, name), value instanceof Node ? value : h('dd', {}, value)];
  const sizes = sizesHere();
  const size = (name: string, bytes: number, note = '') => h('li', {}, h('span', {}, name, ...(note ? [h('small', {}, note)] : [])), h('span', {}, inWords(bytes)));

  const [tellCar, tellInside, tellRenderer] = [car, inside, renderer].map((node) => latch((text: string) => { node.textContent = text; }));
  return {
    body: [
      close,
      h('h2', {}, 'A car made of code'),
      h('p', {}, 'A zero-asset Lamborghini Aventador SVJ. Rust compiled to WebAssembly computes the car and its V12 in your browser, WebGPU draws it, and an AudioWorklet plays the engine.'),
      h('p', {}, 'Built step by step with AI agents, mostly Claude Opus 5.6.'),
      // Before the numbers: on a phone the card scrolls.
      h('p', { class: 'links' }, outside(LINKS.x, '@QwintyM on X'), outside(LINKS.website, 'qwinty.my'), outside(LINKS.source, 'Source code'), outside(LINKS.skill, 'Workflow skill')),
      createCopy('Copy link', () => addressOf(location, stateOf(controls))),
      h('h3', {}, 'Under the hood'),
      h('dl', { class: 'hood' },
        ...row('Triangles', car),
        ...(app.seesInside ? row('Engine inside', inside) : []),
        ...row('Parts', PARTS),
        ...row('Renderer', renderer),
        ...row('Downloaded assets', 'No meshes, textures, HDRIs or sound samples'),
        ...(sizes ? row('Whole page', `${inWords(sizes.total)}, all files, gzip`) : [])),
      ...(sizes ? [h('ul', { class: 'sizes' },
        size('svj_wasm.wasm', sizes.geometry, 'builds the car'),
        size('svj_audio.wasm', sizes.sound, 'runs and voices the V12'),
        size('JavaScript and shaders', sizes.code),
        size('Fonts', sizes.fonts, 'the only files that are not computed'),
        size('Page, styles, icon', sizes.rest))] : []),
      h('p', { class: 'fan' }, NOT_OFFICIAL),
    ],
    sync() {
      const { triangles: count } = app;
      tellCar(`${triangles(count.car)}, computed here`);
      tellInside(count.inside === null ? 'Computed once you turn on See inside' : `${triangles(count.inside)} more`);
      tellRenderer(rendererWords(app.seesInside, app.picture?.stills === true));
    },
  };
}
