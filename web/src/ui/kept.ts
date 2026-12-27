// The finished drawing of an earlier visit: only the last one, for one size of the window. Workers only.
import type { Kept } from './sketch';

const STORE = 'svj-drawing';

export async function recall(name: string, pixels: number): Promise<Kept | null> {
  try {
    const found = await (await caches.open(STORE)).match(name);
    if (!found) return null;
    const bytes = await new Response(found.body!.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
    if (bytes.byteLength !== pixels * 3) return null;
    return { at: new Uint16Array(bytes, 0, pixels), ink: new Uint8Array(bytes, pixels * 2, pixels) };
  } catch { return null; }
}

export async function keep(name: string, { at, ink }: Kept): Promise<void> {
  try {
    const packed = await new Response(new Blob([at, ink]).stream().pipeThrough(new CompressionStream('gzip'))).blob();
    await caches.delete(STORE);
    await (await caches.open(STORE)).put(name, new Response(packed));
  } catch { /* then the next visit goes without */ }
}
