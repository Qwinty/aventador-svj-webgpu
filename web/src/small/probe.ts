// How fast a graphics card is, asked of the card and not of its name: a little of what the big renderer does most, rays that walk
// through a large buffer and reckon at every step. Loaded only on a first visit, or with another card.

const STEPS = 48;
const WALKERS = 256 * 256;
const WORDS = 1 << 21;
const CODE = `
@group(0) @binding(0) var<storage, read> field: array<vec4f>;
@group(0) @binding(1) var<storage, read_write> ends: array<f32>;
@compute @workgroup_size(64) fn walk(@builtin(global_invocation_id) id: vec3u) {
  var at = id.x * 2654435761u;
  var p = vec3f(f32(id.x & 255u), f32(id.x >> 8u), 1.0) / 256.0;
  for (var i = 0u; i < ${STEPS}u; i++) {
    let a = field[at % ${WORDS / 4}u];
    let b = field[(at + 1u) % ${WORDS / 4}u];
    let n = normalize(a.xyz + p + 0.01);
    p = fract(reflect(p, n) * (1.0 + b.xyz) + sqrt(abs(b.w * dot(n, p))));
    at = at * 747796405u + 2891336453u + bitcast<u32>(p.x);
  }
  ends[id.x] = p.x + p.y + p.z;
}`;
/** So long a card that idles may take to wake up: until then its best round counts, not its first. */
const LONGEST_MS = 450;
const FEWEST = 3;
/** Whoever is as fast as this is fast enough (`isTooSlow` in picture/auto.ts), awake or not. */
const SURELY_MS = 2;
/** Rounds under way at once: a card that waits for the page between two rounds goes back to sleep. */
const AHEAD = 3;

/** Milliseconds of the best round, by the card's own clock if it has one. */
export async function probe(card: GPUAdapter): Promise<number> {
  const timed = card.features.has('timestamp-query');
  const device = await card.requestDevice({ requiredFeatures: timed ? ['timestamp-query'] : [] });
  try {
    const { STORAGE, COPY_DST, COPY_SRC, QUERY_RESOLVE, MAP_READ } = GPUBufferUsage;
    const field = device.createBuffer({ size: WORDS * 4, usage: STORAGE | COPY_DST });
    device.queue.writeBuffer(field, 0, Float32Array.from({ length: WORDS }, (_, i) => (i * 0.61803399) % 1));
    const ends = device.createBuffer({ size: WALKERS * 4, usage: STORAGE });
    const module = device.createShaderModule({ code: CODE });
    const pipeline = await device.createComputePipelineAsync({ layout: 'auto', compute: { module } });
    const entries = [field, ends].map((buffer, binding) => ({ binding, resource: { buffer } }));
    const group = device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries });
    let best = Infinity;
    const start = performance.now();
    const round = async (): Promise<void> => {
      const querySet = timed ? device.createQuerySet({ type: 'timestamp', count: 2 }) : null;
      const resolved = device.createBuffer({ size: 16, usage: QUERY_RESOLVE | COPY_SRC });
      const read = device.createBuffer({ size: 16, usage: COPY_DST | MAP_READ });
      for (let n = 0; n < FEWEST || (best > SURELY_MS && performance.now() - start < LONGEST_MS); n++) {
        const encoder = device.createCommandEncoder();
        const pass = encoder.beginComputePass(querySet ? { timestampWrites: { querySet, beginningOfPassWriteIndex: 0, endOfPassWriteIndex: 1 } } : {});
        pass.setPipeline(pipeline);
        pass.setBindGroup(0, group);
        pass.dispatchWorkgroups(WALKERS / 64);
        pass.end();
        if (querySet) {
          encoder.resolveQuerySet(querySet, 0, 2, resolved, 0);
          encoder.copyBufferToBuffer(resolved, 0, read, 0, 16);
        }
        const sent = performance.now();
        device.queue.submit([encoder.finish()]);
        let ms: number;
        if (querySet) {
          await read.mapAsync(GPUMapMode.READ);
          const [from, to] = new BigUint64Array(read.getMappedRange());
          ms = Number(to - from) / 1e6;
          read.unmap();
        } else {
          await device.queue.onSubmittedWorkDone();
          ms = performance.now() - sent;
        }
        // A clock that was set back tells nothing.
        if (ms > 0) best = Math.min(best, ms);
      }
    };
    await Promise.all(Array.from({ length: timed ? AHEAD : 1 }, round));
    return best;
  } finally { device.destroy(); }
}
