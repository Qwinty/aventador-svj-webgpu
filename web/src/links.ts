// Every address outside the page, and the page's own.

/** Where the page is published: `https://...`, no slash at the end. The build writes it into the share data of index.html, for social
 *  networks only take whole addresses, and warns if it is empty. This is the one place to change it. */
export const SITE: string = 'https://lambo.qwinty.my';

export const LINKS = {
  x: 'https://x.com/QwintyM',
  website: 'https://qwinty.my',
  source: 'https://github.com/Qwinty/aventador-svj-webgpu',
  skill: 'https://github.com/Qwinty/rea-car',
} as const;

/** Word for word as in README.md. */
export const NOT_OFFICIAL = 'Fan project, not affiliated with Lamborghini.';

/** For social networks and for browsers without WebGPU (tools/share_picture.py). The running page never asks for it. */
export const SHARE_PICTURE = '/og-preview.jpg';
