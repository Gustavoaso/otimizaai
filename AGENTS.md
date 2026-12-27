# OtimizaAí

> Instruções fixas para agentes de código. O `CLAUDE.md` só aponta para cá.

## Visão geral

App desktop multiplataforma (Windows 10/11 + macOS 12+) de monitoramento e otimização de hardware em tempo real. Uso pessoal. Coleta métricas de CPU, GPU, RAM, disco e rede a cada 1 s, exibe num dashboard com Health Score e grava histórico local de 24 h.

Fluxo `novo-projeto`. Documentação em `docs/`: [regras-de-negocio.md](docs/regras-de-negocio.md), [arquitetura.md](docs/arquitetura.md), [visual.md](docs/visual.md), [roadmap.md](docs/roadmap.md) (etapas e situação), [decisoes.md](docs/decisoes.md).

## Git
Branch de trabalho: `dev`. Toda alteração, inclusive de documentação: commit no `dev` e depois `git push origin dev dev:main` (envia o `dev` e atualiza a `main`), sem perguntar e sem forçar. Se uma trava pedir aprovação, aguardar o dono.

**Entrega para teste no Windows (decisão do dono, 2026-12-23):** ao concluir o que foi pedido, sem o dono precisar agir: publicar no GitHub (`dev` e `main`), disparar `gh workflow run build-windows.yml --ref dev`, esperar terminar (`gh run watch`) e mandar ao dono o link clicável da execução (artefato `otimizaai-windows`, com o `.exe` e o instalador). Se o build falhar, mandar o link e o erro. Só vale para trabalho concluído e aprovado; não publica nada além do `dev`/`main` do repositório.

**Lançar versão (RN29, D-086):** o app instalado se atualiza sozinho pelas Releases do GitHub. Ao entregar para o dono, a versão sobe e a tag publica a Release (o dono atualiza pelo próprio app, em Configurações > Atualizações; o disparo manual do build segue gerando o artefato). Para lançar: subir a versão (mesmo número) em `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` e `package.json`, commit, `git tag vX.Y.Z`, `git push origin vX.Y.Z`. O workflow `build-windows.yml` confere se a tag bate com os 3 arquivos, assina (segredo `TAURI_SIGNING_PRIVATE_KEY`, sem senha) e publica o instalador NSIS, o `.sig` e o `latest.json`. Versão igual à anterior ou tag que não bate = o app não enxerga versão nova. A chave privada nunca entra no repositório.

## Stack

- **Serviço de coleta:** Rust (stable), crate `sysinfo` (cross-platform), `rusqlite` (SQLite), IPC via Tauri commands/events
- **UI:** Tauri 2.x + React 19 + TypeScript strict + Vite
- **Gráficos:** Recharts
- **Ícones:** Lucide React
- **Estilos:** CSS Modules
- **Testes Rust:** `cargo test` (unitários e de integração por módulo)
- **Testes UI:** Vitest + React Testing Library
- **Windows extras:** `wmi` crate para sensores de temperatura (via LibreHardwareMonitor bindings futuros)
- **Lixeira (D-041):** crate `trash` 5.4 só no Windows; `objc2-foundation` 0.3 só no macOS (código próprio, `NSFileManager`).
- **Registro do Windows (D-044):** crate `windows-registry` 0.6.1 só no Windows (ajustes da RN24a); encerrar processo com `kill` do `sysinfo`, sem a crate `windows`.
- **Abrir página oficial (D-058):** `tauri-plugin-opener` 2.7.3 (Rust, fixado) e `@tauri-apps/plugin-opener` 2.7.3 (npm, fixado). Só abre URL no navegador padrão; a capability tem apenas `opener:allow-open-url` com escopo nos hosts https da lista de `drivers/regras.rs` (www.nvidia.com, www.amd.com, www.intel.com, www.realtek.com). Sem `opener:default`, sem abrir caminho local nem `reveal`. Ao incluir fabricante novo, atualizar a lista em `src/hooks/drivers.ts` e o escopo (testes acusam divergência).
- **Speed test (D-061):** `reqwest` =0.13.5 (fixado) com `default-features = false` e só `native-tls` (TLS do sistema: schannel no Windows, Security.framework no macOS, OpenSSL no Linux). Sem `rustls`, sem `stream` (leitura em blocos com `chunk()`). Só baixa de `speed.cloudflare.com` (URL fixa no Rust, sem seguir redirecionamento).
- **GPU NVIDIA no Windows (D-077):** `nvml-wrapper` =0.13.0 (fixado; MIT ou Apache-2.0) só no Windows. Lê temperatura, uso e VRAM da placa pela NVML, sem administrador. Carrega `nvml.dll` (instalada com o driver da NVIDIA) em tempo de execução via `libloading`: não precisa do SDK da NVIDIA para compilar e, sem placa NVIDIA, o app só fica sem a leitura. Custo: duas crates a mais (`nvml-wrapper-sys`, `libloading`) e nenhum tamanho relevante no instalador. AMD e Intel seguem sem temperatura.
- **GPU AMD no Windows (D-078):** ADLX (a biblioteca do driver Adrenalin) por `LoadLibraryExW`/`GetProcAddress` de `amdadlx64.dll` em tempo de execução, declarados à mão no próprio módulo (`coleta/adlx_leitor.rs`), **sem crate nova**. Lê nome, uso, temperatura e VRAM sem administrador; sem a DLL ou sem placa AMD o app só fica sem a leitura. Os offsets de vtable vêm dos headers oficiais (github.com/GPUOpen-LibrariesAndSDKs/ADLX, `SDK/Include`), citados nos comentários.
- **Atualização automática (D-086, RN29):** `tauri-plugin-updater` =2.14.1 (Rust, `default-features = false` com `native-tls`, sem `rustls`) e `@tauri-apps/plugin-updater` 2.14.1 (npm, fixado). Só fala com `github.com` (Releases do repositório público `Gustavoaso/otimizaai`): o endpoint `https://github.com/Gustavoaso/otimizaai/releases/latest/download/latest.json` e a chave pública minisign ficam fixos em `tauri.conf.json` (`plugins.updater`); nenhuma URL vem da tela. A capability tem só `updater:allow-check` e `updater:allow-download-and-install` (sem `updater:default`). Instalador NSIS em modo `passive`. Nunca baixa nem instala sem clique; reinício por command próprio (`reiniciar_app`), sem `tauri-plugin-process`. Só Windows nesta versão. Outro endpoint exige atualizar `tauri.conf.json`, esta linha e a RN29.
- **Sensores com administrador (D-090, D-092, RN30):** LibreHardwareMonitor (MPL-2.0) só no Windows, dentro do programa auxiliar `sensores-helper/` (.NET, fora do `Cargo.toml`); carrega um driver de sensores. Liga sozinho, sem botão: o instalador NSIS (UAC do instalador = consentimento) registra a tarefa agendada `OtimizaAi-Sensores` (privilégio alto, sob demanda, sem argumentos) e a desinstalação a remove; o app só dispara `schtasks /run` com caminho completo e lê a saída em `%ProgramData%\OtimizaAi\sensores\` (pasta protegida criada pelo auxiliar). Nenhuma crate Rust nova. Licenças em `sensores-helper/LICENCAS.txt`. Versão da biblioteca fixada. O app é instalado para todos os usuários (NSIS `installMode: perMachine`, Program Files): o auxiliar elevado só roda de local gravável só por administrador, e o instalador e as atualizações pedem UAC. O instalador só registra a tarefa elevada se a instalação estiver em Program Files (senão apaga a antiga e segue sem sensores). Só conta administradora consegue iniciar a tarefa.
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

**Ambiente dos agentes (Linux):** `cargo` fica em `~/.cargo/bin` e não está no PATH do shell (usar `~/.cargo/bin/cargo` ou `export PATH="$HOME/.cargo/bin:$PATH"`). `$TMPDIR` não é definido: gravar logs em `/tmp/<pasta própria>`, nunca em `$TMPDIR/...`. Limitar o paralelismo: `cargo test -j 2` e `npm test -- --maxWorkers=2`.

**Variáveis** (`.env`, ignorado; exemplo em `.env.example`): apenas configurações locais (porta IPC, caminhos de DB). Nenhum segredo de API nesta versão.

## Forma de trabalhar

- Código Rust: `src-tauri/src/` organizado por módulo (coleta, histórico, ipc, plataforma).
- Command Tauri async que checa estado e faz `await` antes de gravá-lo verifica e grava sob o mesmo lock (sem `await` entre os dois).
- Código UI: `src/` em `components/`, `screens/`, `hooks/`, `tokens/` (ver `docs/arquitetura.md`).
- Telas seguem `docs/visual.md` + tokens em `src/tokens/theme.ts`.
- Um commit por tarefa no `dev`.
- Regra de negócio nova vai para `docs/regras-de-negocio.md` antes de ir para o código.
- Premissas no código marcadas `// PREMISSA: <texto>`.

## Regras que não podem ser quebradas

- Nenhuma otimização aplicada sem confirmação do usuário e sem guardar o valor anterior (para o Desfazer).
- Rollback automático de rede em 60 s sem confirmação (RN07).
- Speed test e testes ativos de rede só com consentimento explícito (RN08).
- Ação que exige administrador: o app pede a permissão ao sistema (UAC/administrador) e só executa ações de uma lista fechada, nunca comando livre vindo da tela (D-035).
- Dados pessoais e de teste só fictícios no repositório, nos testes e no seed. Exceção (D-036): catálogo público de jogos e de modelos de hardware (nomes, requisitos, níveis), que não é dado pessoal.
- App consome < 2% de CPU em repouso (RN11) — medição não exigida (decisão do dono); `scripts/medir-consumo.py` fica disponível.
- Estado nunca indicado só por cor — sempre com texto ou símbolo também (acessibilidade).
- Dados de rede: apenas metadados (processo, volume, destino) — sem captura de conteúdo de pacotes.
- Binário lançado com elevação fica em local gravável só por administrador (D-035).
- Drivers instalados só de fontes oficiais com verificação de assinatura e checksum (RN10).
