// How large the page is, in words. The build measures its own files (scripts/built-page.ts) and leaves the numbers in index.html.

/** Bytes after gzip. */
export interface Sizes {
  /** `svj_wasm.wasm` and `svj_audio.wasm`. */
  geometry: number;
  sound: number;
  /** All JavaScript, with the shaders in it. */
  code: number;
  fonts: number;
  /** The page itself, its styles and its icon. */
  rest: number;
  total: number;
}

/** Null on the development server, which builds no files. */
export function sizesHere(): Sizes | null {
  const text = document.getElementById('sizes')?.textContent;
  return text ? (JSON.parse(text) as Sizes) : null;
}

const [KB, MB] = [1000, 1e6];
/** 1941048: '1.94 MB', 512345: '512 KB', 34912: '34.9 KB'. */
export const inWords = (bytes: number): string =>
  (bytes >= MB ? `${(bytes / MB).toFixed(2)} MB` : bytes >= 100 * KB ? `${Math.round(bytes / KB)} KB` : `${(bytes / KB).toFixed(1)} KB`);
