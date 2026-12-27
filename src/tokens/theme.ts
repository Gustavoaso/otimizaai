// Tokens da direção "Instrumento" (D-074), em 3 camadas (docs/visual.md):
// primitivos (`--p-*`) -> semânticos por tema (`--c-*`) -> de componente (`--card-*`, `--btn-*`).
// Os valores aparecem também em styles/globals.css, que é quem a tela lê;
// tokens/theme.test.ts confere que os dois batem e mede o contraste dos pares.

// Camada 1: valores brutos, sem significado
const primitivos = {
  'gr-950': '#0E0F11',
  'gr-900': '#16171A',
  'gr-850': '#1D1F23',
  'gr-750': '#2A2D32',
  'gr-600': '#6B707A',
  'gr-50': '#F1F2F4',
  'gr-300': '#A3A8B1',
  'gr-400': '#8D929B',
  'gr-200': '#D9DCE1',
  'gr-off': '#2F3238',
  'dot-d': '#2A2D32',
  'amber-400': '#FFB224',
  'amber-950': '#3A2A08',
  'red-400': '#FF6459',
  'red-950': '#42191A',
  'pa-100': '#EDEEF0',
  'pa-50': '#FFFFFF',
  'pa-75': '#F3F4F6',
  'pa-300': '#D2D5DB',
  'pa-400': '#7C818B',
  'pa-900': '#0F1114',
  'pa-600': '#464B55',
  'pa-500': '#565C67',
  'pa-ink': '#1B1E23',
  'pa-off': '#DCDFE4',
  'dot-l': '#C9CCD2',
  'amber-700': '#8F5400',
  'amber-100': '#F8E7C6',
  'red-700': '#B3261E',
  'red-100': '#F8DAD7',
  // Acento único de seleção (D-094): só seleção, foco e progresso, nunca estado
  'sel-d': '#4CC2FF',
  'sel-l': '#005FB8',
} as const

const p = primitivos

// Camada 2: papéis por tema. Estado normal é neutro; cor só em atenção e crítico.
// Exceção (D-094): `sel`/`onsel` são o acento de seleção. `--c-selbg` (fundo da aba ativa) é só CSS: mistura de `sel` com a superfície.
const escuro = {
  bg: p['gr-950'],
  side: p['gr-950'],
  surface: p['gr-900'],
  surface2: p['gr-850'],
  line: p['gr-750'],
  off: p['gr-off'],
  dot: p['dot-d'],
  ctl: p['gr-600'],
  text: p['gr-50'],
  text2: p['gr-300'],
  text3: p['gr-400'],
  btn: p['gr-50'],
  onbtn: p['gr-950'],
  lv0: p['gr-200'],
  warn: p['amber-400'],
  warnbg: p['amber-950'],
  crit: p['red-400'],
  critbg: p['red-950'],
  sel: p['sel-d'],
  onsel: p['gr-950'],
} as const

const claro: Record<keyof typeof escuro, string> = {
  bg: p['pa-100'],
  side: p['pa-100'],
  surface: p['pa-50'],
  surface2: p['pa-75'],
  line: p['pa-300'],
  off: p['pa-off'],
  dot: p['dot-l'],
  ctl: p['pa-400'],
  text: p['pa-900'],
  text2: p['pa-600'],
  text3: p['pa-500'],
  btn: p['pa-900'],
  onbtn: p['pa-50'],
  lv0: p['pa-ink'],
  warn: p['amber-700'],
  warnbg: p['amber-100'],
  crit: p['red-700'],
  critbg: p['red-100'],
  sel: p['sel-l'],
  onsel: p['pa-50'],
}

export const theme = {
  colors: { primitivos, escuro, claro },
  fonts: {
    sans: "'IBM Plex Sans', system-ui, -apple-system, 'Segoe UI', sans-serif",
    mono: "'IBM Plex Mono', ui-monospace, Consolas, monospace",
  },
  // Camada 3 (medidas): raios 6/10/14, espaçamento 4/8/12/16/24
  radius: { sm: '6px', md: '10px', lg: '14px' },
  spacing: {
    cardRadius: '14px',
    cardPadding: '16px',
    cardGap: '12px',
    sidebarWidth: '216px',
    sidebarCollapsed: '58px',
    footerHeight: '48px',
  },
} as const
