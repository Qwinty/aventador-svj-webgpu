// Every module is joined from the same shared pieces and uses a small part of them. Chrome's graphics process reads the whole
// text on the thread that also brings pictures to the screen, so what no entry point can reach is left out here. Compiled code
// stays the same: the compiler drops it too, only later.

/** One declaration at the top level, with its attributes. */
interface Declaration { text: string; name: string; uses: string[]; root: boolean }

const WORD = /[A-Za-z_]\w*/g;
const NAMED = /\b(?:fn|struct|alias|const|override|var(?:<[^>]*>)?)\s+([A-Za-z_]\w*)/;
/** Needed by themselves: entry points, what a pipeline sets by its name, and all that has no name. */
const ROOT = /@(?:compute|vertex|fragment)\b|^\s*(?:@id\([^)]*\)\s*)?override\b/;

function declarations(code: string): Declaration[] {
  const plain = code.replace(/\/\/.*$|\/\*[^]*?\*\//gm, '');
  const all: Declaration[] = [];
  let [from, depth] = [0, 0];
  for (let i = 0; i < plain.length; i++) {
    const c = plain[i];
    if (c === '{' || c === '(' || c === '[') depth++;
    else if (c === '}' || c === ')' || c === ']') depth--;
    if (depth > 0 || (c !== ';' && c !== '}')) continue;
    const text = plain.slice(from, i + 1).trim();
    from = i + 1;
    if (text === ';') continue;
    const name = NAMED.exec(text)?.[1] ?? '';
    all.push({ text, name, uses: text.match(WORD) ?? [], root: name === '' || ROOT.test(text) });
  }
  return all;
}

/** Of the shared pieces, which many modules begin with. */
const read = new Map<string, Declaration[]>();

/** Of a WGSL module joined from `pieces`: the declarations that its entry points need, in their order. */
export function reachable(pieces: readonly string[]): string {
  const all = pieces.flatMap((piece) => {
    let found = read.get(piece);
    if (!found) read.set(piece, found = declarations(piece));
    return found;
  });
  const named = new Map(all.map((d) => [d.name, d]));
  const kept = new Set<Declaration>();
  const open = all.filter((d) => d.root);
  for (let d = open.pop(); d; d = open.pop()) {
    if (kept.has(d)) continue;
    kept.add(d);
    for (const word of d.uses) {
      const other = named.get(word);
      if (other && !kept.has(other)) open.push(other);
    }
  }
  return all.filter((d) => kept.has(d)).map((d) => d.text).join('\n');
}
