# Identidade visual: OtimizaAí
> Referência: ResetExplode (projeto do próprio dono) — minimalismo preto e branco, cards arredondados, dashboard. Este arquivo vence a skill onde decidir diferente.

- **Público:** Usuário técnico avançado, usa a máquina para trabalho pesado, jogos ou desenvolvimento — quer dados reais, não enfeites.
- **Personalidade:** Precision + Professional (núcleo técnico denso) com toque de Modern Clean (cards limpos, respiração)
- **Eixos:**
  - energia: média (informa sem alarmar)
  - display: denso em desktop (muita métrica visível), relaxado em cards individuais
  - movimento: mínimo — só transições de dados em tempo real (gráficos animados) e fade suave de cards
  - densidade: alta no dashboard (health score + 6 cards + rodapé); baixa nas telas de detalhe
  - voz: direta, técnica, sem jargão desnecessário ("CPU em 87°C" não "sua CPU está quente!")

- **Paleta (idêntica ao TreinaAI — aprovado pelo dono em 2026-11-22):**

  **Escuro (padrão):**
  - Fundo: `#050505`
  - Surface (cards): `#151515`
  - Surface elevado (hover): `#1D1D1D`
  - Borda: `#262626`
  - Divisória/trilha: `#2C2C2C` / `#2E2E2E`
  - Texto primário: `#FFFFFF`
  - Texto secundário: `#A1A1AA`
  - **Acento neon: `#C6F432`** — anel Health Score, barra ativa na sidebar, chips, CTA, palavra-chave. Texto sobre neon: sempre `#05080F`

  **Cores semânticas (mantidas — necessárias para monitoramento):**
  - OK/normal: `#4CAF50`
  - Aviso: `#FF9800`
  - Crítico: `#F44336`
  - Info/rede: `#2196F3`
  - Apoio âmbar (gráficos): `#D9B15B`

  **Claro (K — referência futura, não implementado na Fase 1):**
  - Fundo: `#040815` (marinho), cards: `#FFFFFF`, texto: `#05080F`

- **Tipografia (idêntica ao TreinaAI):**
  - Display (títulos de tela, Health Score, números de destaque, chips, botões): **Anton** caixa-alta
  - Corpo (labels, descrições, sidebar, tabelas): **Sora**
  - Mono (valores técnicos — frequências, IPs, bytes/s, temperaturas): **JetBrains Mono** (mantido para dados de hardware)

- **Espaçamento e raios:**
  - Card radius: `12px`
  - Inner padding do card: `16px`
  - Gap entre cards: `12px`
  - Sidebar width: `220px` (expandida), `56px` (recolhida)
  - Rodapé da sidebar: `48px` altura

- **Gráficos de área (tempo real):**
  - Cor da linha: acento semântico (verde/laranja/vermelho conforme nível)
  - Fill: gradiente vertical do acento com opacidade 30% → 0%
  - Sem pontos (linha contínua); tooltip ao hover
  - Janela padrão: 60 s de histórico visível no gráfico inline do card; tela de detalhe: 5 min

- **Vidro:** não usar glassmorphism — mantém o estilo sólido do ResetExplode

- **Assinatura:** sem logo elaborado; nome "OtimizaAí" em Inter medium no cabeçalho da sidebar

- **Símbolos:** ícones Lucide (tree-shakable, consistente com Tauri + React)

- **Arquivo de tokens:** `src/ui/tokens/theme.ts` (gerado na etapa de fundação)

## Exceções aprovadas
- (nenhuma ainda)
