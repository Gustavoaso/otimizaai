# OtimizaAí — Design System

## Product Context

Desktop app for hardware monitoring and optimization (Windows + macOS). Real-time metrics dashboard with CPU, GPU, RAM, disk, and network data. Personal use. No login. Data stays local.

**Key pages:** Dashboard (main), CPU detail, GPU detail, RAM detail, Disk detail, Network detail, Settings.

**Key features:** Real-time area charts (1s updates, 60s window), Health Score (0–100 ring), metric cards with semantic status colors, collapsible sidebar navigation, always-visible CPU/GPU footer strip.

**JTBD:** Power user wants instant situational awareness — one glance shows if the machine is healthy. No clutter, no marketing, pure data.

---

## Branding & Styling

### Philosophy
Minimalist black-and-white technical interface. Inspired by ResetExplode (WPF desktop app). Solid surfaces — NO glassmorphism, NO gradients, NO frosted glass. Information-dense but organized with clear visual hierarchy.

### Color Palette — IDENTICAL to TreinaAI (approved 2026-11-22)

**Dark mode (default):**
```
--bg:           #050505   /* page background */
--surface:      #151515   /* cards, panels */
--surface-hover:#1D1D1D   /* card hover state */
--border:       #262626   /* card borders */
--divider:      #2C2C2C   /* dividers */
--track:        #2E2E2E   /* progress tracks */
--text-primary: #FFFFFF   /* headings, values */
--text-secondary:#A1A1AA  /* labels, descriptions */
--accent:       #C6F432   /* neon lime — Health Score ring, active sidebar bar, CTA, chips */
--on-accent:    #05080F   /* text ON neon background */

/* Semantic status colors (kept for monitoring — functionally required) */
--ok:           #4CAF50   /* healthy metrics */
--warn:         #FF9800   /* moderate attention */
--crit:         #F44336   /* over threshold */
--info:         #2196F3   /* network, latency */
--amber:        #D9B15B   /* optional fill for charts */
```

**Light mode (future — not implemented in Phase 1):**
```
--bg:           #040815   /* navy near-black */
--surface:      #FFFFFF
--text-primary: #05080F
--text-secondary:#475569
```

### Typography — IDENTICAL to TreinaAI

- **Display (Anton, ALL CAPS):** screen titles, Health Score number, card main values, chips, buttons, CTAs
- **Body (Sora):** labels, descriptions, sidebar items, tables, tooltips
- **Technical mono (JetBrains Mono):** frequencies, IP addresses, bytes/s, temperatures, core values

Font sizes:
- Health Score number: 56px Anton caps
- Card primary value: 28px Anton caps
- Card label: 11px Sora uppercase tracking-wide, color #A1A1AA
- Body / sidebar items: 13–14px Sora
- Sidebar category headers: 10px Sora uppercase tracking-widest #A1A1AA

### Spacing & Layout
- Card border-radius: 12px
- Card padding: 16px
- Card gap: 12px
- Dashboard grid: 3 columns on 1440px; 2 columns on 1024px
- Sidebar width: 220px (expanded), 56px (collapsed)
- Sidebar footer strip: 48px height — always shows CPU temp + GPU temp + CPU % + GPU %
- Page padding: 24px

### Shadows & Elevation
- Cards: `box-shadow: 0 1px 3px rgba(0,0,0,0.4)` (subtle, dark-mode optimized)
- No heavy drop shadows

### Component Patterns

**Metric Card:**
- Surface background, 12px radius, 1px border #2E2E2E
- Top-left: 11px uppercase label (e.g. "CPU") in #808080
- Top-right: semantic status dot (8px circle, color = ok/warn/crit)
- Center: big JetBrains Mono value (e.g. "72%") in --text-primary
- Bottom: 60s area chart, 48px tall, fill = gradient from semantic color at 30% → 0%

**Health Score ring:**
- 120px circular progress ring, stroke 8px
- Filled arc color = semantic (ok/warn/crit based on score)
- Center: score number 56px + "/ 100" in secondary text
- Label below: "Health Score" 12px uppercase

**Sidebar:**
- Background = --bg (not surface, blends with page)
- Selected item: surface background + left accent bar 2px white
- Icon + label row, 36px height per item
- Collapsible category groups with caret
- Footer: surface-hover bg, flex row of 4 quick stats

**Area chart (inline):**
- No axes, no grid lines on small cards
- Line: 1.5px, semantic color
- Fill: gradient from semantic color (alpha 0.3) → transparent
- Smooth curve (monotone interpolation)
- On detail pages: show 5-min window, with time axis and value axis

**Status indicator (severity):**
- OK: #4CAF50 — normal operation
- WARN: #FF9800 — approaching limit (>70% of threshold)
- CRIT: #F44336 — over threshold
- INFO: #2196F3 — neutral info (network, latency)

### Icons
Lucide icons, 16px for sidebar, 14px for inline actions. Stroke width 1.5px.

### Motion / Animation
- Minimal: only chart line updates (smooth data streaming) and sidebar collapse/expand (200ms ease)
- No decorative animations
- Chart data: smooth path interpolation on each 1s tick

---

## Page Architecture

**Dashboard:**
- Header bar: app name "OtimizaAí" + dark/light toggle + settings icon
- Sidebar (left, 220px): logo, nav sections
- Main content: Health Score ring (top-center) + 6-card grid (CPU, GPU, RAM, Disk, Network, Temperature)
- Sidebar footer: CPU temp | GPU temp | CPU % | GPU %

**CPU Detail:**
- Header: breadcrumb "MONITORAMENTO > CPU"
- Large area chart: total CPU usage last 5 min
- Core grid: up to 16 mini-cards (core N: XX%)
- Metrics row: Freq | Boost | Temp | Power (W) | Throttling
- Temperature history chart

**Network Detail:**
- Interface info pill: "Wi-Fi — 5 GHz — ch 36 — RSSI -55 dBm"
- Two area charts side by side: Download (Mbps) + Upload (Mbps)
- Three stat chips: Ping (ms) | Jitter (ms) | Loss (%)
- Process table: columns = Process | ↓/s | ↑/s | Destination

---

## Design Constraints

- MUST use Inter and JetBrains Mono — no other fonts
- MUST use the black/white/semantic palette — no purple, blue-purple, gold, or gradient backgrounds
- NO glassmorphism, NO blur effects on surfaces
- NO decorative illustrations or background patterns
- Semantic colors (ok/warn/crit/info) are the ONLY colors used for data
- Every state must be conveyed with text or icon, not color alone
- Dark mode is the primary/default; light mode uses same layout
