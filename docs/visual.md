# Identidade visual — OtimizaAí

Direção "Instrumento" (D-074): monocromática, de precisão; a cor só aparece quando algo pede atenção. Referência: [mockup R2](mockups/redesign2-r2-2026-12-20.html) (tokens em 3 camadas no topo do arquivo). Este arquivo vence a skill onde diferir. Tokens em `src/tokens/theme.ts` (etapas 1 e 2 feitas: tokens, fontes, Sidebar e Visão Geral; demais telas a migrar, ver roadmap).

- **Público:** usuário técnico avançado que quer dados reais, não enfeite.
- **Personalidade:** Precision + Professional; denso mas respirando.
- **Voz:** direta e técnica ("CPU em 87°C", não "sua CPU está quente!").
- **Movimento:** mínimo (gráficos em tempo real e fade de cards). **Vidro:** não usar; superfícies sólidas.
- **Evitar (rejeitado pelo dono em 2026-12-20):** Anton em caixa-alta, neon `#C6F432` sobre preto, cards todos iguais, cara de "software legado".

## Tokens (3 camadas)

Primitivos `--p-*` → semânticos `--c-*` por tema → de componente (`--card-*`, `--btn-*`, `--chip-r`). Componentes só usam `var()` dos semânticos.

| Papel (`--c-*`) | Escuro | Claro |
|---|---|---|
| Fundo / sidebar | `#0E0F11` | `#EDEEF0` |
| Card / card elevado | `#16171A` / `#1D1F23` | `#FFFFFF` / `#F3F4F6` |
| Linha / trilha desligada | `#2A2D32` / `#2F3238` | `#D2D5DB` / `#DCDFE4` |
| Texto 1 / 2 / 3 | `#F1F2F4` / `#A3A8B1` / `#8D929B` | `#0F1114` / `#464B55` / `#565C67` |
| Botão / texto do botão | `#F1F2F4` / `#0E0F11` | `#0F1114` / `#FFFFFF` |
| Série do gráfico (`lv0`) | `#D9DCE1` | `#1B1E23` |
| Atenção / fundo | `#FFB224` / `#3A2A08` | `#8F5400` / `#F8E7C6` |
| Crítico / fundo | `#FF6459` / `#42191A` | `#B3261E` / `#F8DAD7` |

Estado normal é neutro (sem verde). Barras segmentadas: neutro até 70%, atenção de 70% a 90%, crítico acima. Sidebar e Health Score seguem o tema (a regra de sidebar escura fixa da D-032 deixa de valer). Modo "Sistema" segue o do sistema operacional; escolha em Configurações > Aparência. Contraste medido: todos os pares de texto ≥ 4,5:1 (menor 4,9:1).

## Tipografia

- **IBM Plex Sans:** títulos, labels, sidebar, tabelas, botões.
- **IBM Plex Mono:** todos os números e valores técnicos (Health Score, %, MHz, °C, bytes/s, IP).
- Fontes empacotadas localmente no app (sem CDN).

## Medidas

Raios 6 / 10 / 14 px (chip e item de menu / controle / card) · espaçamento 4, 8, 12, 16, 24 · sidebar 216 px, 58 px só ícones abaixo de 900 px · reservar 30 px da barra de título do Tauri na janela mínima 800×600.

## Componentes

- **Health Score:** régua de 50 segmentos com a nota em Plex Mono grande, ao lado dos fatores que pesaram.
- **Lista de componentes:** linha com ícone em quadrado suave, nome, sparkline, valor mono e chip de estado; barras segmentadas para uso.
- **Gráfico de área:** linha contínua em `lv0`, gradiente 32% → 0%, grade de pontos ao fundo, linha pontilhada do período anterior; janela de 60 s no card e 5 min no detalhe.
- **Estado sem leitura (Indisponível/Sem leitura):** nunca só um traço; ícone tracejado, texto curto do motivo e ação quando houver (a leitura de sensores não tem ação: liga sozinha, D-092).
- **Chip de estado:** ícone com forma própria (check, triângulo, menos) mais texto; em janela estreita, só o ícone (RN13).

## Sidebar e Visão Geral (etapa 2, D-087)

- **Sidebar:** grupos Monitoramento, Ferramentas, Jogos e Sistema; ícones Lucide 17 px (traço 1,9); item ativo com fundo elevado e traço de 2 px na borda; contadores em Plex Mono ao lado de Diagnóstico (achados Crítico/Atenção) e Otimizações (ajustes não aplicados); rodapé "Histórico 24 h" com `hh:mm gravados`. Abaixo de 900 px: 58 px, só ícones, grupos viram linha.
- **Visão Geral:** cabeçalho próprio (título, "Atualizado há N s", "Coleta a cada 1 s", seletor 1 min / 5 min / 1 h / 24 h que comanda o gráfico), Health Score com régua de 50 segmentos e nota por componente, gráfico com abas CPU/RAM/Disco/Rede e lista "Componentes" (6 linhas). Componentes em `src/components/Instrumento/` (Segmentos, ChipEstado, Sparkline) e `src/screens/Dashboard/`.
- Sem leitura: linha com ícone tracejado, motivo e "Sem leitura". O botão "Ativar leitura de sensores" do mockup está fora: no lugar fica só o estado da leitura (D-092).

## Outros

- Ícones: Lucide. Logo: só o nome "OtimizaAí" em texto no topo da sidebar.
- Estado nunca só por cor (RN13).
- **Abas (D-094):** componente único `src/components/Abas` (tablist, 44 px, barra de 3 px que desliza, contador em Plex Mono, setas/Home/End); filtros segmentados em `Filtros` (36 px). **Barra indeterminada** única em `src/components/Progresso` (trecho de 38% correndo em 1,5 s; com movimento reduzido, barra cheia hachurada e o tempo segue contando). Ícone `Loader` parado gira com `classeGirar`.
- CSS de tela não usa hex fixo, só `var()` dos tokens. Texto sobre `--accent` usa `var(--on-accent)`; um teste em `src/tokens/theme.test.ts` falha se um `color:` levar hex.
- Mockups da direção: `docs/mockups/redesign2-r2-2026-12-20.html`. Os mockups anteriores (`dashboard-a/b`, `detalhe-*`, `tema-claro-*`) mostram o visual antigo e servem só de histórico das telas.

## Exceções aprovadas

- **Acento de seleção (D-094, 2026-12-27):** a regra "cor só quando algo pede atenção" ganha uma exceção. Existe um único acento, `--c-sel` (`#4CC2FF` no escuro, `#005FB8` no claro), com `--c-onsel` (texto sobre o acento) e `--c-selbg` (fundo tingido da aba ativa). Só serve para **seleção, foco e progresso**: aba ativa, filtro marcado, interruptor ligado, anel de foco e barra de progresso. **Nunca para estado** (Normal, Atenção e Crítico seguem neutro, âmbar e vermelho). Mockup: [otimizacoes-menu-2026-12-27.html](mockups/otimizacoes-menu-2026-12-27.html), variação B.
