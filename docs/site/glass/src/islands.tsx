// The islands of the landing page, as React components that take their words
// and links as props (main.tsx reads them from the page). csp.mjs renders each
// one on the server to find the components' <style> blocks and hash them.

import { useState } from 'react'

import { GlassAccordion, GlassAccordionContent, GlassAccordionItem, GlassAccordionTrigger } from './components/liquid-glass/glass-accordion'
import { GlassActionButton } from './components/liquid-glass/glass-action-button'
import { GlassBadge } from './components/liquid-glass/glass-badge'
import { GlassButton } from './components/liquid-glass/glass-button'
import { GlassButtonGroup, GlassButtonGroupItem } from './components/liquid-glass/glass-button-group'
import { GlassCard } from './components/liquid-glass/glass-card'
import { GlassTabs } from './components/liquid-glass/glass-tabs'
import { GlassToaster, toast } from './components/liquid-glass/glass-toast'

export type Link = { href: string; html: string; label: string; go: boolean; btn: boolean }

// Our own markup, read from this page: safe to put back as HTML.
const Html = ({ html, as: Tag = 'span', className }: { html: string; as?: 'span' | 'div'; className?: string }) => (
  <Tag className={className} dangerouslySetInnerHTML={{ __html: html }} />
)

const LIME = 'bg-[#C8F031] text-[#0F1400]'

export function Nav({ items }: { items: Link[] }) {
  const pages = items.filter((l) => !l.btn)
  return (
    <>
      <span className="g-nav-group">
        <GlassButtonGroup aria-label="Pages" size="sm" material="clear">
          {pages.map((l) => (
            <GlassButtonGroupItem key={l.href} asChild className="g-nav-opt">
              <a href={l.href}>
                <Html html={l.html} />
              </a>
            </GlassButtonGroupItem>
          ))}
        </GlassButtonGroup>
      </span>
      {items
        .filter((l) => l.btn)
        .map((l) => (
          <GlassButton key={l.href} asChild size="sm" material="tinted" className="g-nav-gh bg-[var(--text)] text-[var(--canvas)]">
            <a href={l.href}>
              <Html html={l.html} />
            </a>
          </GlassButton>
        ))}
    </>
  )
}

export function Cta({ items }: { items: Link[] }) {
  return (
    <div className="g-row">
      {items.map((l) => (
        <GlassButton key={l.href} asChild size="lg" material={l.go ? 'tinted' : 'clear'} className={l.go ? LIME : ''}>
          <a href={l.href}>
            <Html html={l.html} className="g-label" />
          </a>
        </GlassButton>
      ))}
    </div>
  )
}

async function copy(text: string) {
  try {
    await navigator.clipboard.writeText(text)
  } catch (error) {
    toast.error('Could not copy', { description: 'Select the command and copy it yourself.' })
    throw error
  }
}

const CopyIcon = () => (
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <rect width="14" height="14" x="8" y="8" rx="2" />
    <path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" />
  </svg>
)

export function Copy({ text, label }: { text: string; label: string }) {
  return (
    <GlassActionButton size="sm" icon={<CopyIcon />} onAction={() => copy(text)} successLabel="Copied" resetAfter={1600} aria-label={`Copy: ${label}`}>
      Copy
    </GlassActionButton>
  )
}

export type Method = { tab: string; label: string; commands: { text: string; prompt: boolean }[] }

export function Install({ heading, methods, more }: { heading: string; methods: Method[]; more: string }) {
  const [tab, setTab] = useState(methods[0].tab)
  const method = methods.find((m) => m.tab === tab) ?? methods[0]
  return (
    <div className="g-install">
      <h2>{heading}</h2>
      <GlassTabs aria-label="Ways to install" value={tab} onValueChange={setTab} options={methods.map((m) => ({ value: m.tab, label: m.tab }))} className="g-tabs" />
      <GlassCard className="g-card g-install-card" aria-live="polite">
        <Html html={method.label} as="div" className="in-k" />
        {method.commands.map((c) => (
          <div key={c.text} className="g-cmd">
            <code className="g-cmd-t">
              {c.prompt ? <span className="p">$ </span> : null}
              {c.text}
            </code>
            <Copy text={c.text} label={c.text} />
          </div>
        ))}
      </GlassCard>
      <Html html={more} as="div" className="in-more" />
    </div>
  )
}

export function Cards({ items }: { items: string[] }) {
  return (
    <>
      {items.map((html, i) => (
        <li key={i} className="g-cell">
          <GlassCard className="g-card">
            <Html html={html} as="div" className="g-card-in" />
          </GlassCard>
        </li>
      ))}
    </>
  )
}

export function Links({ label, items }: { label: string; items: Link[] }) {
  return (
    <GlassButtonGroup aria-label={label} size="lg" material="clear">
      {items.map((l) => (
        <GlassButtonGroupItem key={l.href} asChild>
          <a href={l.href}>
            <Html html={l.html} />
          </a>
        </GlassButtonGroupItem>
      ))}
    </GlassButtonGroup>
  )
}

export function Faq({ items }: { items: { q: string; a: string; open: boolean }[] }) {
  return (
    <GlassAccordion variant="tiles" defaultValue={items.flatMap((item, n) => (item.open ? [String(n)] : []))} className="g-faq">
      {items.map((item, n) => (
        <GlassAccordionItem key={n} value={String(n)}>
          <GlassAccordionTrigger>{item.q}</GlassAccordionTrigger>
          <GlassAccordionContent>
            <Html html={item.a} as="div" className="g-faq-a" />
          </GlassAccordionContent>
        </GlassAccordionItem>
      ))}
    </GlassAccordion>
  )
}


export { GlassBadge, GlassToaster }
