// Every island rendered once on the server, for csp.mjs: the <style> blocks the
// components create are the only inline CSS the page runs, and each one's hash
// goes into the page's Content-Security-Policy. csp.mjs builds this with
// react/jsx-runtime pointing at jsx-record.js, which keeps each block's text.
// The props are stand-ins; the blocks do not depend on them.
import { renderToString } from 'react-dom/server'

import { styles } from './jsx-record.js'

import { Cards, Copy, Cta, Faq, GlassBadge, GlassToaster, Install, Links, Nav, type Link } from './islands'

const link = (go: boolean, btn: boolean): Link => ({ href: '#', html: 'x', label: 'x', go, btn })

export function render(): string[] {
  const trees = [
    <Nav items={[link(false, false), link(false, true)]} />,
    <Cta items={[link(true, true), link(false, true)]} />,
    <Copy text="x" label="x" />,
    <Install heading="x" methods={[{ tab: 'a', label: 'x', commands: [{ text: 'x', prompt: true }] }, { tab: 'b', label: 'y', commands: [] }]} more="" />,
    <Cards items={['x']} />,
    <Links label="x" items={[link(true, false), link(false, false)]} />,
    <GlassBadge>x</GlassBadge>,
    <Faq items={[{ q: 'x', a: 'x', open: true }, { q: 'y', a: 'y', open: false }]} />,
    <GlassToaster />,
  ]
  for (const t of trees) renderToString(t)
  return [...styles.values()]
}
