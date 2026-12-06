# OtimizaAí

> Instruções fixas para agentes de código. O `CLAUDE.md` só aponta para cá.

## Visão geral

App desktop multiplataforma (Windows 10/11 + macOS 12+) de monitoramento e otimização de hardware em tempo real. Uso pessoal. Coleta métricas de CPU, GPU, RAM, disco e rede a cada 1 s, exibe num dashboard com Health Score e grava histórico local de 24 h.

Fluxo `novo-projeto`. Documentação em `docs/`: [regras-de-negocio.md](docs/regras-de-negocio.md), [arquitetura.md](docs/arquitetura.md), [visual.md](docs/visual.md), [roadmap.md](docs/roadmap.md) (etapas e situação), [decisoes.md](docs/decisoes.md).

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

Nenhuma dependência fora desta lista e do `docs/arquitetura.md` sem aprovação do dono, com o custo explicado.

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
- Código UI: `src/` em `components/`, `screens/`, `hooks/`, `tokens/` (ver `docs/arquitetura.md`).
- Telas seguem `docs/visual.md` + tokens em `src/tokens/theme.ts`.
- O runner do harness faz um commit por tarefa no branch `agente/otimizaai`. Só o dono junta no branch principal.
- Regra de negócio nova vai para `docs/regras-de-negocio.md` antes de ir para o código.
- Premissas no código marcadas `// PREMISSA: <texto>`.

## Regras que não podem ser quebradas

- Nenhuma otimização aplicada sem snapshot de configuração e confirmação do usuário.
- Rollback automático de rede em 60 s sem confirmação (RN07).
- Speed test e testes ativos de rede só com consentimento explícito (RN08).
- Serviço privilegiado (IPC) separado da UI — UI não escala privilégios diretamente.
- Só dados fictícios no repositório, nos testes e no seed.
- App consome < 2% de CPU em repouso (RN11) — validar com `python3 -I scripts/medir-consumo.py` (macOS, app aberto; sai ≠ 0 se passar de 2%). Windows ainda sem validação.
- Estado nunca indicado só por cor — sempre com texto ou símbolo também (acessibilidade).
- Dados de rede: apenas metadados (processo, volume, destino) — sem captura de conteúdo de pacotes.
- Drivers instalados só de fontes oficiais com verificação de assinatura e checksum (Fase 4).
