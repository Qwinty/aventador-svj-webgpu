import { afterAll, expect, test } from 'bun:test';
import { PartId, XRAY_ROLE } from '../generated/abi';
import { noteTree, belowOf, readBelow } from './below';
import { treeSets, XRAY_ONLY } from './join';
import { portions } from './pack';
import { group, random, tree } from './trees.fixture';
import { Trees } from './trees';
import { TRIANGLE_WORDS, WIDE_NODE_WORDS } from './wide';

const usage = globalThis.GPUBufferUsage;
const mode = globalThis.GPUMapMode;
Object.assign(globalThis, { GPUBufferUsage: { STORAGE: 1, UNIFORM: 2, COPY_SRC: 4, MAP_READ: 8 }, GPUMapMode: { READ: 1 } });
afterAll(() => { Object.assign(globalThis, { GPUBufferUsage: usage, GPUMapMode: mode }); });

/** Up to `most` turns of the page: timers are too coarse. */
const turns = async (most) => { for (let n = Math.ceil(random() * most); n > 0; n--) await new Promise((resolve) => { setImmediate(resolve); }); };

/** A graphics card that is only memory. Whoever uses a buffer that was given back hears of it. */
function card() {
  const alive = new Set();
  const bytes = (buffer) => {
    if (!alive.has(buffer)) throw new Error(`${buffer.label} was given back`);
    return new Uint8Array(buffer.data);
  };
  const buffer = (label, size) => {
    const made = {
      label, size, data: new ArrayBuffer(size), usedBy: null,
      mapAsync: async () => { await turns(4); if (!alive.has(made)) throw new Error('given back while it was mapped'); },
      getMappedRange: (from, length) => made.data.slice(from, from + length),
      unmap() {},
    };
    alive.add(made);
    return made;
  };
  const copy = (from, at, to, there, size) => bytes(to).set(bytes(from).subarray(at, at + size), there);
  const release = (...given) => { for (const one of given) alive.delete(one); };
  const queue = {
    writeBuffer: (to, at, data) => bytes(to).set(new Uint8Array(data.buffer, data.byteOffset, data.byteLength), at),
    submit() {},
  };
  /** `fill_triangles.wgsl`, as far as it tells which triangle lies where. */
  const pass = {
    setPipeline() {}, end() {},
    setBindGroup(_, bound) { this.bound = bound; },
    dispatchWorkgroups() {
      const [size, vertices, indices, ids, triangles] = this.bound;
      for (const read of [vertices, indices]) bytes(read);
      const [at, count] = new Uint32Array(bytes(size).buffer);
      for (let i = 0; i < count; i++) new Uint32Array(bytes(triangles).buffer)[(at + i) * TRIANGLE_WORDS] = 1 + new Uint32Array(bytes(ids).buffer)[i];
    },
  };
  return {
    alive, buffer, release,
    device: { limits: { maxBufferSize: 2 ** 31, maxStorageBufferBindingSize: 2 ** 31 }, queue, createCommandEncoder: () => ({ copyBufferToBuffer: copy, beginComputePass: () => pass, finish() {} }) },
    bind: (_label, _layout, resources) => resources,
    longer(label, old, more) {
      const made = buffer(label, old.size + more);
      copy(old, 0, made, 0, old.size);
      release(old);
      return made;
    },
  };
}

/** What rays find below every tree: the triangles in the order they lie in, and the note of each node on the way. */
function found(trees, [nodes, triangles]) {
  const words = new Uint32Array(nodes.data);
  const bytes = new Uint8Array(nodes.data);
  const records = new Uint32Array(triangles.data);
  return Object.fromEntries(trees.list.map(({ part, root, triangles }) => {
    const met = [];
    const visit = (node) => {
      const at = node * WIDE_NODE_WORDS;
      met.push(`below ${readBelow(words, at)}`);
      let inner = 0;
      for (let s = 0; s < 8; s++) {
        const kind = bytes[at * 4 + 24 + s];
        if (kind === 0) continue;
        if (bytes[at * 4 + 15] & (1 << s)) visit((words[at + 4] & 0x3fffff) + inner++);
        else met.push(records[((words[at + 5] & 0xffffff) + (kind & 31)) * TRIANGLE_WORDS]);
      }
    };
    visit(root);
    return [triangles === 3 ? `${part} early` : part, met];
  }));
}

/** A finished tree for a set, its triangles in another order than they were, some of them twice. */
function better(set, first) {
  const width = Math.min(8, set.triangles);
  const { words } = tree(0, 0, width, [0, 0, 0]);
  for (let at = WIDE_NODE_WORDS; at < words.length; at += WIDE_NODE_WORDS) words[at + 4] = 0;
  noteTree(words, () => belowOf(set.part));
  return { part: set.part, triangles: set.triangles, nodes: words, order: Uint32Array.from({ length: width }, (_, i) => first + ((i * 7) % set.triangles)) };
}

const parts = [[[PartId.ShellStatic, 8], [PartId.DoorL, 5], [PartId.GlazingStatic, 7]], [[PartId.EngineBayTrim, 6], [PartId.InteriorStatic, 8], [PartId.DoorR, 4], [PartId.Crankshaft, 3]]];
/** The crankshaft is in both, as some parts are: it has two trees then. */
const later = [[PartId.Crankshaft, 6], [PartId.Piston, 4]];

/** One visit. What happens at which frame is up to `at`; the picture has to be right in every one. */
async function visit(at) {
  const gpu = card();
  const groups = parts.map((p) => group(p).upload);
  const inside = group(later).upload;
  const sets = treeSets(groups);
  const improves = ({ part }) => part !== at.keeps && XRAY_ROLE[part] !== XRAY_ONLY;
  const count = groups.reduce((n, g) => n + g.order.length, 0);
  let [vertices, indices] = [gpu.buffer('vertices', 16), gpu.buffer('indices', 16)];
  const trees = new Trees(gpu, { getBindGroupLayout: () => null }, { groups, better: [], mayImprove: improves }, vertices, indices, gpu.buffer('roles', 16));
  await trees.upload(async () => {});
  let bound;
  const rebind = () => { bound = [trees.nodes, trees.triangles]; };
  rebind();
  const before = { nodes: trees.nodes.size, triangles: trees.triangles.size };
  const improved = sets.filter(improves).map((s, i) => better(s, i * 100));
  let expected = found(trees, bound);
  let most = 0;
  const look = () => {
    for (const buffer of bound) expect(gpu.alive.has(buffer)).toBe(true);
    const now = found(trees, bound);
    // A better tree comes all at once, and no other changes with it.
    for (const [part, met] of Object.entries(now)) {
      const mine = expected[part] ?? met;
      if (met.join() !== mine.join()) expect(met.filter(Number)).toEqual([...improved.find((t) => t.part === Number(part)).order].map((id) => id + 1).sort((p, q) => met.indexOf(p) - met.indexOf(q)));
    }
    expected = now;
    most = Math.max(most, [...gpu.alive].reduce((n, b) => n + b.size, 0));
  };
  const frame = async () => {
    if (trees.advance()) rebind();
    look();
    await turns(1);
  };
  const extend = async () => {
    // As in `Scene.extend`: the old corners go before the trees come.
    const old = [vertices, indices];
    [vertices, indices] = [gpu.buffer('vertices', 32), gpu.buffer('indices', 32)];
    trees.readFrom(vertices, indices);
    gpu.release(...old);
    await turns(6);
    const meet = await trees.extend(inside, count, () => { rebind(); look(); }, () => turns(6));
    meet();
  };
  let coming;
  let i = 0;
  for (; i < 200 && (i <= Math.max(at.improve, at.settle, at.extend ?? 0) || trees.improving); i++) {
    if (i === at.extend) coming = extend();
    if (i === at.improve) improved.forEach((t) => trees.improve(t));
    if (i === at.settle) trees.settle(0);
    await frame();
  }
  await coming;
  while (trees.improving && i++ < 400) await frame();
  expect(i).toBeLessThan(400);
  look();
  return { gpu, trees, before, met: found(trees, bound), improved };
}

test('after the last better tree the room for them is gone, and every ray finds what it found', async () => {
  const { gpu, trees, before, met, improved } = await visit({ improve: 1, settle: 2 });
  for (const t of improved) expect(met[t.part].filter(Number).sort()).toEqual([...t.order].map((id) => id + 1).sort());
  // And the crankshaft: a root with three children.
  expect(trees.nodes.size).toBe(improved.reduce((n, t) => n + t.nodes.byteLength, 4 * WIDE_NODE_WORDS * 4));
  expect(trees.triangles.size).toBe(improved.reduce((n, t) => n + t.order.length, 3) * TRIANGLE_WORDS * 4);
  expect(trees.nodes.size).toBeLessThan(before.nodes);
  expect(trees.triangles.size).toBeLessThan(before.triangles);
  // Nothing of the old ones and nothing of the way there is left.
  expect([...gpu.alive].map((b) => b.label).sort()).toEqual(['blas', 'blas fill', 'blas ids', 'blas triangles', 'indices', 'roles', 'vertices']);
});

test('a tree that keeps its first form moves with the nodes that join it', async () => {
  // Shell, glass, trim and cabin: several parts under upper nodes.
  const { trees, met } = await visit({ improve: 1, settle: 2, keeps: PartId.ShellStatic });
  expect(new Set(met[PartId.ShellStatic].filter(Number)).size).toBe(29);
  expect(trees.list.find((t) => t.part === PartId.ShellStatic).root).toBeGreaterThan(0);
});

test('what shows only inside may come before, during and after all of it', async () => {
  for (let extend = 0; extend < 24; extend++) {
    const { met, trees, gpu } = await visit({ improve: 1 + (extend % 3), settle: 4, extend });
    const inside = [...later].map(([part]) => part);
    for (const part of inside) expect(met[part].filter(Number).length).toBe(later.find(([p]) => p === part)[1]);
    expect(met[`${PartId.Crankshaft} early`].filter(Number).length).toBe(3);
    expect(trees.improving).toBe(false);
    expect([...gpu.alive].filter((b) => b.label.startsWith('blas')).length).toBe(4);
  }
});

test('a visit without room for better trees keeps its buffers', () => {
  const gpu = card();
  const groups = parts.map((p) => group(p).upload);
  const trees = new Trees(gpu, { getBindGroupLayout: () => null }, { groups, better: [], mayImprove: () => false }, gpu.buffer('vertices', 16), gpu.buffer('indices', 16), gpu.buffer('roles', 16));
  const { nodes, triangles } = trees;
  trees.settle(0);
  expect(trees.improving).toBe(false);
  expect(trees.advance()).toBe(false);
  expect([trees.nodes, trees.triangles]).toEqual([nodes, triangles]);
});

test('portions cover every block once, however it is cut', () => {
  const blocks = [[0, 7, 100], [1, 0, 0], [2, 1, 5], [3, 12, 40]].map(([of, size, at]) => ({ of, from: { at, size }, to: { at: at * 2, size } }));
  const cut = portions(blocks, 5);
  expect(cut.map((slices) => slices.reduce((n, s) => n + s.size, 0))).toEqual([5, 5, 5, 5]);
  const seen = cut.flat().flatMap(({ of, from, to, size }) => Array.from({ length: size }, (_, i) => `${of} ${from + i} ${to + i}`));
  expect(seen).toEqual(blocks.flatMap(({ of, from, to }) => Array.from({ length: from.size }, (_, i) => `${of} ${from.at + i} ${to.at + i}`)));
});
