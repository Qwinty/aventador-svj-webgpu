// What the page cannot do without. Part of the page itself, so it stays tiny: what a visitor is told then is fallback.ts, loaded only
// when it is needed.

/** `webgpu`: the browser has none. `card`: it has, but no graphics card it would use. `memory`: no memory that page and audio thread
 *  can share; an old browser, or a host that does not send the headers of docs/DEPLOY.md. */
export type Lack = 'webgpu' | 'card' | 'memory';

const SAYS: Record<Lack, string> = {
  webgpu: 'This browser has no WebGPU.',
  card: 'No WebGPU adapter found.',
  memory: 'No SharedArrayBuffer: the page is not cross-origin isolated (docs/DEPLOY.md).',
};

export class Lacking extends Error {
  constructor(readonly what: Lack) { super(SAYS[what]); }
}

/** What is known before anything is asked. */
export const lackOf = (page: { navigator: { gpu?: unknown }; crossOriginIsolated?: boolean; SharedArrayBuffer?: unknown }): Lack | null =>
  (!page.navigator.gpu ? 'webgpu' : !page.crossOriginIsolated || !page.SharedArrayBuffer ? 'memory' : null);
