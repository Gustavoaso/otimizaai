// Tokens de cor por tema (RN19, D-032 "Console"). Os valores aparecem também em
// styles/globals.css, que é quem a tela lê; tokens/theme.test.ts confere que os dois batem.

// Área de conteúdo: muda com o tema
const escuro = {
  bg: '#050505',
  surface: '#151515',
  surfaceHover: '#1D1D1D',
  border: '#262626',
  divider: '#2C2C2C',
  track: '#2E2E2E',
  controlBorder: '#3A3A3A',
  textPrimary: '#FFFFFF',
  textSecondary: '#A1A1AA',
  ok: '#4CAF50',
  warn: '#FF9800',
  crit: '#F44336',
  info: '#2196F3',
} as const

const claro: Record<keyof typeof escuro, string> = {
  bg: '#E9ECF2',
  surface: '#FFFFFF',
  surfaceHover: '#F1F3F8',
  border: '#D3D8E3',
  divider: '#E7EAF1',
  track: '#DDE1EA',
  controlBorder: '#7A8397',
  textPrimary: '#05080F',
  textSecondary: '#4B5263',
  ok: '#1B7A31',
  warn: '#9A5200',
  crit: '#C2271D',
  info: '#1565C0',
}

// Sidebar e card do Health Score: escuros nos dois temas, então o lima segue valendo como texto
const fixos = {
  accent: '#C6F432',
  onAccent: '#05080F',
  sideBg: '#080C18',
  sideBorder: '#1C2234',
  sideHover: '#141B2E',
  sideText: '#E6E9F2',
  sideTextSecondary: '#8A92A6',
  heroBg: '#080C18',
  heroBorder: '#1C2234',
  heroTrack: '#2A3148',
  heroText: '#FFFFFF',
  heroTextSecondary: '#B4BBCC',
  // Aviso e Crítico sobre o card escuro do Health Score
  heroWarn: '#F4A432',
  heroCrit: '#F44336',
} as const

export const theme = {
  colors: { escuro, claro, fixos },
  fonts: {
    display: "'Anton', Impact, sans-serif",
    body: "'Sora', -apple-system, BlinkMacSystemFont, 'Segoe UI', system-ui, sans-serif",
    mono: "'JetBrains Mono', 'Cascadia Code', Consolas, monospace",
  },
  spacing: {
    cardRadius: '12px',
    cardPadding: '16px',
    cardGap: '12px',
    sidebarWidth: '220px',
    sidebarCollapsed: '56px',
    footerHeight: '48px',
  },
} as const
