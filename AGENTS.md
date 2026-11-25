# OtimizaAí

> Instruções fixas para agentes de código. O `CLAUDE.md` só aponta para cá.

## Visão geral

App desktop multiplataforma (Windows 10/11 + macOS 12+) de monitoramento e otimização de hardware em tempo real. Uso pessoal. Coleta métricas de CPU, GPU, RAM, disco e rede a cada 1 s, exibe num dashboard com Health Score e grava histórico local de 24 h.

Fluxo `novo-projeto`. Documentação: [PROJETO.md](docs/PROJETO.md) (regras), [VISUAL.md](docs/VISUAL.md) (identidade), [PLANO.md](docs/PLANO.md) (etapas), [ANDAMENTO.md](docs/ANDAMENTO.md) (situação e decisões).

## Harness (Mission Control)
Branch de trabalho: `agente/otimizaai`. Estado em `_ops/state/otimizaai/`. Pipeline gerenciado pelo Mission Control (`_ops/`). Commits são feitos pelo runner — não gere mensagem de commit manualmente.

## Stack

- **Serviço de coleta:** Rust (stable), crate `sysinfo` (cross-platform), `rusqlite` (SQLite), IPC via Tauri commands/events
- **UI:** Tauri 2.x + React 19 + TypeScript strict + Vite
- **Gráficos:** Recharts
- **Ícones:** Lucide React
- **Estilos:** CSS Modules
- **Testes Rust:** `cargo test` (unitários e de integração por módulo)
- **Testes UI:** Vitest + React Testing Library
- **Windows extras:** `wmi` crate para sensores de temperatura (via LibreHardwareMonitor bindings futuros)
- **macOS extras:** IOKit bindings via `core-foundation` crate (temperaturas via powermetrics)

Nenhuma dependência fora desta lista e do `PLANO.md` sem aprovação do dono, com o custo explicado.

## Como rodar

| O quê | Comando |
|---|---|
| Instalar Rust | `rustup update stable` |
| Instalar deps Node | `npm install` (na raiz do projeto Tauri) |
| Rodar em dev | `npm run tauri dev` |
| Build release | `npm run tauri build` |
| Tipos TS | `npm run typecheck` |
| Lint | `npm run lint` |
| Testes Rust | `cargo test` (na pasta `src-tauri/`) |
| Testes UI | `npm test` |
| Instância de teste | `scripts/instancia-teste.sh subir\|derrubar` |

**Variáveis** (`.env`, ignorado; exemplo em `.env.example`): apenas configurações locais (porta IPC, caminhos de DB). Nenhum segredo de API nesta versão.

## Forma de trabalhar

- Código Rust: `src-tauri/src/` organizado por módulo (coleta, histórico, ipc, plataforma).
- Código UI: `src/` organizado por funcionalidade (dashboard, cpu, gpu, ram, disco, rede, configurações, componentes).
- Telas seguem `docs/VISUAL.md` + tokens em `src/tokens/theme.ts`.
- O runner do harness faz um commit por tarefa no branch `agente/otimizaai`. Só o dono junta no branch principal.
- Regra de negócio nova vai para `docs/PROJETO.md` antes de ir para o código.
- Premissas no código marcadas `// PREMISSA: <texto>`.

## Regras que não podem ser quebradas

- Nenhuma otimização aplicada sem snapshot de configuração e confirmação do usuário.
- Rollback automático de rede em 60 s sem confirmação (RN07).
- Speed test e testes ativos de rede só com consentimento explícito (RN08).
- Serviço privilegiado (IPC) separado da UI — UI não escala privilégios diretamente.
- Só dados fictícios no repositório, nos testes e no seed.
- App consome < 2% de CPU em repouso (RN11) — validar com benchmark de consumo nos testes.
- Estado nunca indicado só por cor — sempre com texto ou símbolo também (acessibilidade).
- Dados de rede: apenas metadados (processo, volume, destino) — sem captura de conteúdo de pacotes.
- Drivers instalados só de fontes oficiais com verificação de assinatura e checksum (Fase 4).
