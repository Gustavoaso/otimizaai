# Identidade visual — OtimizaAí

Referência: ResetExplode (projeto do dono): minimalismo preto e branco, cards arredondados, sidebar recolhível. Este arquivo vence a skill onde diferir. Tokens em `src/tokens/theme.ts`.

- **Público:** usuário técnico avançado que quer dados reais, não enfeite.
- **Personalidade:** Precision + Professional, com toque de Modern Clean.
- **Voz:** direta e técnica ("CPU em 87°C", não "sua CPU está quente!").
- **Densidade:** alta no dashboard; baixa nas telas de detalhe. **Movimento:** mínimo (gráficos em tempo real e fade de cards).
- **Vidro:** não usar glassmorphism; superfícies sólidas.

## Cores (escuro, padrão)

| Uso | Valor |
|---|---|
| Fundo | `#050505` |
| Card / hover | `#151515` / `#1D1D1D` |
| Borda / divisória / trilha | `#262626` / `#2C2C2C` / `#2E2E2E` |
| Texto primário / secundário | `#FFFFFF` / `#A1A1AA` |
| **Acento neon** (anel Health Score, barra ativa da sidebar, chips, CTA) | `#C6F432`; texto sobre ele `#05080F` |
| OK / Aviso / Crítico | `#4CAF50` / `#FF9800` / `#F44336` |
| Info (rede) / apoio (gráficos) | `#2196F3` / `#D9B15B` |

**Tema claro (D-032, variação "Console"):** sidebar e card do Health Score continuam escuros em qualquer tema; só a área de conteúdo clareia. Valores de referência: [mockup](mockups/tema-claro-b-console-2026-12-12.html) (variáveis em `.window.light`).

| Papel | Claro |
|---|---|
| Fundo da área de dados / card | `#E9ECF2` / `#FFFFFF` |
| Borda / divisória / trilha | `#D3D8E3` / `#E7EAF1` / `#DDE1EA` |
| Texto primário / secundário | `#05080F` / `#4B5263` |
| OK / Aviso / Crítico | `#1B7A31` / `#9A5200` / `#C2271D` |
| Info | `#1565C0` |
| Sidebar / hero (fixos escuros) | `#080C18` |

O lima `#C6F432` nunca vira texto nem traço sobre fundo claro (1,28:1); só preenchimento, ou sobre superfície escura. Gráficos usam as cores semânticas do tema (as do escuro não passam em fundo claro). Modo "Sistema" troca só a área de conteúdo. Sidebar e card do Health Score usam `#080C18` nos dois temas (variáveis `--side-*` e `--hero-*`). Escolha em Configurações > Aparência (segmento com ícone e check no ativo).

## Tipografia

- Display (títulos, Health Score, destaques, chips, botões): **Anton**, caixa-alta.
- Corpo (labels, sidebar, tabelas): **Sora**.
- Valores técnicos (frequência, IP, bytes/s, temperatura): **JetBrains Mono**.

## Medidas

Raio do card 12 px · padding interno 16 px · gap entre cards 12 px · sidebar 220 px (56 px recolhida) · rodapé da sidebar 48 px.

## Gráficos de área

Linha contínua na cor semântica do nível, sem pontos; preenchimento em gradiente vertical (30% → 0%); tooltip no hover. Janela de 60 s no card e 5 min na tela de detalhe.

## Outros

- Ícones: Lucide. Logo: só o nome "OtimizaAí" em texto no topo da sidebar.
- Estado nunca só por cor (RN13).
- Mockups de referência: `docs/mockups/` (dashboard-a, dashboard-b, detalhe-cpu, detalhe-rede).

## Exceções aprovadas

Nenhuma.
