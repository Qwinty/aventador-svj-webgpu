import { expect, test } from 'bun:test';
import { improve, Pace } from './improve';

test('better trees arrive in the order of the jobs, and a job that fails holds nothing up', async () => {
  const report = console.error;
  console.error = () => {};
  // The first job takes longest; the third fails.
  const worker = () => ({
    postMessage({ sets: [{ part }] }) {
      setTimeout(() => (part === 2 ? this.onerror({ message: 'broken' }) : this.onmessage({ data: [{ part }] })), part === 0 ? 30 : 1);
    },
    terminate() {},
  });
  const seen = [];
  await improve([0, 1, 2, 3].map((part) => [{ part, pieces: [] }]), {}, worker, ({ part }) => seen.push(part));
  console.error = report;
  expect(seen).toEqual([0, 1, 3]);
});

test('only a frame that is late by the usual pace stops the workers', () => {
  const pace = new Pace();
  for (let i = 0; i < 40; i++) pace.frame(16.7);
  expect(pace.late[0]).toBe(0);
  pace.frame(40);
  expect(pace.late[0]).toBe(1);
});
