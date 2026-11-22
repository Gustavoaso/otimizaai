# Plano de desenvolvimento — OtimizaAí

Branch de trabalho: `agente/otimizaai` (base: `main`)

---

## Etapa 1 — Fundação

**Escopo:**
- Criar projeto Tauri 2 com template React + TypeScript (`npm create tauri-app@latest`)
- Configurar `tsconfig.json` strict, Vite, ESLint + Prettier
- Configurar Vitest + React Testing Library com um teste de exemplo (`src/App.test.tsx`)
- Configurar `cargo test` em `src-tauri/` com um teste de módulo de exemplo
- Criar `src/tokens/theme.ts` com todos os tokens do `docs/VISUAL.md` (cores, tipografia, espaçamento)
- Criar `.gitignore` com `.env*`, `node_modules/`, `target/`; criar `.env.example`
- Atualizar `AGENTS.md` com comandos exatos do projeto

**Pronto quando:**
- `npm run typecheck` passa sem erros
- `npm run lint` passa sem erros
- `npm test` passa (≥ 1 teste verde)
- `cargo test` em `src-tauri/` passa (≥ 1 teste verde)
- `npm run tauri dev` abre a janela desktop sem erro

**Dependências novas:** nenhuma além das do template Tauri 2 + React/TS

**Sem premissa.**

---

## Etapa 2 — Dashboard: estrutura e tema

**Escopo:**
- Criar layout base: janela Tauri → sidebar (220 px) + área principal
- Sidebar: logo "OtimizaAí", itens de navegação (Visão Geral, CPU, GPU, RAM, Disco, Rede, Configurações), footer strip (CPU temp | GPU temp | CPU % | GPU %)
- Header: título da tela + timestamp da última atualização + toggle escuro/claro
- Aplicar tokens de `src/tokens/theme.ts` via CSS variables em `:root`
- Fontes: carregar Anton + Sora + JetBrains Mono (bundled ou CDN no dev)
- Tela "Visão Geral": placeholder para o anel Health Score e 6 cards (CPU, GPU, RAM, Disco, Rede, Temperatura) — valores estáticos por enquanto
- Acento neon `#C6F432` nos elementos corretos: anel, barra ativa da sidebar, chips
- Ícones Lucide React nos itens da sidebar
- Teste: snapshot do componente Sidebar com itens corretos; teste do toggle de tema

**Pronto quando:**
- Layout renderiza sem erros no `tauri dev`
- Toggle claro/escuro funciona (mesmo que modo claro seja idêntico ao escuro por ora)
- `npm run typecheck` e `npm run lint` passam
- `npm test` passa

**Dependências novas:** `lucide-react` (tree-shakable, ~zero custo de bundle)

**Premissa revisável:** modo claro usa a mesma paleta escura na Fase 1 (revisável na Fase 2).

---

## Etapa 3 — Coleta CPU (Windows + macOS)

**Escopo:**
- Módulo Rust `src-tauri/src/coleta/cpu.rs` usando `sysinfo`
- Coleta a cada 1 s via `tauri::async_runtime::spawn` + `tokio::time::interval`
- Emite evento Tauri `metricas:cpu` com: `uso_total` (%), `uso_por_nucleo` (Vec<f32>), `frequencia_mhz` (u64), `temperatura_c` (Option<f32>)
- Temperatura: `sysinfo::Components` (melhor esforço — pode ser `None` se o SO não expor)
- Front-end: hook `useMetricaCpu()` escuta o evento e atualiza o card CPU no dashboard
- Gráfico de área inline no card (60 s de histórico em memória, sem banco ainda)
- Teste Rust: unidade em `cpu.rs` verificando que `MetricaCpu` é serializável e que os campos estão nos intervalos válidos com dados simulados
- Teste UI: `useMetricaCpu` com evento mockado atualiza o valor no componente

**Pronto quando:**
- Card CPU mostra uso real atualizando a cada ~1 s no `tauri dev`
- Gráfico de área anima com dados reais
- Temperatura aparece quando o SO expõe (ou mostra "—" com texto)
- `cargo test` e `npm test` passam

**Dependências novas:** `sysinfo` já estava prevista na stack — sem custo adicional. `tokio` vem com Tauri.

**PREMISSA:** temperatura via `sysinfo::Components` — pode não funcionar em todas as máquinas sem drivers adicionais (revisto na Fase 4).

---

## Etapa 4 — Coleta GPU (Windows + macOS)

**Escopo:**
- Módulo `src-tauri/src/coleta/gpu.rs`
- macOS: `sysinfo` para uso de GPU (limitado) + `powermetrics` via `std::process::Command` (requer sudo — somente se disponível, senão `None`)
- Windows: `sysinfo` para uso de GPU; temperatura via WMI (`wmi` crate) se disponível
- Evento Tauri `metricas:gpu`: `uso_pct` (Option<f32>), `temperatura_c` (Option<f32>), `vram_usada_mb` (Option<u64>), `vram_total_mb` (Option<u64>)
- Front-end: card GPU no dashboard com os mesmos padrões do card CPU
- Teste Rust: serialização e validação de faixas com dados simulados

**Pronto quando:**
- Card GPU mostra dados reais (ou "Não disponível" com texto quando o SO não expõe)
- `cargo test` e `npm test` passam

**Dependências novas:** `wmi` (Windows only, feature-flagged) — dependência prevista na stack.

**PREMISSA:** dados de GPU são best-effort; qualidade varia por SO/driver/hardware (revisto na Fase 4).

---

## Etapa 5 — Coleta RAM e Swap

**Escopo:**
- Módulo `src-tauri/src/coleta/ram.rs`
- Evento `metricas:ram`: `usada_mb`, `total_mb`, `swap_usada_mb`, `swap_total_mb`
- Card RAM no dashboard: valor em GB + %, barra de uso, gráfico inline
- Pressão de memória no macOS (via `sysinfo` ou `vm_stat` parsing como fallback)
- Testes: validação de faixas e serialização

**Pronto quando:** card RAM com dados reais, `cargo test` e `npm test` passam.

**Dependências novas:** nenhuma.

---

## Etapa 6 — Coleta Disco e S.M.A.R.T. básico

**Escopo:**
- Módulo `src-tauri/src/coleta/disco.rs`
- Para cada disco: nome, ponto de montagem, `usado_gb`, `total_gb`, tipo (SSD/HDD/NVMe)
- S.M.A.R.T.: status de saúde (OK/WARN/CRIT) via `sysinfo::Disk` (sem raw SMART por ora)
- Evento `metricas:disco` (Vec de discos)
- Card Disco no dashboard: uso do disco principal + status de saúde com texto
- Testes: serialização e lista não-vazia com disco fictício

**Pronto quando:** card Disco com dados reais, `cargo test` e `npm test` passam.

**Dependências novas:** nenhuma.

---

## Etapa 7 — Coleta Rede básica

**Escopo:**
- Módulo `src-tauri/src/coleta/rede.rs`
- Metadados por interface: nome, bytes recebidos/enviados por segundo, tipo (Wi-Fi/Ethernet)
- **Sem** captura de conteúdo de pacotes (RN-rede)
- Evento `metricas:rede` (interface principal: `down_kbps`, `up_kbps`, `nome_interface`)
- Card Rede no dashboard: download/upload em tempo real com gráfico inline
- Tela de detalhe de Rede: dois gráficos de área lado a lado (↓ / ↑), chips Ping/Jitter/Loss (ping via `std::process::Command ping` — somente com consentimento explícito, RN08)
- Testes: serialização e validação de faixas

**Pronto quando:** card Rede com dados reais, tela de detalhe renderiza, `cargo test` e `npm test` passam.

**Dependências novas:** nenhuma.

**Sem premissa** para o consentimento de speed test (RN08) — requer confirmação do usuário na UI antes de qualquer teste ativo.

---

## Etapa 8 — Histórico SQLite e gráficos de série temporal

**Escopo:**
- Módulo `src-tauri/src/historico/db.rs` com `rusqlite`
- Schema: tabela `metricas` (timestamp INTEGER, tipo TEXT, valor REAL, json_extra TEXT)
- Retenção: 24 h de dados; purge automático a cada 10 min
- Tauri command `get_historico(tipo, ultimos_segundos)` → `Vec<(i64, f32)>`
- Front-end: gráficos de área nas telas de detalhe (CPU, GPU, RAM, Disco, Rede) leem o histórico
- Gráfico de área com janela de 5 min na tela de detalhe; tooltip ao hover
- Testes Rust: insert/query/purge com dados fictícios; `cargo test` passa

**Pronto quando:** telas de detalhe mostram histórico real de até 24 h, `cargo test` e `npm test` passam.

**Dependências novas:** `rusqlite` — prevista na stack.

---

## Etapa 9 — Health Score e alertas configuráveis

**Escopo:**
- Fórmula Health Score (RN04): `(cpu_score * 0.30 + gpu_score * 0.20 + ram_score * 0.25 + disco_score * 0.15 + rede_score * 0.10)` onde cada score é 0–100 baseado em limites configuráveis
- Limiares padrão: CPU >85 °C = CRIT, >70 °C = WARN; uso >90% = CRIT, >75% = WARN (mesma lógica para RAM/Disco)
- Anel Health Score no dashboard: animado, cor semântica (ok/warn/crit), número em Anton
- Tela de Configurações: ajuste dos limiares via sliders/inputs; salvo em `app_data_dir()/config.json`
- Notificação nativa do SO quando métrica ultrapassa limiar (Tauri notification plugin)
- Testes: `calcular_health_score()` com cenários ok/warn/crit

**Pronto quando:** anel Health Score reflete dados reais, alertas disparam com texto (não só cor), `cargo test` e `npm test` passam.

**Dependências novas:** `tauri-plugin-notification` (plugin oficial Tauri — custo mínimo, já esperado).

**Sem premissa** — fórmula aprovada em RN04 do PROJETO.md.

---

## Etapa 10 — Preparação para testes finais

**Escopo:**
- Seed de dados fictícios para os testes: `src-tauri/tests/fixtures/metricas_sample.json` com 24 h de dados por tipo
- Script `scripts/instancia-teste.sh subir|derrubar`:
  - Verifica que aponta para banco de teste (nunca o de produção)
  - Aplica fixtures, sobe `npm run tauri dev` em porta livre
  - Grava PID em `$TMPDIR/otimizaai-instancia-teste.pid`
  - `derrubar` mata os PIDs e apaga o arquivo
- Benchmark de consumo em repouso: script que mede CPU% do processo após 30 s idle — deve ser < 2% (RN11)
- Testes: `scripts/instancia-teste.sh subir` não falha; benchmark registra valor no log

**Pronto quando:** instância de teste sobe e derruba sem erro, benchmark < 2% CPU em repouso.

**Dependências novas:** nenhuma.

---

## Etapa 11 — Testes finais: correções

Reservada exclusivamente para os `CORRIGIR` dos agentes de testes finais (`testador`, `seguranca`, `testador-usuario`). Nenhuma funcionalidade nova.
