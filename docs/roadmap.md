# Roadmap — OtimizaAí

> O que cada fase entrega está em `regras-de-negocio.md` (seção Fases). Aqui ficam a situação e as tarefas de cada fase.

## Onde parei
- **Último:** 2026-12-17 · Diagnóstico etapa 3: janela de 24 h, tendências e gráficos por hora (7ff02d6, 47cd71f, D-068); revisor APROVADO na 2ª tentativa (hora parcial), testador APROVADO (cargo 493, UI 534); tela não aberta no app; antes: Diagnóstico etapa 2: agregação de 24 h por hora no banco (025845f, D-067); revisor e testador APROVADOS (cargo 489, UI 495); antes: Diagnóstico: análise só no tick de 60 s e "Tudo certo" sem temperatura quando falta sensor (a9ceb36); revisor e testador APROVADOS (UI 493, cargo 482); antes: Diagnóstico etapa 1: tela com achados ao vivo (86633f8, D-065, D-066); revisor e testador APROVADOS (cargo 482, UI 491); antes: Speed test de download com consentimento (21f8138, 5f13eb9, D-061, D-062); revisor e testador APROVADOS (cargo 482, UI 456, tipos e lint ok); antes: ping/jitter (ac13a99, D-060).
- **Bloqueado:** —
- **Próximo:** Fase 2: diagnóstico inteligente (D-063; etapa 3: tendências e gráficos de 24 h) e benchmarks. Pendente: conferir o speed test contra a Cloudflare e no Windows/macOS (o app não foi aberto); RN24c: VM Windows 10/11 (drivers, DNS, pagefile, abertura do link).

## Fases
| Fase | Situação | Entrega |
|---|---|---|
| 1 | feita | monitoramento, histórico, Health Score, alertas |
| 2 | em andamento | limiares e tema claro feitos; faltam diagnóstico inteligente e benchmarks (speed test e ping/jitter feitos) |
| 3 | **próxima** | otimizações de software e de rede |
| 4 | a fazer | drivers, GPU e S.M.A.R.T. reais, temperaturas sem drivers |
| 5 | a fazer | overclock/undervolt |
| Futuro | a fazer | overlay estilo RTSS (auto-update feito no Windows, RN29) |

## Agora
- [teste] Conferir no Windows do dono (lote junto): GPU AMD, NVIDIA, CPU, speed test. No Mac: volumes APFS juntados em um só (a27ae05) e logo no tema claro (d97dcb0).
- [melhoria] Swap com estado Normal/Atenção/Crítico: falta o dono definir as faixas (RN13 não tem limite de swap).
- [melhoria] GPU AMD no Windows pela ADLX (2db0f54, D-078; cargo 583 e UI verdes no Linux): uso, temperatura, VRAM e nome sem administrador. Falta conferir no Windows do dono (placa AMD) se a tela da GPU voltou a mostrar valores; o código da ADLX só compila e roda no Windows.
- [bug] CPU e GPU no Windows, 2ª rodada (f8f76ae, 6ad6b77, 3b813bb; revisor APROVADO na 2ª tentativa, testador APROVADO: UI 592, cargo 541): CPU em 0% cravado (PDH do sysinfo não entrega nesse Windows) ganhou leitura alternativa por WMI após 10 amostras zeradas e nunca mais mostra 0% inventado; uso da GPU por WMI em thread própria, com erro técnico visível na tela e no `otimizaai.log`; leitura vale 10 s. A causa real do erro do WMI só se conhece abrindo o build no Windows do dono. Falta: temperatura da GPU NVIDIA (`nvml-wrapper`, N3, aguardando ok do dono); se o WMI da CPU também falhar, `GetSystemTimes` exige a crate `windows` (N3); botão "Ativar leitura de sensores"; motivo no Dashboard e na Sidebar (novo visual).
- [bug] Rede: adaptador principal corrigido (2dbc91d) e speed test com 4 conexões, aquecimento e teto de 2 GB (564a9a7, D-077). Falta conferir no Windows.
- [bug] Limpeza de disco "não funciona" (o dono não detalhou): descobrir se não lista nada, dá erro ao limpar ou limpa pouco. Causas prováveis (sem o erro real): pasta inteira recusada se tiver mídia ou arquivo em uso, idade > 7 dias esvazia o plano sem explicar (`limpeza/regras.rs:30-36`, `plano.rs:36-43`), lixeira O(n²) nunca testada no Windows (`lixeira.rs`). Aguarda o dono dizer o que aparece.
- [melhoria] Liberar RAM: botão Reabrir removido (214fea2, D-077).
- [melhoria] Vai rodar?: não cobre todos os jogos e não mostra FPS. Ampliar o catálogo e mostrar faixa de FPS como estimativa por GPU, sempre rotulada (RN26 só aceita FPS medido como dado curado).
- [melhoria] Explorar disco: descrição de cada pasta (o que é, o que faz, se pode apagar e o que afeta); pasta desconhecida fica como "não sei, não apague". Precisa de catálogo curado.
- [funcionalidade nova] Modo mínimo de processos (RN24d, D-080): backend no alcance do Atlas com SvcHostSplitDisable (77f9d87, D-082; antes 52d31cc; revisor APROVADO; cargo test 625+3 ok no desenvolvedor, não reconferido pelo testador por disco cheio; `cfg(windows)` nunca compilado nem testado em VM); tela feita (39fe46d, testador APROVADO, UI 655; app não aberto, contrato com o Rust só lido); falta conferir no Windows. Medir `SvcHostSplitDisable` em VM antes de decidir.
- [visual] Migrar o app para a direção "Instrumento" (D-074): etapa 2b feita: nota contínua e vazão de disco (456bec4, D-088; testador APROVADO); sensores com administrador feitos na etapa 2a (D-090, RN30; código em 91970a8, 64bbb28, 89f0eaf, 66890ab; revisor APROVADO na 2ª tentativa; falta testar numa VM Windows, conferir driver e licenças em `sensores-helper/LICENCAS.txt` e botão no Detalhe da CPU); mínimo por hora na aba 24 h feito (6160e04, D-091; sem período anterior, por decisão do dono); etapa 1 feita (tokens em 3 camadas e Plex local, 7013b19 e 5eeda45, D-079); etapa 2 feita (Sidebar e Visão Geral idênticas ao mockup, D-087), exceto o botão "Ativar leitura de sensores" (sem ação no app, a decidir); etapa 3: Detalhe da CPU feito idêntico ao mockup (D-089); faltam GPU, RAM, Disco e Rede (sem mockup R2) e demais telas. Referência: `docs/mockups/redesign2-r2-2026-12-20.html`.
- [fase 3] Onda 1, código pela Variação A (D-037), uma tela por etapa: 1) ~~Explorar disco~~ (feito), 2) ~~Limpeza~~ (feita), 3) ~~Otimizações com perfis~~ (feita; Avançado fica de fora), 4) Benchmark de FPS e "Vai rodar?": 4a ~~Vai rodar?~~ (feita, 7156af4, testador APROVADO; falta conferir no Windows real a leitura de GPU e disco e o visual), 4b ~~Benchmark de FPS~~ (feito, 7c979bd, revisor e testador APROVADOS; falta conferir no Windows real a execução do PresentMon, o instalador e a Steam; gráfico ao vivo e teste de integração feitos em a4d1949, revisor e testador APROVADOS, tela não aberta no app; faltam faixas de FPS curadas, que só entram com medição própria no Windows (RN26), e Epic).

- [fase 2] Diagnóstico inteligente (D-063, D-064 variação A): 0) ~~mockup~~ (feito), 1) ~~achados ao vivo e 5 a 60 min (RAM, CPU, temperatura, disco, sem dados)~~ (feita, 86633f8, RN28, revisor e testador APROVADOS; tela não aberta no app), 2) ~~agregação de 24 h no banco~~ (feita, 025845f), 3) ~~tendências e causas prováveis~~ (feita, 7ff02d6 e 47cd71f, D-068).

- [diagnóstico] Feitos (revisor e testador APROVADOS): fa35616 testes de `useDiagnostico`, timeout de 10 s nas horas, `textoDuracao`; 2de9536 `get_consumidores_ram` só de leitura e gatilho pelo menor entre o fixo e o Crítico configurado (D-072); 8d04576 carga alta da causa de temperatura pelo gatilho de CPU e sem 2ª consulta após o timeout. f4c248a teste direto de `diagnostico-limiares.ts`. Abertos: o teste de resposta tardia não prova a flag (quem prova é o de `ram_uso`). Conferir a tela aberta (escuro/claro, 800x600).

- [diagnóstico] Etapa 3: conferir a tela aberta (escuro/claro, 800x600).

## Fase 1 · feita
Pendências de teste:
- [teste] No Mac e no Windows: compilar, rodar os testes de macOS, `Db::abrir` no Windows e telas em 800x600.
- [teste] `testador-usuario` (nunca rodou) e teste de ponta a ponta coleta → tela.
- [teste] No Windows, com VPN ligada: o sysinfo pode omitir interface sem endereço físico.
- [teste] Leitura de GPU em Mac Intel ou com duas GPUs não conferida (nome e escolha do acelerador).
- [teste] No Mac, com a janela oculta por alguns minutos, conferir um ponto por segundo no banco (App Nap) e que o app abre.

Feito:
- 2026-12-12 · texto de erro da coleta (Dashboard e detalhes) diz que ela tenta de novo sozinha e só pede reabrir após cerca de 1 min · UI 99, tipos e lint ok.
- 2026-12-11 · coleta recomeça após leitura travada sem pânico (7e41edd) · testador rápido APROVADO: cargo 67, UI 99, tipos e lint ok.
- 2026-12-10 · loopback pelo nome exato e interfaces novas na rede (5171022) · testador rápido APROVADO: cargo 65.
- 2026-12-10 · endurecimento: dependências, `opener` e `greet` removidos (146c6af) · seguranca sem CORRIGIR (INCOMPLETO: sem testes práticos).
- 2026-12-10 · coleta recomeça após pânico (66f505f); testes de coleta e histórico (b19e108); 800x600 (db6f6ac) · testador completo APROVADO.
- 2026-12-09 · notificação nativa em Crítico, RN17 (64d2717) · testador APROVADO.
- 2026-12-09 · aviso na tela quando o banco não abre (57a4301) · testador APROVADO.
- 2026-11-22 · Etapas 1–10 aprovadas pelo testador: fundação (465a97f), dashboard e tema (511bd11), coleta CPU (b2fbc1f), GPU (292e5b3), RAM (9f4cbe9), disco (896c44a), rede (7e1a8e1), histórico SQLite (7583e3a), Health Score e alertas (8568242), preparação dos testes finais (d3ad009).
- Etapa 11 (676d000): 4 correções de segurança (caminho do banco, `unwrap` em Mutex, validação de `tipo`, purge ao iniciar). Testador finalizou INCOMPLETO por falta do `cargo`.
- 2026-11-26 · Rust instalado (rustc/cargo 1.100.0); código ajustado ao `sysinfo` 0.32 e teste de Health Score corrigido (509f885). Testador rápido APROVADO: cargo 22, UI 30, tipos e lint ok.
- 2026-12-05 · App fechava na primeira abertura (pasta do banco não existia), corrigido (40ade14). Testador rápido APROVADO: cargo 24, UI 30, tipos e lint ok.
- 2026-12-05 · Telas de detalhe com gráficos de 5 min; corrigidos histórico vazio e Mbps (0b7bceb, 7e7c23e). Revisor e testador APROVADOS na 2ª tentativa: UI 68, cargo 26.
- 2026-12-05 · Valores inventados removidos da tela; estado escrito nos cards (0be50c2, 1cdce55). Revisor e testador APROVADOS na 2ª tentativa: UI 86, cargo 26.
- 2026-12-05 · GPU lida pelo IOKit no macOS (66d81f9). Revisor e testador APROVADOS: UI 86, cargo 31.
- 2026-12-09 · Coleta e histórico movidos para o Rust (3f16e0f). Revisor e testador APROVADOS: UI 82, cargo 38, tipos e lint ok.
- 2026-12-09 · Card de RAM com o mesmo limiar do detalhe; curva dos cards interrompida em falha da coleta (ca970e7). Testador APROVADO: UI 94, tipos e lint ok.
- 2026-12-09 · Leitura velha deixa de aparecer como atual (0cffc74). Testador: 40 cargo ok, INCOMPLETO só por falta do `clippy`; UI 94, tipos e lint rodados pelo desenvolvedor.

## Fase 2 · em andamento
A fazer:
- Speed test com consentimento (RN08a, D-059): `reqwest` fixado, ler Termos da Cloudflare antes, botão e card "Último teste" do mockup A; teste de desmontagem e de `usePing.ts`.
- Diagnóstico inteligente e benchmarks.

Feito:
- 2026-12-16 · Ping/jitter por TCP com diálogo de consentimento a cada teste, etapas 1 e 2 (ac13a99, D-059, D-060) · revisor e testador rápido APROVADOS: cargo 468, UI 447, tipos e lint ok. Não testado com o app aberto nem contra a Cloudflare real; sem contagem ao vivo de amostras.
- 2026-12-12 · tema claro Console com Escuro/Claro/Sistema, guardado no banco (1b54ee3) · revisor e testador rápido APROVADOS: cargo 87, UI 173, tipos e lint ok. Visual não conferido com o app aberto.
- 2026-12-12 · limiar Crítico editável em Configurações, guardado no banco (bd6f2b0) · revisor e testador rápido APROVADOS: cargo 82, UI 117, tipos e lint ok. Tela não aberta no app.

## Feito (Fase 3)
- 2026-12-16 · `tauri-plugin-opener` nos Drivers (0544ac3, D-058) · revisor e testador rápido APROVADOS: cargo 454, UI 438, tipos e lint ok. Abertura real no navegador e o escopo em execução não testados (sem Windows nem navegador); falta conferir as 4 URLs dos fabricantes no navegador e testar `useDrivers` (sem teste próprio). A lista de hosts está em três lugares (`LINKS`, `HOSTS_OFICIAIS`, capability), com dois testes que acusam divergência.
- 2026-12-16 · Pagefile só diagnóstico, etapa 3 da RN24c (0295111, D-057) · testador rápido APROVADO (sem revisor: só leitura, sem administrador): cargo 453, UI 432, tipos e lint ok. Leitura WMI (`Win32_PageFileUsage`, `AutomaticManagedPagefile`) não compilada nem testada no Windows; pico "desde a última inicialização" a conferir; tela não aberta no app. Sem teste próprio do hook `usePagefile`. Fora do Windows aparecem três avisos (Drivers, DNS, Pagefile) em vez do aviso único do mockup: unificar com o designer.
- 2026-12-16 · DNS com Manter ou voltar, etapa 2 da RN24c (dff14bf, D-056) · revisor e testador rápido APROVADOS: cargo 442, UI 422, tipos e lint ok. `dns/windows.rs` (PowerShell, UAC) não compilado nem rodado (sem Windows; `cargo check --target x86_64-pc-windows-msvc` pendente de liberação); tela não aberta no app. A conferir em VM Windows 10/11: cmdlets, JSON com um só adaptador, UAC cancelado (223), processo elevado sobrevive ao fechar o app, `%TEMP%` com outro administrador. Sugestões do revisor ficam para depois: IPv6 manual perdido ao desfazer, relógio monotônico na contagem, `get_dns` a cada 1 s sem trava de chamada em voo.
- 2026-12-16 · Drivers só leitura, etapa 1 da RN24c (7841a65, 9dbb05e) · revisor APROVADO na 2ª tentativa (link sem plugin), testador rápido APROVADO: cargo 404, UI 405, tipos e lint ok. Leitura WMI não compilada nem testada no Windows; falta decidir `tauri-plugin-opener` para abrir o link e testar `useDrivers`.
- 2026-12-14 · Avançado com administrador, RN24b/D-046 (0095adf Rust, 6bbb6e8 e f6a17c3 tela) · revisor APROVADO (tela na 2ª tentativa: Desfazer após aplicação parcial), testador rápido APROVADO: cargo 304, UI 349. Rede do Avançado fica para a parte seguinte.
- 2026-12-14 · Otimizações e Liberar RAM, etapa 3 da Onda 1 (Rust b89c6c9 e a900047; tela b98942a e 7e20480, D-045) · revisor e testador rápido APROVADOS na 2ª tentativa em cada parte: cargo 256, UI 331, tipos e lint ok. Código de Windows/Mac não compilado e tela não aberta no app.
- 2026-12-13 · Explorar disco, etapa 1 da Onda 1 (2a41583, D-040) · revisor e testador rápido APROVADOS na 2ª tentativa: cargo 115, UI 213, tipos e lint ok. Tela não aberta no app.

## Fase 3 · próxima
Pesquisa feita (D-035). Falta: regras de detalhe, mockups e código, por onda.
- **Onda 1 (sem administrador):** Explorar disco (lista e mapa), sugestões de limpeza, limpeza com lixeira e Desfazer, limpeza automática com confirmação, liberar RAM (fechar processos escolhidos), diagnóstico de memória, apps de inicialização, efeitos visuais.
- **Onda 2 (jogos e Windows):** benchmark de FPS jogando (PresentMon), modo jogo, Game Mode/energia/GPU preferida, diagnóstico de gargalo, detectar e recomendar (Hz do monitor, RAM em canal único, jogo em HDD, rede), detecção de drivers.
- **Onda 3 (administrador):** ajustes de registro, serviços e tarefas, energia avançada, rede (DNS, MTU, Nagle) com rollback de 60 s (RN07), itens de segurança com aviso, atualização de drivers (RN10), pagefile.
- **Benchmark e "Vai rodar?" (RN25, RN26):** 1) detectar jogos Steam e Epic, benchmark guiado com PresentMon (Windows), catálogo de ~5 jogos verificados; 2) comparador de requisitos com semáforo; 3) disparo automático onde o comando do jogo for comprovado; 4) faixa de FPS para lista curada com autocalibração.

## Fase 4 · a fazer
- Drivers, GPU e S.M.A.R.T. reais; temperaturas sem drivers.

## Fase 5 · a fazer
- Overclock/undervolt, só se hardware e SO permitirem (RN09).

## Design e acertos
Mexer só depois da Fase 3 (pedido do dono, 2026-12-12), exceto o logo, que é defeito do tema claro.
- [visual] Rodapé da sidebar ("CPU T / GPU T / CPU % / GPU %") colado na borda, rótulos cortados e crípticos; repete o que há nos cards.
- [visual] Tooltip dos gráficos aparece parado sobre a linha em todas as telas; confirmar se era o mouse. Mancha branca no canto inferior direito da tela GPU: confirmar se é artefato do print.
- [melhoria] Health Score explicado: dizer o que puxa a nota (ex.: Disco 98% e RAM 78%) e o que fazer. Mockup do designer antes do código.
- [melhoria] Muitos campos "Indisponível" (CPU 4, GPU 5, Disco 5): juntar numa linha ("Não disponível neste Mac: …") ou esconder até a Fase 4.
- [melhoria] Swap em 89% sem estado: mostrar Normal, Atenção ou Crítico com texto (RN13).
- [melhoria] Núcleos da CPU em "Crítico" enquanto o total está em "Atenção" (76%): rever o limiar por núcleo.
- [visual] Visão Geral deixa cerca de um quarto da tela vazio; usar com alertas ativos ou resumo. Temperatura repetida (card de CPU, card de Temperatura e sidebar).
- [visual] Detalhes: "8 físicos / 8 lógicos" quebra em duas linhas; barra de título do macOS fica cinza claro em qualquer tema; card de Disco mostra "223 GB" (usado) ao lado de "Total 228 GB" sem dizer que é o usado.
- [visual] Conferir ainda no app aberto: Configurações (seletor de tema, Sistema, persistência após reabrir) e Rede.
- [melhoria] Evitar o flash escuro ao abrir com tema Claro (guardar a escolha também em `localStorage`).
- [melhoria] Borda dos controles no escuro (`#3A3A3A`, 1,6:1) abaixo de 3:1.
- [visual] Card de Rede mostra "MBPS": a fonte de destaque (Anton) é toda em caixa-alta e põe a unidade em maiúsculas. Mostrar a unidade menor e em caixa mista. Revisar também o texto de falha do banco em `GraficoHistorico.tsx`.

## Dívida técnica
- [teste] GPU no Windows: medir o tempo da consulta WMI (roda no ciclo de 1 s com o lock do coletor, RN11) e conferir o nome do contador; engines do mesmo tipo são somados (o Gerenciador de Tarefas mostra o mais ocupado); lista de adaptadores virtuais duplicada em Rust e TS sem teste de paridade.
- [limpeza] `saude_disco` (`disco.rs`) e o campo `saude` em `useMetricaDisco.ts` ficaram sem uso.
- [ajuste] Faixas mínimas da RN18 (50% e 60 °C) são inalcançáveis: o Warn fixo (75%, 70 °C) exige Crit maior. Rever faixas ou nota.

## Esperando você
- Confirmar (D-060): prazo de 3 s por amostra (até 30 s), foco inicial do diálogo em "Cancelar", texto "10 conexões TCP".
- [teste] Avançado (0095adf, f6a17c3): numa VM Windows, compilar `windows.rs` e conferir UAC (código 1223), chaves do registro (HAGS, VBS/HVCI, mitigações, telemetria), Desfazer e a tela aberta. Pendente da tela: texto para o estado parcial; risco médio vai direto ao UAC sem caixa extra (decidir).
- [teste] Etapa 3: abrir Otimizações e Liberar RAM no app (barra de fechamento com a fase "Esperando 3 s") e compilar/testar no Windows e no Mac os trechos sob `cfg`.
- Explorar disco (2a41583): conferir com o app aberto (visual, `PROPORCAO_MAPA` do mapa) e `testador-usuario`; clippy não instalado. Sugestões do revisor: raiz que é symlink/junction para nuvem passa pelo filtro (usar `canonicalize`); `iniciar_varredura` troca o resultado antes de a nova começar.
- Confirmar (D-027): coleta recomeça 5 s após um pânico.
- Confirmar (D-029): coleta recomeça após 10 s sem ciclo concluído, mais 5 s de espera.
- Confirmar (D-031): faixas e regras de detalhe da RN18 (Warn fixo, Crit > Warn).
- Health Score: critério da nota de rede (hoje sempre 100, P03). Sem leitura, GPU (Windows) e temperatura da CPU ainda contam como 100.
- 2026-12-13 · Limpeza, etapa 2 da Onda 1 (backend 5374f3a, tela bfd18d2, D-041, D-042, D-043) · revisor e testador APROVADOS: cargo 183, UI 275, tipos e lint ok. Lixeira de Windows/macOS não compilada nem testada (testado só em Linux); tela não aberta no app.
- [teste] Limpeza: compilar e testar `limpeza/lixeira.rs` no Windows e no Mac; conferir a tela nos dois temas.
- 2026-12-13 · Limpeza: Desfazer travado durante limpeza, aviso semanal sem duplicar nem prender o banco, foco do modal (fc4b512, 34c2a35) · revisor e testador APROVADOS na 2ª tentativa: cargo 185, UI 279, tipos e lint ok.

- 2026-12-21 · visual etapa 1, fundação da direção Instrumento (7013b19, 5eeda45, D-079) · revisor APROVADO na 2ª tentativa; UI 634, tipos e lint ok; app não aberto. Pendente nas telas: aliases antigos (`--accent`, `--hero-*`, `--font-display`), `text-transform` em caixa-alta da Anton, lima fixo em `Sidebar.module.css:73`, overlay `rgba(5,8,15,.6)` fixo em Otimizacoes, DetalheRede e Limpeza.
