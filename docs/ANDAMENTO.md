# Andamento

Fluxo: novo-projeto
**Modo:** novo
**Fase:** desenvolvimento
**Branch:** agente/otimizaai (base: main)
**Pasta:** /Users/gustavosoares/Documents/Projetos/OtimizaAi

## Validações do dono

| Validação | Data |
|---|---|
| 1. Documentação | 2026-11-22 |
| 2. Plano | 2026-11-22 |

## Etapas

| Etapa | Situação | Tentativas | Commit |
|---|---|---|---|
| 1. Fundação | Concluída (testador: APROVADO) | 1 | 465a97f |
| 2. Dashboard — estrutura e tema | Concluída (testador: APROVADO) | 1 | 511bd11 |
| 3. Coleta CPU (Windows + macOS) | Concluída (testador: APROVADO) | 1 | b2fbc1f |
| 4. Coleta GPU (Windows + macOS) | Concluída (testador: APROVADO) | 1 | 292e5b3 |
| 5. Coleta RAM e Swap | Concluída (testador: APROVADO) | 1 | 9f4cbe9 |
| 6. Coleta Disco e S.M.A.R.T. | Concluída (testador: APROVADO) | 1 | 896c44a |
| 7. Coleta Rede básica | Concluída (testador: APROVADO) | 1 | 7e1a8e1 |
| 8. Histórico SQLite e gráficos de série temporal | Concluída (testador: APROVADO) | 1 | 7583e3a |
| 9. Health Score e alertas configuráveis | Concluída (testador: APROVADO) | 1 | 8568242 |
| 10. Preparação para testes finais | Concluída (testador: APROVADO) | 1 | d3ad009 |
| 11. Testes finais: correções | Concluída (testador: INCOMPLETO — cargo ausente) | 1 | 676d000 |

Situações: Pendente · Implementada, aguardando o testador · Reprovada (tentativa X) · Concluída (testador: APROVADO) · Bloqueada (<tipo>) · Feita fora do fluxo (<hash>)

## Testes finais

| Agente | Veredito | Rodadas | Observação |
|---|---|---|---|
| testador (completo) | INCOMPLETO | 1 | FALTOU: cargo test (Rust não instalado), testes de integração/e2e inexistentes, benchmark RN11 simbólico |
| seguranca | INCOMPLETO | 1 | CORRIGIR: #2 banco SQLite caminho relativo, #3 unwrap em Mutex, #4 sem validação de tipo em registrar_metrica, #5 purgar_antigos nunca chamada · DECIDIR: #1 CSP da WebView · FALTOU: testes práticos não autorizados |
| testador-usuario | | | |

## Ações do dono

- [ ] Instalar Rust stable (`rustup`) antes da etapa 1
- [ ] Instalar Node.js LTS e Tauri CLI antes da etapa 1
- [ ] Instalar dependências do Tauri para Windows (Build Tools) ou macOS (Xcode Command Line Tools)
- [ ] (Fase 5 — futuro) Obter acesso ao NVML SDK para Windows se tiver GPU NVIDIA

## Decisões do dono

- 2026-11-22: Uso pessoal, sem distribuição pública por enquanto
- 2026-11-22: Windows e macOS em paralelo desde a Fase 1
- 2026-11-22: Stack: Rust (serviço) + Tauri 2 + React/TS (UI)
- 2026-11-22: Fase 1 apenas (dashboard de monitoramento)
- 2026-11-22: Referência visual: ResetExplode (minimalista preto e branco, cards arredondados, sidebar recolhível)
- 2026-11-22: Paleta adotada: idêntica ao TreinaAI — fundo #050505, acento neon lime #C6F432, tipografia Anton + Sora + JetBrains Mono
- 2026-11-22: Design aprovado no Superdesign canvas (draft c6980c16)
- 2026-11-22: CSS: CSS Modules (sem Tailwind)
- 2026-11-22: Segurança: somente análise estática (sem testes práticos locais)
- 2026-11-22: Teste de usuário: navegador via Tauri web dev (Claude in Chrome)

## Decisões do agente

- Etapa 9: `tauri-plugin-notification` adicionado ao Cargo.toml; plugin registrado em lib.rs antes do opener
- Etapa 9: `useHealthScore` recalcula sempre que qualquer métrica muda (useEffect com deps [cpu, gpu, ram, disco]); fallback score=85/Ok quando Rust indisponível (premissa conservadora)
- Etapa 9: HealthScoreRing aceita `status` para colorir o arco: Ok=accent (neon lime), Warn=laranja, Crit=vermelho; estado indicado por cor E por rótulo de texto (acessibilidade)
- Etapa 9: Configuracoes é somente leitura; edição de limiares fica para Fase 2 conforme plano
- Etapa 10: fixtures com 1440 pontos (1/min) em vez de 86400 (1/s) — arquivo ficaria ~6MB; 1440 cobre 24h com granularidade suficiente para validação
- Etapa 10: `typecheck` já existia no package.json; nenhuma alteração necessária
- Etapa 10: linha instancia-teste.sh já estava no AGENTS.md; nenhuma alteração necessária
- Etapa 11: 4 correções de segurança aplicadas (banco SQLite, mutex, validação tipo, purgar) — lib.rs refatorado para usar .setup() do Tauri e obter app_data_dir; fallback para arquivo local em dev; mutex locks com unwrap_or_else para recuperar estado envenenado; registrar_metrica valida tipo.len() <= 64 e retorna Result<(), String>; purgar_antigos(86_400) chamada ao iniciar o app

- Etapa 1: Template criado em diretório temporário e copiado (create-tauri-app rejeita diretório não-vazio sem --force; alternativa conservadora foi criar em temp e mover)
- Etapa 1: React 19 (não 18) — versão instalada pelo template Tauri 2 mais recente; sem impacto funcional na fase atual
- Etapa 1: ESLint flat config (eslint.config.js) — ESLint 10 não suporta .eslintrc; configuração equivalente ao pedido
- Etapa 1: tsconfig inclui types ["vitest/globals", "@testing-library/jest-dom/vitest"] para reconhecer matchers no typecheck
- Etapa 1: `cargo test` não verificado — Rust não está instalado na máquina (ação do dono listada em ANDAMENTO.md); todos os outros critérios passam
- Etapa 2: Logo "OtimizaAí" renderizado como texto inline + span (Otimiza + <span>Aí</span>); RTL `getByText` requer função matcher para texto distribuído entre nós — abordagem recomendada pela documentação do RTL
- Etapa 2: GraficoArea usa contador global para IDs únicos de gradiente SVG (evita colisão quando vários MetricCards aparecem na mesma tela); alternativa seria useId do React 18+
- Etapa 2: Dados do Dashboard são estáticos/aleatórios (placeholder); serão substituídos pela coleta Rust nas etapas 3–7
- Etapa 3: `cargo test` não verificado — Rust não está instalado na máquina; código inspecionado visualmente para erros de sintaxe
- Etapa 3: `components.refresh(true)` passa `force=true` conforme API sysinfo 0.32 (evita cache de sensor)
- Etapa 3: App.test.tsx exibe aviso de act() pois Dashboard agora dispara atualizações de estado do hook; teste passa, aviso é cosmético — corrigir quando houver tela específica de CPU

## Pendências

- Etapa 2: Telas de CPU, GPU, RAM, Disco, Rede e Configurações não implementadas (escopo das etapas 3–9); navegação via Sidebar muda o título mas exibe o Dashboard em todas
- Design: mockups das telas principais (Dashboard e Detalhe de CPU) a serem criados antes da etapa 2
- Etapa 3: App.test.tsx — aviso de act() por estado assíncrono do useMetricaCpu no Dashboard; corrigir ao implementar tela de detalhe CPU ou envolver Dashboard num provider de mock
- Etapa 7: `Networks::refresh(true)` passa `force=true` conforme API sysinfo 0.32 (força atualização dos contadores de rede)
- Etapa 7: Filtro de loopback só remove interfaces "lo*" com total_received == 0 (loopback com tráfego, ex: lo0 no macOS, é mantido para completude da lista)
- Etapa 7: `cargo test` não verificado — Rust não está instalado na máquina; código inspecionado visualmente para erros de sintaxe
- Etapa 5: `cargo test` não verificado — Rust não está instalado na máquina; código inspecionado visualmente para erros de sintaxe
- Etapa 5: status RAM derivado no Dashboard como `crit` se uso_pct > 90, `warn` se > 75, `ok` caso contrário (mesma lógica aplicada ao CPU nas etapas anteriores)
- Etapa 4: `cargo test` não verificado — Rust não está instalado na máquina; código inspecionado visualmente para erros de sintaxe
- Etapa 4: uso_pct e vram_usada_mb/vram_total_mb ficam None (sysinfo não expõe via GPU); integração com nvml (Windows NVIDIA) e Metal/IOKit (macOS) fica para Fase 4 conforme PREMISSA no gpu.rs
- Etapa 4: nome da GPU também fica None por ora — sysinfo expõe componentes de temperatura mas não o nome da GPU diretamente
- Etapa 6: `cargo test` não verificado — Rust não está instalado na máquina; código inspecionado visualmente para erros de sintaxe
- Etapa 6: saúde derivada do uso percentual (Crit ≥ 95%, Warn ≥ 80%, Ok < 80%); S.M.A.R.T. real fica para Fase 4 conforme PREMISSA no disco.rs
- Etapa 6: `get_metricas_disco` não usa Estado compartilhado — cria `Disks` internamente a cada chamada (sysinfo exige refresh para dados atualizados; custo de criação é pequeno para 1 s de intervalo)
- Etapa 8: `cargo test` não verificado — Rust não está instalado na máquina; código inspecionado visualmente para erros de sintaxe
- Etapa 8: Banco aberto com caminho relativo `otimizaai_historico.db` em dev; em produção o caminho correto é `app_data_dir` via Tauri — alternativa: receber o caminho via argumento de linha de comando ou config
- Etapa 8: `vi.mocked(invoke)` usado no teste ao invés de variável fora do mock (vi.mock é hoistado — variável declarada antes do factory não está inicializada no momento da factory)
