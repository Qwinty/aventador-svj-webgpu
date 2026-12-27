// `bun test` in web/. The rules of the panel against the real engine model. Needs web/public/wasm (bun run wasm).
import { expect, test } from 'bun:test';
import { ControlField, SHARED_BYTES, SNAPSHOT_WORD } from '../generated/abi';
import { COMPRESSION_RATIO, EngineWatch, FIRING_ORDER, ROD_LENGTH, STROKE } from './engine';
import { BLOCK, createTape, STATE_WORDS, TapeReader, TapeWriter } from './tape';

const wasm = new WebAssembly.Module(await Bun.file(new URL('../../public/wasm/svj_audio.wasm', import.meta.url)).arrayBuffer());
const RATE = 48_000;

/** The engine, block by block, over the tape into the watch, as in the audio thread and on the page. */
function car(mode = 2) {
  const x = new WebAssembly.Instance(wasm).exports;
  const engine = x.svj_audio_new(RATE);
  const words = new Uint32Array(x.memory.buffer, x.svj_audio_control(engine), SHARED_BYTES / 8);
  const floats = new Float32Array(x.memory.buffer, x.svj_audio_control(engine), SHARED_BYTES / 8);
  const at = x.svj_audio_process(engine, 0);
  const state = new Uint32Array(x.memory.buffer, at, STATE_WORDS);
  const sound = [x.svj_audio_left(engine), x.svj_audio_right(engine)].map((side) => new Float32Array(x.memory.buffer, side, BLOCK));
  words[ControlField.drive_mode.at] = mode;
  floats[ControlField.master_volume.at] = 0.8;
  floats[ControlField.listener_pos.at + 2] = -5;
  const tape = createTape();
  const [writer, reader, watch] = [new TapeWriter(tape), new TapeReader(tape), new EngineWatch()];
  let pedal = 0;
  const self = {
    watch, reader,
    set: (name, value) => { (ControlField[name].t === 'f32' ? floats : words)[ControlField[name].at] = value; },
    bump: (name) => { words[ControlField[name].at]++; },
    press: (to) => { pedal = to; floats[ControlField.throttle.at] = to; },
    /** Calls `each` after every block. */
    run(seconds, each = () => {}) {
      for (let done = 0; done < seconds * RATE; done += BLOCK) {
        x.svj_audio_process(engine, BLOCK);
        writer.write(state, ...sound);
        while (reader.next()) watch.take(reader, pedal);
        each();
      }
    },
    rpm: () => reader.value('rpm'),
    started() {
      self.bump('start_stop_count');
      self.run(3.5);
      return self;
    },
  };
  return self;
}

test('the snapshot of the tape is the one of the abi', () => {
  expect(SNAPSHOT_WORD + STATE_WORDS).toBeLessThanOrEqual(SHARED_BYTES / 4);
});

test('the crank strip has the firing order and the geometry of svj-core', async () => {
  const crank = await Bun.file(new URL('../../../crates/svj-core/src/crank.rs', import.meta.url)).text();
  expect(FIRING_ORDER).toEqual(JSON.parse(crank.match(/FIRING_ORDER: \[u8; 12\] = (\[.*\]);/)[1]));
  const constant = (name) => Number(crank.match(new RegExp(`const ${name}: f32 = ([\\d.]+);`))[1]);
  expect([COMPRESSION_RATIO, ROD_LENGTH, STROKE]).toEqual(['COMPRESSION_RATIO', 'ROD_LENGTH', 'STROKE'].map(constant));
});

test('every cylinder burns at idle and at full load, none with the engine coasting or off', () => {
  const c = car().started();
  const share = (seconds) => {
    let [sum, blocks] = [0, 0];
    c.run(seconds, () => { sum += c.watch.burning; blocks++; });
    return sum / blocks / 12;
  };
  expect(share(1)).toBeGreaterThan(0.99);
  c.press(1);
  c.run(0.3);
  expect(share(0.2)).toBeGreaterThan(0.97);
  c.press(0);
  c.run(0.2);
  // Some charges burn late then: they are the pops.
  expect(share(0.3)).toBeLessThan(0.3);
  c.bump('start_stop_count');
  c.run(4);
  expect(c.watch.burning).toBe(0);
});

for (const [mode, name] of ['STRADA', 'SPORT', 'CORSA'].entries()) {
  test(`${name}: the lamp of the limiter is on while it holds the revs, and off before and after`, () => {
    const c = car(mode).started();
    let [lit, top] = [0, 0];
    const watch = () => { lit += Number(c.watch.limiter); top = Math.max(top, c.rpm()); };
    c.run(1, watch);
    // A pull up to the red line, and off the pedal.
    c.press(1);
    for (let i = 0; i < 600 && c.rpm() < 8500; i++) c.run(0.0026, watch);
    c.press(0);
    c.run(1.5, watch);
    expect(top).toBeGreaterThan(8500);
    expect(lit).toBe(0);
    c.press(1);
    c.run(1);
    let [blocks, cuts] = [0, 0];
    lit = 0;
    let was = false;
    c.run(2, () => {
      watch();
      blocks++;
      cuts += Number(c.watch.cut && !was);
      was = c.watch.cut;
    });
    expect(lit / blocks).toBeGreaterThan(0.95);
    // docs/areas/sound.md: 7.3 cuts a second, fewer with a deep fall among them.
    expect(cuts).toBeGreaterThan(7);
    c.press(0);
    c.run(0.02);
    lit = 0;
    c.run(1, watch);
    expect(lit).toBe(0);
  });

  test(`${name}: no shift lights it`, () => {
    const c = car(mode).started();
    let lit = 0;
    const watch = () => { lit += Number(c.watch.limiter); };
    c.bump('shift_up_count');
    c.run(0.5, watch);
    c.press(1);
    for (const gear of [2, 3]) {
      for (let i = 0; i < 2000 && c.rpm() < 8450; i++) c.run(0.0026, watch);
      c.bump('shift_up_count');
      c.run(0.4, watch);
      expect(c.reader.gear).toBe(gear);
    }
    // The gearbox refuses what would over-rev.
    c.press(0);
    c.set('brake', 1);
    for (let i = 0; i < 2000 && c.rpm() > 5000; i++) c.run(0.0026, watch);
    c.set('brake', 0);
    c.press(0.4);
    c.bump('shift_down_count');
    c.run(0.4, watch);
    expect(c.reader.gear).toBe(2);
    expect(lit).toBe(0);
  });
}

test('a page that was away reads on with what is left on the tape', () => {
  const tape = createTape();
  const [writer, reader] = [new TapeWriter(tape), new TapeReader(tape)];
  const state = new Uint32Array(STATE_WORDS);
  for (let i = 0; i < 1000; i++) writer.write(state, new Float32Array(BLOCK).fill(i));
  let [records, last] = [0, -1];
  while (reader.next()) {
    if (last >= 0) expect(reader.sample(0)).toBe(last + 1);
    last = reader.sample(BLOCK - 1);
    records++;
  }
  expect(last).toBe(999);
  expect(records).toBeGreaterThan(100);
});
