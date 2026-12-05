# Arquitetura — OtimizaAí

Regras de negócio estão em `regras-de-negocio.md` (citadas por número).

## Stack

Tauri 2 + React 19 + TypeScript strict + Vite · Rust (stable) com `sysinfo` 0.32, `rusqlite` (bundled), `tauri-plugin-notification` · CSS Modules · Lucide React · Vitest + React Testing Library · `cargo test`. Gráficos de área são componentes SVG próprios. Recharts está na stack, mas não está instalado. Dependência fora desta lista exige aprovação do dono, com o custo explicado.

## Estrutura

```
src/                 UI
  components/        Sidebar, Header, MetricCard, gráficos
  screens/           Dashboard, Configuracoes
  hooks/             useMetrica{Cpu,Gpu,Ram,Disco,Rede}, useHistorico, useHealthScore
  tokens/theme.ts    tokens visuais (ver visual.md)
src-tauri/src/
  coleta/            cpu, gpu, ram, disco, rede (uma coleta por módulo)
  historico/db.rs    SQLite
  health.rs          cálculo do Health Score
  lib.rs             estado compartilhado e commands Tauri
scripts/instancia-teste.sh   sobe/derruba instância de teste com fixtures
src-tauri/tests/fixtures/    dados fictícios (1440 pontos, 1/min, 24 h)
```

## Fluxo de dados

- A UI consulta o Rust por **commands** Tauri (`get_metricas_*`, `get_historico`, `registrar_metrica`, `calcular_health_score`), com polling por hook (RN01). Não há eventos Tauri de coleta.
- Estado compartilhado (`EstadoColeta`): `System`, `Components`, estado de rede e conexão SQLite, cada um em `Mutex`. Lock com `unwrap_or_else(|e| e.into_inner())` para sobreviver a pânico em outra thread.
- Disco cria `Disks` a cada chamada (sem estado compartilhado).
- Histórico: tabela `metricas` (timestamp, tipo, valor, json_extra) em `app_data_dir()/otimizaai_historico.db` (cai para arquivo local se o diretório faltar). `purgar_antigos(86_400)` roda ao iniciar o app (RN02). `registrar_metrica` rejeita `tipo` com mais de 64 bytes.
- Health Score: `health.rs`, command `calcular_health_score`; o hook recalcula quando CPU/GPU/RAM/Disco mudam. Se o Rust estiver indisponível, usa fallback 85/Ok. Estado exibido por cor e texto (RN13).
- Alertas: o plugin de notificação está registrado em `lib.rs`; ainda não há chamada na UI.

## Limitações atuais

- GPU: uso, VRAM e nome ficam `None` (`sysinfo` não expõe); S.M.A.R.T. é derivado do % de uso (Crit ≥ 95, Warn ≥ 80). Reais na Fase 4.
- Temperatura via `sysinfo::Components`, melhor esforço; ausente vira "—" com texto.
- Rede: loopback só é filtrado se `lo*` sem tráfego recebido.
- Janela do WebView sem CSP (`"csp": null` em `tauri.conf.json`), por decisão do dono (D-011).
- Segurança: serviço privilegiado separado da UI via IPC; a UI não escala privilégio.

## Verificação

| O quê | Comando |
|---|---|
| Tipos | `npm run typecheck` |
| Lint | `npm run lint` |
| Testes UI | `npm test` (inclui `src/benchmark/consumo.test.ts`, benchmark simbólico de RN11) |
| Testes Rust | `cargo test` em `src-tauri/` (exige Rust instalado) |
| Instância de teste | `scripts/instancia-teste.sh subir\|derrubar` (porta 1421, só front-end em modo web) |

Gate do harness (`.claude/dod.json`): typecheck, lint e `npm test`.

Pré-requisitos: Rust stable, Node LTS, Tauri CLI; Windows: C++ Build Tools + WebView2; macOS: Xcode Command Line Tools.
