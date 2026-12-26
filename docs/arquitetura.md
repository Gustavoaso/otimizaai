# Arquitetura — OtimizaAí

Regras de negócio estão em `regras-de-negocio.md` (citadas por número).

## Stack

Tauri 2 + React 19 + TypeScript strict + Vite · Rust (stable) com `sysinfo` 0.32, `rusqlite` (bundled), `tauri-plugin-notification`, `tauri-plugin-dialog` (D-038, escolher pasta), `tauri-plugin-updater` =2.14.1 (D-086, atualização pelas Releases do GitHub, só Windows; `native-tls`, endpoint e chave pública fixos no `tauri.conf.json`, capability só `allow-check` e `allow-download-and-install`; estado em `hooks/ProvedorAtualizacao.tsx`, regras puras em `hooks/atualizacao.ts`, trava de operação em andamento e reinício em `atualizacao.rs`), `tauri-plugin-opener` 2.7.3 (D-058, abrir página oficial de driver no navegador; escopo só `opener:allow-open-url` em `capabilities/default.json`, HTTPS nos hosts da lista de `drivers/regras.rs`), `core-foundation`, `wmi` 0.18 (só Windows, GPU e VRAM do Vai rodar?, D-048), `nvml-wrapper` =0.13.0 (só Windows, D-077, temperatura, uso e VRAM da GPU NVIDIA; carrega `nvml.dll` em tempo de execução), `trash` 5.4 (só Windows) e `objc2-foundation` 0.3 (só macOS) para a lixeira da Limpeza (D-041) (só macOS) · CSS Modules · Lucide React · Vitest + React Testing Library · `cargo test`. Gráficos de área são componentes SVG próprios. Recharts está na stack, mas não está instalado. Dependência fora desta lista exige aprovação do dono, com o custo explicado.

## Estrutura

```
src/                 UI
  components/        Sidebar, Header, MetricCard, Detalhe (e regras), AreaSvg, GraficoHistorico
  screens/           Dashboard, Configuracoes, Detalhe (CPU, GPU, RAM, Disco, Rede), Otimizacoes (Otimizações e Liberar RAM, RN24a), Diagnostico (RN28)
  hooks/             useMetrica{Cpu,Gpu,Ram,Disco,Rede}, ProvedorMetricas, leitura (carregando/indisponível), useHistorico, useSerieHistorica, useHealthScore, diagnostico (regras puras de achados, RN28) + diagnostico-limiares (premissas) + useDiagnostico
  screens/Otimizacoes/AbaModoMinimo + hooks/modoMinimo (tipos espelhados de servico.rs e regras puras: padrão, o que pode marcar) + useModoMinimo: aba "Modo mínimo" (RN24d), lê na 1ª abertura; Aplicar e Desfazer sempre planejar → caixa (foco em Cancelar) → confirmar → executar (UAC); só diz "aplicado" com o resultado do backend
                     O histórico mostra os registros `modo_minimo` com nome legível; o Desfazer desses lotes leva à aba do Modo mínimo (o backend recusa desfazer pelo histórico)
  tokens/theme.ts    tokens visuais (ver visual.md)
src-tauri/src/
  coleta/            cpu, gpu, ram, disco, rede (uma coleta por módulo); coletor = leitor único e última amostra; gpu_macos = leitura pelo IOKit; nvml_leitor = GPU NVIDIA no Windows (RN14f; thread própria, cache de 10 s, mapeamento puro); adlx_leitor = GPU AMD no Windows pela ADLX (RN14f, D-078; mesma forma)
  historico/         db.rs = SQLite; gravacao.rs = tarefa de coleta, gravação e purga
  health.rs          cálculo do Health Score
  jogos/             Vai rodar? (RN26): niveis (tabela CPU/GPU), catalogo (jogos), comparar (semáforo, puro), hardware (leitura: sysinfo, WMI no Windows), comandos
  jogos/ (RN25)      benchmark (commands e medição), presentmon (checksum SHA-256 e argumentos fixos), medicao (CSV, média, 1% low), armazenamento (tabela medicoes_fps, precisão real), instalados (Steam), sha256; PresentMon vem de scripts/baixar-presentmon.sh/.ps1 e entra no instalador só no Windows (tauri.windows.conf.json)
  drivers/           Drivers só leitura (RN24c.1): regras (categoria, link oficial de lista fechada, data, seleção; puro), leitura (WMI `Win32_PnPSignedDriver`, só Windows), comandos (`get_drivers`)
  dns/               Rede, só DNS (RN24c.2, RN07): regras (lista fechada, leitura do PowerShell, pedido e linha de comando; puro), interfaces (LeitorDns, AplicadorDns, Tempo e versões falsas), elevado (processo elevado `--dns-elevado`: troca, conta 60 s, devolve sozinho; arquivos de estado e sinal na pasta temporária), servico (listar, sessão única, Manter, Voltar agora, Desfazer, decisão pela releitura), comandos (`get_dns`, `trocar_dns`, `manter_dns`, `voltar_dns`, `desfazer_dns`, `dispensar_dns`), windows (PowerShell; só Windows)
  pagefile/          Pagefile só diagnóstico (RN24c.3): regras (soma dos arquivos e percentual do pico; puro; interface `LeitorPagefile`), leitura (WMI `Win32_PageFileUsage` e `Win32_ComputerSystem`, só Windows), comandos (`get_pagefile`)
  rede_ativa/        Testes ativos de rede (RN08, RN08a, D-059, D-061): regras (mediana, jitter, perda; puro), ping (latência por conexão TCP com tokio, destino resolvido uma vez, cancelável), janelas (puro: Mbps por segundo, descarte do aquecimento, mediana, pico, teto), download (speed test D-077 com `reqwest`+`native-tls`: 4 tarefas tokio com o mesmo cliente, GETs repetidos de 25 MB, janelas de 1 s por ~10 s com o 1º descartado, teto de 2 GB, evento `download-progresso` por segundo, sem seguir redirecionamento, erro HTTP/sem rede = indisponível, cancelável), comandos (`testar_ping` e `testar_download` só com `consentimento: true`; destinos, amostras, teto e prazos fixos no Rust; um teste por vez sob o mesmo lock; `cancelar_ping`/`cancelar_download`). Resultado só na tela, sem histórico, sem relação com o rollback da RN07
  otimizacoes/modo_minimo/   Modo mínimo de processos (RN24d, D-080), segue o desenho do Avançado: itens (lista fechada de serviços, leitura do `Start`; puro), elevacao (processo elevado `--modo-minimo-elevado`: muda o `Start`, devolve o que já escreveu se falhar e depois para o serviço que roda ou, no Desfazer, inicia o que rodava; D-085), servicos (interface `ServicosWindows` sobre o `sc.exe`, leitura do estado e decisões puras; falsa nos testes), servico (listar, plano, confirmar, executar com releitura, Desfazer de `Start` e `DelayedAutoStart`), comandos (`get_modo_minimo`, `planejar_modo_minimo`, `planejar_desfazer_modo_minimo`, `confirmar_plano_modo_minimo`, `executar_plano_modo_minimo`, `get_fase_modo_minimo`), windows (PowerShell e `sc.exe`; só Windows). Reusa o registro da máquina, a trava única e o registro de otimizações (`TipoRegistro::ModoMinimo`)
                             D-082 (RN24d.1 e .6): lista no alcance do Atlas OS (14 itens; só serviços, sem drivers) e o ajuste `svchost_juntar` (`SvcHostSplitDisable`=1 nos serviços da lista que seguem ligados, registro próprio, Desfazer restaura ou apaga). O Desfazer junta todos os registros desfazíveis do item (vale o mais novo por serviço); o script elevado repassa o código de saída (10 + 0/1/2) para a tela dizer o motivo
  tema.rs            escolha de tema (RN19): Escuro, Claro ou Sistema, guardada na tabela `configuracao`
  lib.rs             estado compartilhado e commands Tauri
scripts/instancia-teste.sh   sobe/derruba instância de teste com fixtures
src-tauri/tests/fixtures/    dados fictícios (1440 pontos, 1/min, 24 h)
```

## Fluxo de dados

- A UI consulta o Rust por **commands** Tauri (`get_metricas_*`, `get_historico`, `calcular_health_score`), com polling por hook (RN01). Não há eventos Tauri de coleta.
- Uma thread no Rust (`historico/gravacao.rs`), iniciada com o app, coleta a cada 1 s e grava o histórico, sem depender do foco da janela. É a única leitora dos sensores (`coleta/coletor.rs`); `get_metricas_*` devolve a última amostra (só lê se ainda não houver nenhuma). Fechar o app encerra a coleta. Pânico na thread é capturado e a coleta recomeça após 5 s com um coletor novo (por isso o release não usa `panic = "abort"`).
- Os hooks de coleta rodam uma única vez, no `ProvedorMetricas` (acima das telas): trocar de tela não duplica polling. A UI não grava histórico.
- Tipos gravados: `cpu_uso`, `cpu_temp`, `gpu_uso`, `gpu_temp` (só se o sistema entregar), `ram_uso`, `disco_uso` (maior volume), `rede_down_mbps`, `rede_up_mbps` (interface mais ativa).
- Gráficos de 5 min das telas de detalhe releem `get_historico` a cada 5 s. Argumentos de command vão em camelCase (`ultimosSegundos`).
- `down_bps`/`up_bps` são bytes por segundo (diferença dividida pelo tempo decorrido); Mbps = x 8 / 1 000 000.
- Estado compartilhado (`EstadoColeta`): o `Coletor` (`System`, `Components`, estado de rede, estado de disco e última amostra) e a conexão SQLite, cada um em um `Mutex`. Lock com `unwrap_or_else(|e| e.into_inner())` para sobreviver a pânico em outra thread.
- Disco reaproveita a lista (`EstadoDisco`): no macOS o espaço livre é lido em toda coleta, e a parcela liberável pelo sistema (cara de consultar) só quando a lista é refeita, a cada 60 s ou quando muda `/Volumes`; nos demais sistemas a lista é refeita sempre.
- CPU e GPU atualizam só o sensor de temperatura que usam, não todos.
- Banco em WAL com `synchronous = NORMAL`: queda de energia pode perder os últimos pontos.
- Histórico: tabela `metricas` (id, timestamp, tipo, valor) em `app_data_dir()/otimizaai_historico.db`. Sem a pasta de dados, o banco fica na pasta temporária do sistema; se não abrir, fica só em memória e a tela avisa (RN16). `purgar_antigos(86_400)` roda ao iniciar o app e a cada 10 min com ele aberto (RN02).
- Tema (RN19): commands `get_tema`/`salvar_tema`; a UI lê ao abrir (`ProvedorTema`) e liga `data-tema` no `<html>`. "Sistema" é resolvido na UI por `prefers-color-scheme`. As cores são variáveis CSS em `styles/globals.css`, espelhadas em `tokens/theme.ts` (um teste confere).
- Diagnóstico (RN28): `useDiagnostico` relê `get_historico` (cpu_uso, cpu_temp, gpu_uso, gpu_temp, ram_uso) a cada 60 s, junta com a leitura atual (swap, maior volume, coleta) e chama `analisar` (puro, `hooks/diagnostico.ts`). Os maiores consumidores de RAM vêm de `get_consumidores_ram` (só leitura, não grava a visão de `fechar_programas`; D-072`, só quando há achado de RAM. Etapa 3: a cada tick também lê `get_historico_horas` só para `cpu_uso` e `ram_uso`, uma chamada após a outra (sem sobrepor ticks), para os gráficos de 24 h e para a janela de 24 h, que analisa tendências em `hooks/diagnostico-tendencias.ts` (puro). O command é assíncrono (`spawn_blocking`) e só lê. Gráficos em SVG próprio, como `AreaSvg` (a Recharts do stack não está instalada e dependência nova pede aprovação).
- Health Score: `health.rs`, command `calcular_health_score`; o hook recalcula quando CPU/GPU/RAM/Disco mudam. Sem as leituras de CPU, RAM e disco, ou se o cálculo falhar, não há score: a tela diz "Carregando…" ou "Indisponível". Estado exibido por cor e texto (RN13).
- Alertas (RN17): a decisão e o texto ficam em `alertas.rs` (puro, com os limites "Crit" repetidos de `regras-detalhe.ts`; um teste acusa divergência). A thread de coleta envia pelo `tauri-plugin-notification`, então funciona com a janela oculta; a UI não envia notificação.

## Limitações atuais

- GPU no Windows (D-077): `nvml_leitor` lê temperatura, uso, VRAM e nome pela NVML (`nvml-wrapper`, `nvml.dll` carregada em tempo de execução, só placa NVIDIA, sem administrador) numa thread própria; `gpu::coletar` só lê o último resultado guardado e o aplica sobre a leitura base (WMI para o uso, RN14b). Sem NVIDIA, a temperatura fica `None` com motivo `sem_nvidia`.
- GPU AMD no Windows (D-078): `adlx_leitor` carrega `amdadlx64.dll` por `LoadLibraryExW`, abre uma sessão ADLX numa thread própria (como o `nvml_leitor`) e lê nome, uso, temperatura e VRAM; `gpu::coletar` só a usa quando a NVML não entregou dados. O FFI (vtables `#[repr(C)]` copiadas dos headers da AMD) fica em `cfg(windows)`; a interpretação dos valores é pura e testada em qualquer sistema.
- GPU: no macOS, uso e nome vêm do IOKit (`IOAccelerator`: `PerformanceStatistics."Device Utilization %"` e `model`), sem abrir processo (RN11); nos demais sistemas ficam `None`. VRAM e clocks ficam `None` (memória unificada não é VRAM).
- Sensores com administrador (D-090, D-092, RN30, em construção): `sensores-helper/` (projeto .NET com o LibreHardwareMonitor, publicado autocontido) grava JSON de temperaturas em `%ProgramData%\OtimizaAi\sensores\sensores.json` (pasta criada por ele, elevado, com permissões só de administrador para escrita). O instalador NSIS (`src-tauri/instalador-hooks.nsh`, `bundle.windows.nsis.installerHooks`) registra a tarefa agendada `OtimizaAi-Sensores` (privilégio alto, sob demanda) e a desinstalação a remove. O módulo Rust `coleta/sensores_helper.rs` dispara a tarefa ao abrir o app (`schtasks /run`, sem UAC), lê o arquivo numa thread própria com validade de 10 s (como RN14b) e a coleta de 1 s só lê o guardado (RN11); a UI só mostra o estado. O auxiliar encerra sozinho quando o app deixa de existir. Só vale com o app em Program Files (instalação perMachine; instalador e atualizações pedem UAC). Sem o auxiliar, nada muda.
- S.M.A.R.T. é derivado do % de uso (Crit ≥ 95, Warn ≥ 80). Real na Fase 4, como a GPU fora do macOS.
- Temperatura via `sysinfo::Components`, melhor esforço; ausente vira "Indisponível" no Dashboard, no rodapé e nas telas de detalhe.
- Rede: loopback (`lo`, `lo0`, `Loopback Pseudo-Interface 1`) só é filtrado sem tráfego recebido. A lista de interfaces é relida a cada coleta.
- Janela do WebView sem CSP (`"csp": null` em `tauri.conf.json`), por decisão do dono (D-011). Por isso a capa do Steam (D-050) carrega sem liberação; se a CSP for endurecida, liberar só `img-src https://cdn.cloudflare.steamstatic.com`.
- Segurança: ações que exigem administrador pedem a permissão ao sistema e rodam num processo elevado com lista fechada de ações tipadas; os comandos da UI recebem só o id de um plano gerado pelo backend, nunca PID, caminho ou comando livre (D-035).

## Verificação

| O quê | Comando |
|---|---|
| Tipos | `npm run typecheck` |
| Lint | `npm run lint` |
| Testes UI | `npm test` |
| Consumo (RN11) | Opcional, só macOS: com o `.app` aberto e visível, `python3 -I scripts/medir-consumo.py 60` |
| Testes Rust | `cargo test` em `src-tauri/` (exige Rust instalado) |
| Instância de teste | `scripts/instancia-teste.sh subir\|derrubar` (porta 1421, só front-end em modo web) |

Gate do harness (`.claude/dod.json`): typecheck, lint e `npm test`.

Pré-requisitos: Rust stable, Node LTS, Tauri CLI; Windows: C++ Build Tools + WebView2; macOS: Xcode Command Line Tools.
