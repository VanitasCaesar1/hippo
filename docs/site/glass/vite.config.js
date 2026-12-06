// Builds the landing page's glass into dist/, committed, which build.sh copies
// into the site: glass.js (one script, no chunks, nothing
// loaded at runtime) and glass.css (Tailwind's utilities and theme for the
// classes the components use, without Tailwind's reset, so the rest of the
// page keeps landing.css as it is). `npm run build` also runs csp.mjs, which
// writes the hashes of the components' own <style> blocks into the page's
// Content-Security-Policy.
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'

const here = (p) => fileURLToPath(new URL(p, import.meta.url))

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { '@': here('./src') } },
  define: { 'process.env.NODE_ENV': '"production"' },
  build: {
    outDir: here('./dist'),
    emptyOutDir: true,
    minify: true,
    copyPublicDir: false,
    target: 'es2022',
    cssCodeSplit: false,
    sourcemap: false,
    lib: {
      entry: here('./src/main.tsx'),
      formats: ['iife'],
      name: 'hippoGlass',
      fileName: () => 'glass.js',
      cssFileName: 'glass',
    },
  },
})
