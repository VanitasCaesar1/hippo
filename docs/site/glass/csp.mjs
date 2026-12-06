// Writes the landing page's Content-Security-Policy: script-src 'self' for
// glass.js, and style-src 'self' plus the sha256 of each <style> block the
// Liquid Glass components emit, so the page allows those blocks and no other
// inline CSS. Run by `npm run build` after vite build:
//
//   cd docs/site/glass && npm ci && npm run build
//
// It renders every island on the server (src/styles.tsx), takes the text of
// each <style> as the browser will insert it, and rewrites the CSP <meta> in
// ../landing.html. UI SDK's own styles need no hash: the page's empty
// <meta property="csp-nonce"> makes it adopt them as constructed stylesheets.
import react from '@vitejs/plugin-react'
import { createHash } from 'node:crypto'
import { readFileSync, rmSync, writeFileSync } from 'node:fs'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { build } from 'vite'

const here = (p) => fileURLToPath(new URL(p, import.meta.url))
const out = here('./.ssr')
const recorder = here('./src/jsx-record.js')

await build({
  configFile: false,
  logLevel: 'warn',
  plugins: [
    react(),
    {
      name: 'record-style-blocks',
      enforce: 'pre',
      resolveId: (source, importer) => (source === 'react/jsx-runtime' && !importer?.endsWith('jsx-record.js') ? recorder : null),
    },
  ],
  resolve: { alias: { '@': here('./src') } },
  ssr: { noExternal: true },
  build: { ssr: here('./src/styles.tsx'), outDir: out, emptyOutDir: true, rollupOptions: { output: { entryFileNames: 'styles.mjs' } } },
})
const { render } = await import(pathToFileURL(`${out}/styles.mjs`).href)
const blocks = render()
rmSync(out, { recursive: true, force: true })
if (blocks.length === 0) throw new Error('csp.mjs: the islands created no <style> block; is react/jsx-runtime still recorded?')
const hashes = [...new Set(blocks.map((b) => `'sha256-${createHash('sha256').update(b, 'utf8').digest('base64')}'`))].sort()

const csp = `default-src 'none'; script-src 'self'; style-src 'self' ${hashes.join(' ')}; img-src 'self' data:`
const page = here('../landing.html')
const before = readFileSync(page, 'utf8')
const meta = /<meta http-equiv="Content-Security-Policy" content="[^"]*">/
if (!meta.test(before)) throw new Error('csp.mjs: no Content-Security-Policy <meta> in landing.html')
writeFileSync(page, before.replace(meta, `<meta http-equiv="Content-Security-Policy" content="${csp}">`))
console.log(`csp.mjs: ${blocks.length} <style> blocks, written to landing.html`)
