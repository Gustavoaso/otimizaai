# OtimizaAí

App desktop de monitoramento e otimização de hardware em tempo real para Windows 10/11 e macOS 12+.

Exibe CPU, GPU, RAM, disco e rede com atualização a cada 1 segundo, Health Score geral, histórico de 24 horas e (nas próximas fases) diagnóstico de gargalos e otimizações reversíveis com medição antes/depois.

## Pré-requisitos

- Rust stable (`rustup update stable`)
- Node.js LTS
- Tauri CLI (`cargo install tauri-cli`)
- **Windows:** Microsoft C++ Build Tools (Visual Studio) + WebView2
- **macOS:** Xcode Command Line Tools

## Rodar em desenvolvimento

```sh
npm install
npm run tauri dev
```

## Testes

```sh
# Rust
cd src-tauri && cargo test

# UI
npm test
npm run typecheck
npm run lint
```

## Estrutura

```
src/                  # UI (React + TypeScript + Vite)
  tokens/             # Tokens de tema (cores, tipografia, espaçamento)
  funcionalidades/    # dashboard/, cpu/, gpu/, ram/, disco/, rede/, configuracoes/
  componentes/        # Card, Sidebar, Grafico, Badge…
src-tauri/            # Serviço Rust (Tauri backend)
  src/
    coleta/           # Módulos de coleta por plataforma
    historico/        # SQLite — séries temporais
    ipc/              # Comandos e eventos Tauri
docs/                 # PROJETO.md, VISUAL.md, PLANO.md, ANDAMENTO.md
scripts/              # instancia-teste.sh
```

## Status

Fase 1 em desenvolvimento — ver [docs/ANDAMENTO.md](docs/ANDAMENTO.md).
