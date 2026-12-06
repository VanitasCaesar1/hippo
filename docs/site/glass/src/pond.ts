// The hero's pond. Without this script the hero shows its dotted ground (a CSS
// background). With it, the same dots become the surface of a pond: now and then a
// ripple runs through them, the way the hippocampus replays the day in sleep. A
// ripple that starts again where an earlier one started is a correction said twice;
// that dot turns lime and stays, a rule kept. A tap on the pond drops a ripple too.
//
// It draws on a 2D canvas behind the hero's words, so the clear glass above it bends
// the ripples as they pass. It stops when the hero is off screen or the tab is hidden,
// and with reduced motion it draws one still frame.

const GRID = 24 // the CSS background's tile; a dot sits at its centre
const SPEED = 80 // px a second
const BAND = 26 // how wide a ripple's crest is, px
const EVERY = 2.8 // seconds between the pond's own ripples
const AGAIN = 0.5 // how often a ripple starts where a recent one did
const RULES = 7 // lime dots kept at once
const FADE = 0.55 // the ground fades into the page below this share of the hero

type Ripple = { x: number; y: number; t0: number; amp: number }
type Rule = { x: number; y: number; t0: number; gone?: number }

const parse = (color: string): [number, number, number, number] => {
  const m = color.match(/rgba?\(([^)]+)\)/)
  if (!m) return [128, 128, 128, 0.08]
  const p = m[1].split(/[\s,/]+/).filter(Boolean).map(Number)
  return [p[0], p[1], p[2], p[3] ?? 1]
}

export function startPond(hero: HTMLElement) {
  const canvas = document.createElement('canvas')
  canvas.className = 'pond'
  canvas.setAttribute('aria-hidden', 'true')
  const ctx = canvas.getContext('2d')
  if (!ctx) return
  hero.prepend(canvas)
  hero.setAttribute('data-pond', '')

  const reduce = matchMedia('(prefers-reduced-motion: reduce)')
  let w = 0
  let h = 0
  let dpr = 1
  let dot: [number, number, number, number] = [255, 255, 255, 0.09]
  let lime = '#C8F031'
  let base: HTMLCanvasElement | null = null
  let ripples: Ripple[] = []
  let rules: Rule[] = []
  let recent: { x: number; y: number }[] = []
  let now = 0
  let last = 0
  let next = 0.6
  let frame = 0
  let seen = false

  const fade = (y: number) => (y < h * FADE ? 1 : Math.max(0, 1 - (y - h * FADE) / (h * (1 - FADE))))

  const paintBase = () => {
    base = document.createElement('canvas')
    base.width = canvas.width
    base.height = canvas.height
    const b = base.getContext('2d')
    if (!b) return
    b.scale(dpr, dpr)
    for (let y = GRID / 2; y < h; y += GRID) {
      const a = dot[3] * fade(y)
      if (a <= 0.002) continue
      b.fillStyle = `rgba(${dot[0]},${dot[1]},${dot[2]},${a})`
      for (let x = GRID / 2; x < w; x += GRID) {
        b.beginPath()
        b.arc(x, y, 1.15, 0, Math.PI * 2)
        b.fill()
      }
    }
  }

  const measure = () => {
    const st = getComputedStyle(document.documentElement)
    dot = parse(st.getPropertyValue('--dot').trim() || 'rgba(255,255,255,.09)')
    lime = st.getPropertyValue('--you').trim() || lime
    w = hero.clientWidth
    h = hero.clientHeight
    dpr = Math.min(2, devicePixelRatio || 1)
    canvas.width = Math.round(w * dpr)
    canvas.height = Math.round(h * dpr)
    paintBase()
  }

  // A grid point in the top part of the pond, where the words are.
  const point = () => {
    const cols = Math.max(1, Math.floor(w / GRID))
    const rows = Math.max(1, Math.floor((h * FADE) / GRID))
    return { x: GRID / 2 + GRID * Math.floor(Math.random() * cols), y: GRID / 2 + GRID * Math.floor(Math.random() * rows) }
  }

  const drop = (x: number, y: number, amp = 1) => {
    ripples.push({ x, y, t0: now, amp })
    const again = recent.find((p) => p.x === x && p.y === y)
    if (again && !rules.some((r) => !r.gone && r.x === x && r.y === y)) {
      rules.push({ x, y, t0: now })
      const live = rules.filter((r) => !r.gone)
      if (live.length > RULES) live[0].gone = now
    }
    recent = [{ x, y }, ...recent.filter((p) => p !== again)].slice(0, 4)
  }

  const spawn = () => {
    const p = Math.random() < AGAIN && recent.length ? recent[Math.floor(Math.random() * recent.length)] : point()
    drop(p.x, p.y, 0.85 + Math.random() * 0.3)
  }

  const draw = () => {
    ctx.setTransform(1, 0, 0, 1, 0, 0)
    ctx.clearRect(0, 0, canvas.width, canvas.height)
    if (base) ctx.drawImage(base, 0, 0)
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    const far = Math.hypot(w, h) * 0.6
    ripples = ripples.filter((r) => (now - r.t0) * SPEED < far)

    // The dots a crest is passing: lifted outward, brighter and a little larger.
    const [cr, cg, cb] = dot
    for (const r of ripples) {
      const radius = (now - r.t0) * SPEED
      const life = Math.max(0, 1 - radius / far)
      const strength = r.amp * life * life
      if (strength < 0.02) continue
      const x0 = Math.max(GRID / 2, Math.floor((r.x - radius - BAND * 2) / GRID) * GRID + GRID / 2)
      const x1 = Math.min(w, r.x + radius + BAND * 2)
      const y0 = Math.max(GRID / 2, Math.floor((r.y - radius - BAND * 2) / GRID) * GRID + GRID / 2)
      const y1 = Math.min(h, r.y + radius + BAND * 2)
      // The water's own ring, faint, under the dots it lifts.
      const ring = ctx.createRadialGradient(r.x, r.y, Math.max(0, radius - BAND), r.x, r.y, radius + BAND)
      ring.addColorStop(0, `rgba(${cr},${cg},${cb},0)`)
      ring.addColorStop(0.5, `rgba(${cr},${cg},${cb},${0.05 * strength})`)
      ring.addColorStop(1, `rgba(${cr},${cg},${cb},0)`)
      ctx.fillStyle = ring
      ctx.fillRect(r.x - radius - BAND, r.y - radius - BAND, (radius + BAND) * 2, (radius + BAND) * 2)
      for (let y = y0; y < y1; y += GRID) {
        const f = fade(y)
        if (f <= 0) break
        for (let x = x0; x < x1; x += GRID) {
          const dx = x - r.x
          const dy = y - r.y
          const d = Math.hypot(dx, dy)
          const k = (d - radius) / BAND
          if (k < -2 || k > 2) continue
          const wave = Math.exp(-k * k * 2) * strength * f
          if (wave < 0.02) continue
          const lift = d > 0 ? (wave * 5) / d : 0
          ctx.fillStyle = `rgba(${cr},${cg},${cb},${Math.min(1, dot[3] + wave * 0.8)})`
          ctx.beginPath()
          ctx.arc(x + dx * lift, y + dy * lift, 1.15 + wave * 1.1, 0, Math.PI * 2)
          ctx.fill()
        }
      }
    }

    // The rules: lime dots that come in, stay, and leave when a newer one pushes them out.
    rules = rules.filter((r) => !r.gone || now - r.gone < 1.2)
    ctx.fillStyle = lime
    ctx.strokeStyle = lime
    for (const r of rules) {
      const inT = Math.min(1, (now - r.t0) / 0.6)
      const out = r.gone ? Math.max(0, 1 - (now - r.gone) / 1.2) : 1
      const a = inT * out * fade(r.y)
      ctx.globalAlpha = a
      ctx.beginPath()
      ctx.arc(r.x, r.y, 2.4, 0, Math.PI * 2)
      ctx.fill()
      // One soft ring as it settles.
      const age = now - r.t0
      if (age < 1.4) {
        ctx.globalAlpha = a * (1 - age / 1.4) * 0.7
        ctx.lineWidth = 1.2
        ctx.beginPath()
        ctx.arc(r.x, r.y, 2.4 + age * 16, 0, Math.PI * 2)
        ctx.stroke()
      }
    }
    ctx.globalAlpha = 1
  }

  const tick = (t: number) => {
    frame = 0
    const dt = Math.min(0.1, last ? (t - last) / 1000 : 0)
    last = t
    now += dt
    next -= dt
    if (next <= 0) {
      spawn()
      next = EVERY * (0.7 + Math.random() * 0.6)
    }
    draw()
    run()
  }

  const run = () => {
    if (frame || reduce.matches || !seen || document.hidden) return
    frame = requestAnimationFrame(tick)
  }

  const stop = () => {
    if (frame) cancelAnimationFrame(frame)
    frame = 0
    last = 0
  }

  // With reduced motion: one still frame, three rules and two ripples on their way out.
  const still = () => {
    stop()
    ripples = []
    rules = []
    recent = []
    now = 10
    for (let i = 0; i < 3; i++) {
      const p = point()
      rules.push({ x: p.x, y: p.y, t0: 0 })
    }
    for (let i = 0; i < 2; i++) {
      const p = point()
      ripples.push({ x: p.x, y: p.y, t0: now - 2.5 - i * 2, amp: 1 })
    }
    draw()
  }

  const resize = () => {
    const was = { w, h }
    measure()
    // Keep what is on the pond where it was, as a share of its size.
    if (was.w && was.h) {
      const sx = w / was.w
      const sy = h / was.h
      const snap = (v: number) => Math.round((v - GRID / 2) / GRID) * GRID + GRID / 2
      for (const r of rules) {
        r.x = snap(r.x * sx)
        r.y = snap(r.y * sy)
      }
    }
    if (reduce.matches) still()
    else draw()
  }

  measure()
  if (reduce.matches) still()

  new ResizeObserver(resize).observe(hero)
  new IntersectionObserver(([entry]) => {
    seen = entry.isIntersecting
    if (seen) run()
    else stop()
  }).observe(hero)
  document.addEventListener('visibilitychange', () => (document.hidden ? stop() : run()))
  reduce.addEventListener('change', () => (reduce.matches ? still() : ((now = 0), (rules = []), run())))
  const retheme = () => {
    measure()
    if (reduce.matches) still()
  }
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', retheme)
  new MutationObserver(retheme).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'class'] })

  // A tap on the pond itself, not on a link, a button or text, drops a ripple there.
  hero.addEventListener('pointerdown', (e) => {
    if (reduce.matches) return
    const target = e.target as Element
    if (target.closest('a, button, input, [tabindex], h1, p, figure, .cmdline')) return
    const box = hero.getBoundingClientRect()
    const snap = (v: number) => Math.round((v - GRID / 2) / GRID) * GRID + GRID / 2
    drop(snap(e.clientX - box.left), snap(e.clientY - box.top), 1.2)
    run()
  })
}
