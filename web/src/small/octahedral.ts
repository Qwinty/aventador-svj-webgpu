// Normals in 32 bits, as in the vertices of the big renderer.
/** Writes the normal, `scale` long, to `out` from `at` on. */
export function octDecode(bits: number, scale: number, out: Float32Array, at: number): void {
  const x = Math.max(-1, ((bits << 16) >> 16) / 32767);
  const y = Math.max(-1, (bits >> 16) / 32767);
  const z = 1 - Math.abs(x) - Math.abs(y);
  const t = Math.max(-z, 0);
  const nx = x + (x >= 0 ? -t : t);
  const ny = y + (y >= 0 ? -t : t);
  const s = scale / Math.hypot(nx, ny, z);
  out[at] = nx * s;
  out[at + 1] = ny * s;
  out[at + 2] = z * s;
}

export function octEncode(x: number, y: number, z: number): number {
  const s = Math.abs(x) + Math.abs(y) + Math.abs(z);
  const [u, v] = z >= 0 ? [x / s, y / s] : [(1 - Math.abs(y / s)) * (x >= 0 ? 1 : -1), (1 - Math.abs(x / s)) * (y >= 0 ? 1 : -1)];
  return ((Math.round(u * 32767) & 0xffff) | (Math.round(v * 32767) << 16)) >>> 0;
}
