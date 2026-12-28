import { expect, test } from 'bun:test';
import { compileInTurns } from './turns';

test('compiles at most so many pipelines at once, the longest first, and passes results and errors on', async () => {
  const started = [];
  let running = 0;
  let most = 0;
  const create = async ({ label }) => {
    started.push(label);
    most = Math.max(most, ++running);
    await Bun.sleep(2);
    running--;
    if (label === 'broken') throw new Error('broken');
    return `made ${label}`;
  };
  const device = { createComputePipelineAsync: create, createRenderPipelineAsync: create };
  compileInTurns(device, undefined, 2);
  const results = await Promise.allSettled([
    device.createComputePipelineAsync({ label: 'a' }), device.createRenderPipelineAsync({ label: 'broken' }),
    device.createComputePipelineAsync({ label: 'b' }), device.createComputePipelineAsync({ label: 'shade' }),
  ]);
  expect(started).toEqual(['shade', 'a', 'broken', 'b']);
  expect(most).toBe(2);
  expect(results.map((r) => r.value ?? r.reason.message)).toEqual(['made a', 'broken', 'made b', 'made shade']);
});
