// The page shows the English lines of docs/INSPECT_FACTS.md word for word.
import { expect, test } from 'bun:test';
import { FACTS } from './facts';

test('facts match the document', async () => {
  const doc = await Bun.file(new URL('../../../docs/INSPECT_FACTS.md', import.meta.url)).text();
  const written = [...doc.matchAll(/^\d\. \*\*`(\w+)` — (.+)\*\*\r?\n\s+- \*RU:\* .+?\r?\n\s+- \*EN:\* (.+?)\r?$/gm)].map(([, key, title, text]) => [key, title, text]);
  expect(written.length).toBe(7);
  const shown = Object.entries(FACTS).map(([key, f]) => [key, f.figure ? `${f.title} (${f.figure})` : f.title, f.text]);
  expect(shown.sort()).toEqual(written.sort());
});
