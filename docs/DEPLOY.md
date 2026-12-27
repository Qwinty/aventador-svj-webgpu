# Publishing the page

The page is static: everything in `web/dist` after `python tools/remote_check.py` (not in this copy) (or `cd web && bun run build`, once `web/public/wasm/` is filled). No server code, no keys, nothing loaded from elsewhere.

## What the host must send
| For | Header | Without it |
|---|---|---|
| every file | `Cross-Origin-Opener-Policy: same-origin` | nothing runs: page and sound share a `SharedArrayBuffer`, which browsers give only to an isolated page. The visitor sees the card "This car needs WebGPU" with "Reload the page" |
| every file | `Cross-Origin-Embedder-Policy: require-corp` | the same |
| `*.wasm` | `Content-Type: application/wasm` | the car is not built (`compileStreaming` refuses any other type) |
| `/assets/*` | `Cache-Control: public, max-age=31536000, immutable` | works, but loads again; the names change with the contents |
| everything else | `Cache-Control: public, max-age=0, must-revalidate` | an old `index.html` or wasm may meet new scripts |

- HTTPS, or WebGPU and the shared memory are missing (`localhost` is allowed).
- **At the root of a domain**, not in a folder: the page asks for `/wasm/...` and `/og-preview.jpg`.
- Compressed (gzip, Brotli or Zstandard), wasm too: 1.45 MB instead of 3.94 MB.

**Cloudflare** (planned): `web/public/_headers` says all of this; the build copies it to `web/dist/_headers` and stops without it. Cloudflare reads it and does not serve it, knows the type of wasm and compresses it. Two rules that give one path the same header are joined, so none may repeat `Cache-Control` (a test looks). It does not reach answers made by Worker code. If the domain has a "Browser Cache TTL", set it to respect the headers. `web/public/404.html` makes Pages answer a missing file with 404; without it it sends `index.html` with 200, which browsers would keep for a year under `/assets/`.

## The address
One constant: `SITE` in `web/src/links.ts`, now `https://lambo.qwinty.my`, with no slash at the end. The build writes it into `og:url`, `og:image` and `twitter:image`, for social networks take whole addresses only. After changing it: build again. If it is empty, the build warns. All links of the page and the line "Fan project ..." are in the same file.

`web/public/og-preview.jpg` (1200x630, at most 250 KB) is made by `python tools/share_picture.py` (not in this copy) from the path-traced front 3/4. Only social networks and the page without WebGPU load it.

## After publishing, look
1. `curl -sI https://ADDRESS/`, the same for `/wasm/svj_wasm.wasm`, one file of `/assets/` and `/og-preview.jpg`: the headers of the table, each once.
2. In the browser's console: `crossOriginIsolated` is `true`; the car appears, Start gives sound.
3. A link with a state: `/?view=shift`, `/?view=cockpit&paint=viola`, `/?winter=1`.
4. The address in a post's preview: large picture, title, text. Networks keep the first answer for days, so check before the first post.
5. The page inside an app (X, Telegram) on a phone.

Checked here with the rules of `_headers` as Cloudflare would apply them: picture, links and isolation, in Chromium, Firefox and WebKit. Not tried: a real Cloudflare address.
