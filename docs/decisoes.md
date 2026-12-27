# Decisões — OtimizaAí

> Só cresce. Uma entrada por decisão. **Quem:** dono, ou agente N1 / N2. **Afeta:** commits e arquivos que saíram dela.

## Resumo das vigentes
- Uso pessoal, Windows + macOS em paralelo, só Fase 1 (monitoramento). Stack Rust + Tauri 2 + React/TS, CSS Modules.
- Visual: paleta e tipografia do TreinaAI (fundo `#050505`, neon `#C6F432`; Anton, Sora, JetBrains Mono), sem vidro.
- Segurança só por análise estática; teste de usuário pelo navegador (Tauri web dev).
- Health Score: pesos 30/20/25/15/10, com a temperatura dentro do score da CPU (D-008).

## D-001 · 2026-11-22 · dono · aprovada
**Contexto:** escopo inicial.
**Decisão:** uso pessoal sem distribuição pública; Windows e macOS em paralelo; só a Fase 1 (dashboard de monitoramento); Rust (serviço) + Tauri 2 + React/TS; CSS Modules, sem Tailwind.
**Descartado:** Tailwind; distribuição pública.
**Afeta:** `AGENTS.md`, `docs/regras-de-negocio.md`.

## D-002 · 2026-11-22 · dono · aprovada
**Contexto:** identidade visual.
**Decisão:** referência ResetExplode; paleta e tipografia idênticas ao TreinaAI; design aprovado no Superdesign (draft c6980c16).
**Descartado:** glassmorphism.
**Afeta:** `docs/visual.md`, `src/tokens/theme.ts`.

## D-003 · 2026-11-22 · dono · aprovada
**Contexto:** como validar.
**Decisão:** segurança só com análise estática (sem testes práticos locais); teste de usuário no navegador via Tauri web dev.
**Descartado:** testes práticos de segurança; teste no app nativo.
**Afeta:** etapa de testes finais.

## D-004 · 2026-11-22 · agente N2 · premissa
**Contexto:** a Fase 1 não tem tema claro, nem limiares editáveis.
**Decisão:** Configurações somente leitura e modo claro igual ao escuro na Fase 1; revisar na Fase 2.
**Descartado:** sliders de limiar na Fase 1.
**Afeta:** `src/screens/Configuracoes/Configuracoes.tsx`.

## D-005 · 2026-11-22 · agente N2 · premissa
**Contexto:** `sysinfo` não expõe uso/VRAM/nome de GPU nem S.M.A.R.T. real.
**Decisão:** esses campos ficam `None` e a saúde do disco deriva do % de uso; versão real na Fase 4.
**Descartado:** integrar NVML/Metal agora.
**Afeta:** `coleta/gpu.rs`, `coleta/disco.rs`.

## D-006 · 2026-11-22 · agente N1 · aprovada
**Contexto:** fixtures de teste.
**Decisão:** 1440 pontos (1/min) cobrem 24 h; 86 400 pontos (1/s) dariam ~6 MB.
**Descartado:** 1 ponto por segundo.
**Afeta:** `src-tauri/tests/fixtures/metricas_sample.json`.

## D-007 · 2026-11-22 · agente N1 · aprovada
**Contexto:** erros da segurança (etapa 11).
**Decisão:** banco em `app_data_dir()` via `.setup()`; `unwrap_or_else` nos Mutex; `registrar_metrica` valida `tipo` e retorna `Result`; `purgar_antigos(86_400)` ao iniciar.
**Descartado:** caminho relativo do banco.
**Afeta:** 676d000 · `src-tauri/src/lib.rs`.

## D-008 · 2026-11-26 · dono · aprovada
**Contexto:** a RN04 (20/20/20/20/10/10 com temperatura própria) divergia do `health.rs`.
**Decisão:** vale o código: CPU 30, GPU 20, RAM 25, Disco 15, Rede 10; temperatura entra no score da CPU.
**Descartado:** reescrever o código para os pesos antigos.
**Afeta:** `docs/regras-de-negocio.md` (RN04).

## D-009 · 2026-11-26 · agente N2 · proposta
**Contexto:** `"csp": null` no `tauri.conf.json`; o dono não conhece o tema e pediu recomendação.
**Decisão:** definir uma CSP restritiva (só recursos do próprio app); item no roadmap, a ser confirmado pelo dono.
**Descartado:** manter `null`.
**Afeta:** `src-tauri/tauri.conf.json` (ainda não alterado).

## D-010 · 2026-11-26 · agente N1 · aprovada
**Contexto:** o código Rust nunca tinha compilado; `refresh(true)` não existe no `sysinfo` 0.32 e `score_warn_ram_alta` esperava valor contrário à RN04.
**Decisão:** `refresh()` sem argumento (sem atualizar o `sysinfo`, que seria dependência nova); o teste passou a usar RAM a 95% (score 75, Atenção).
**Descartado:** atualizar o `sysinfo`; manter RAM a 80% no teste (daria 88, Ok).
**Afeta:** 509f885 · `coleta/cpu.rs`, `coleta/gpu.rs`, `coleta/rede.rs`, `lib.rs`, `health.rs`.

## D-011 · 2026-12-05 · dono · aprovada
**Contexto:** proposta D-009 de CSP restritiva na WebView.
**Decisão:** não implementar CSP; `"csp": null` fica. O dono não viu ganho significativo. Substitui D-009.
**Descartado:** CSP restritiva; deixar para depois.
**Afeta:** `docs/roadmap.md`, `docs/arquitetura.md` (código sem mudança).

## D-012 · 2026-12-05 · agente N1 · aprovada
**Contexto:** o app fechava na primeira abertura porque a pasta do banco não existia.
**Decisão:** `Db::abrir` cria a pasta; se não conseguir, devolve erro com o caminho e a causa.
**Descartado:** criar a pasta no `setup` de `lib.rs` (fora do alcance do teste).
**Afeta:** 40ade14 · `src-tauri/src/historico/db.rs`.

## D-013 · 2026-12-05 · agente N2 · premissa
**Contexto:** telas de detalhe.
**Decisão:** gráfico relê o banco a cada 5 s e interrompe a linha em buracos acima de 15 s; estado Normal/Atenção/Crítico usa os limiares da tela Configurações.
**Descartado:** —
**Afeta:** 0b7bceb · `src/screens/Detalhe/`.

## D-014 · 2026-12-05 · agente N1 · aprovada
**Contexto:** defeitos achados nas telas de detalhe.
**Decisão:** rede em Mbps (bytes × 8) também no Dashboard; passam a ser gravados disco, upload e GPU (se houver); `get_historico` devolve erro e linha ilegível não é ignorada; sem gráfico de frequência e sem Recharts. Regra: command que pode falhar devolve `Result`, e mudar a unidade de uma série exige conferir a escala dos gráficos.
**Descartado:** manter MB/s no Dashboard; esconder erro como histórico vazio.
**Afeta:** 0b7bceb, 7e7c23e.

## D-015 · 2026-12-05 · agente N1 · aprovada
**Contexto:** a tela mostrava valores inventados como reais.
**Decisão:** sem leitura, "Carregando…" ou "Indisponível"; sem CPU, RAM ou disco o Health Score não mostra número; card Temperatura usa o componente mais quente; o estado aparece em texto visível (`aria-label` sozinho não conta).
**Descartado:** score 85 de reserva, curvas de exemplo, estado só por cor.
**Afeta:** 0be50c2, 1cdce55 · `Dashboard.tsx`, `Sidebar.tsx`, `MetricCard.tsx`, `docs/arquitetura.md`.

## D-016 · 2026-12-05 · dono · aprovada
**Contexto:** o uso da GPU nunca era lido e contava como saudável no Health Score.
**Decisão:** ler o uso da GPU agora (antecipado da Fase 4). No macOS, direto pelo IOKit com `core-foundation`; vale o primeiro acelerador que informa uso; fora de 0–100 é "sem leitura". No Windows continua sem leitura.
**Descartado:** abrir `ioreg` a cada segundo; crate de IOKit.
**Afeta:** 66d81f9 · `coleta/gpu.rs`, `coleta/gpu_macos.rs`.

## D-017 · 2026-12-06 · agente N2 · aprovada
**Contexto:** o teste automático do consumo (RN11) saiu da suíte e o script só imprimia números.
**Decisão:** `scripts/medir-consumo.py` reprova (código 1) acima de 2% de um núcleo ou sem linhas gravadas; a RN11 é validada por ele (macOS; Windows sem validação).
**Descartado:** validação só manual, sem critério de passa ou falha.
**Afeta:** 7e27bb6 · scripts/medir-consumo.py, AGENTS.md, docs/regras-de-negocio.md

## D-018 · 2026-12-08 · dono · aprovada
**Contexto:** commits do Mac ficaram sem envio e a `main` parada; o `AGENTS.md` ainda mandava usar o harness antigo.
**Decisão:** trabalho no `dev`; após cada trabalho aprovado, enviar o `dev` também para a `main`.
**Descartado:** branch `agente/otimizaai`; `main` atualizada só pelo dono.
**Afeta:** `AGENTS.md`, `docs/roadmap.md`

## D-019 · 2026-12-08 · dono · aprovada
**Contexto:** a trava do Mission Control barrava a atualização da `main`.
**Decisão:** toda alteração tem commit, envio do `dev` e atualização da `main`; a trava libera só esse envio padrão, em todos os projetos da VM.
**Descartado:** aprovar cada envio; merge manual.
**Afeta:** `AGENTS.md`, `_ops/policy/policy.json`

## D-020 · 2026-12-08 · dono · aprovada
**Contexto:** medição do consumo no Mac (RN11) estava pendente.
**Decisão:** a medição não é mais necessária; o item sai das pendências. A meta da RN11 continua escrita.
**Descartado:** manter o bug aberto até a medição aprovar.
**Afeta:** AGENTS.md · docs/roadmap.md

## D-021 · 2026-12-09 · dono · aprovada
**Contexto:** a gravação por `setInterval` na UI deixava buracos com a janela oculta.
**Decisão:** coleta e gravação do histórico rodam no processo Rust; a UI só lê.
**Descartado:** manter a gravação na UI.
**Afeta:** 3f16e0f · `src-tauri/src/coleta`, `src-tauri/src/historico`, `src/hooks`

## D-022 · 2026-12-09 · agente N1 · aprovada
**Contexto:** curva dos cards ligava os pontos antes e depois de uma falha da coleta.
**Decisão:** falha (ou resposta sem dispositivo, em disco e rede) vira `null` no histórico de 60 posições e interrompe a curva.
**Descartado:** guardar horários e separar trechos por intervalo.
**Afeta:** ca970e7 · src/hooks, MetricCard, Dashboard

## D-023 · 2026-12-09 · agente N2 · premissa
**Contexto:** com a coleta parada, a última amostra parecia atual.
**Decisão:** o Rust devolve erro para leitura com mais de 5 s (RN15); a primeira leitura é feita ao abrir o app.
**Descartado:** controlar a idade em cada hook; reiniciar a thread.
**Afeta:** 0cffc74 · src-tauri/src

## D-024 · 2026-12-09 · agente N2 · premissa
**Contexto:** banco que não abre derrubava o app sem aviso.
**Decisão:** seguir com banco em memória e aviso fixo na tela (RN16); sem pasta de dados, caminho absoluto em `temp_dir()/OtimizaAi/`. Sem diálogo nativo (exigiria dependência nova).
**Descartado:** plugin dialog; fechar o app; caminho relativo.
**Afeta:** 57a4301 · src-tauri/src/historico/abertura.rs, src/components/AvisoHistorico

## D-025 · 2026-12-09 · agente N2 · premissa
**Contexto:** o plugin de notificação estava registrado, sem chamada.
**Decisão:** a thread de coleta notifica ao entrar em Crítico (RN17); repete só após queda de mais de 5 pontos e 5 min; no disco vale o maior volume; os limites são repetidos no Rust, com teste contra divergência da UI.
**Descartado:** notificar em Atenção; a UI disparar ou enviar os limites.
**Afeta:** 64d2717 · src-tauri/src/alertas.rs, src-tauri/src/historico/gravacao.rs

## D-026 · 2026-12-10 · dono · aprovada
**Contexto:** premissas e conferências estavam em "Esperando você".
**Decisão:** validados os comportamentos de D-013, D-024, D-025 e o limite de 5 s (RN15), e dados por conferidos a notificação e o aviso do banco. Seguir com os trabalhos do "Próximo".
**Descartado:** —
**Afeta:** docs/roadmap.md

## D-027 · 2026-12-10 · agente N2 · premissa
**Contexto:** pânico na thread de coleta parava a coleta até reabrir o app.
**Decisão:** recomeçar após 5 s com coletor novo, mantendo os alertas; release sem `panic = "abort"`.
**Descartado:** exigir reabrir o app; criar thread nova em travamento.
**Afeta:** 66f505f · src-tauri

## D-028 · 2026-12-10 · agente N1 · aprovada
**Contexto:** `contains("lo")` descartava placa real; interface criada com o app aberto não aparecia.
**Decisão:** loopback pelo nome exato, ainda escondido só sem tráfego; lista de interfaces relida a cada coleta, descartando as bases de taxa das que somem.
**Descartado:** identificar o loopback pelos IPs; escondê-lo sempre.
**Afeta:** 5171022 · src-tauri/src/coleta/rede.rs, docs/arquitetura.md

## D-029 · 2026-12-11 · agente N2 · premissa
**Contexto:** leitura travada sem pânico parava a coleta até reabrir o app (D-027 descartava criar thread nova).
**Decisão:** sem ciclo concluído por 10 s (sondagem a cada 1 s, dobro da validade de 5 s da RN15), a supervisão abandona a thread, que fica proibida de publicar, e recomeça após 5 s com coletor novo; o coletor fica em `Arc` trocável para o lock preso não bloquear o novo.
**Descartado:** matar a thread (inseguro em Rust); `try_lock` com timeout.
**Afeta:** 7e41edd · src-tauri/src/historico/gravacao.rs, src-tauri/src/lib.rs, docs/regras-de-negocio.md

## D-030 · 2026-12-12 · dono · aprovada
**Contexto:** início da Fase 2 pelos itens de menor risco.
**Decisão:** limiares editáveis (RN18) e tema claro com Escuro/Claro/Sistema (RN19), sem dependência nova; Health Score não muda com os limiares.
**Descartado:** começar por diagnóstico, speed test ou benchmarks (dependem de regras e consentimento ainda não escritos).
**Afeta:** docs/regras-de-negocio.md

## D-031 · 2026-12-12 · agente N1 · aprovada
**Contexto:** detalhes da RN18 não definidos pelo dono.
**Decisão:** só o limite Crítico é editável; Warn fixo e Crit > Warn; valores inteiros; um botão "Salvar limites" grava os cinco juntos; falha ao gravar mantém o valor em vigor; valor guardado estragado volta ao padrão; UI e Rust validam com as mesmas mensagens; tabela `configuracao(chave, valor)` serve também à RN19.
**Descartado:** decimais, salvar campo a campo, aplicar só em memória, tabela só de limiares.
**Afeta:** bd6f2b0 · src-tauri/src/limiares.rs, src/screens/Configuracoes

## D-032 · 2026-12-12 · dono · aprovada
**Contexto:** escolha do visual do tema claro (RN19) entre dois mockups.
**Decisão:** variação "Console": sidebar e Health Score escuros fixos, área de conteúdo clara, lima só como preenchimento.
**Descartado:** variação "Papel" (claro neutro, sem superfícies escuras fixas).
**Afeta:** docs/visual.md · docs/mockups/tema-claro-b-console-2026-12-12.html

## D-033 · 2026-12-12 · agente N1 · aprovada
**Contexto:** detalhes do tema claro não definidos pelo dono.
**Decisão:** sidebar e card do Health Score usam `#080C18` nos dois temas; botão Sol/Lua do cabeçalho removido (não tinha efeito); tema guardado na tabela `configuracao`, valor inválido volta a Escuro; botão primário de Configurações preenchido com lima. Os gráficos são SVG próprios (não Recharts) e herdam as variáveis do tema.
**Descartado:** manter `#151515` na sidebar (mudaria de cor no modo Sistema); cache do tema no `EstadoColeta`.
**Afeta:** 1b54ee3 · src-tauri/src/tema.rs, src/hooks/ProvedorTema.tsx, src/tokens/, src/screens/Configuracoes

## D-034 · 2026-12-12 · dono · aprovada
**Contexto:** o dono pediu "Fase 4" para o app virar um optimizer; otimização é a Fase 3 (a Fase 4 é leitura de hardware). O roadmap também não mostrava a situação de cada fase.
**Decisão:** seguir pela Fase 3 (otimizações de software e rede), com o analista levantando antes o que é viável e seguro e o dono escolhendo o que entra. O design (defeitos e melhorias vistos no app) fica para depois da Fase 3. O `roadmap.md` passa a ter uma seção por fase com situação; `regras-de-negocio.md` guarda só o que cada fase entrega.
**Descartado:** começar pela Fase 4 (drivers, GPU e S.M.A.R.T.); corrigir o design antes.
**Afeta:** docs/roadmap.md · docs/regras-de-negocio.md

## D-035 · 2026-12-12 · dono · aprovada
**Contexto:** pesquisa da Fase 3 (otimizações) concluída; conflitos entre as regras e o que o dono quer do app (optimizer completo, foco em desempenho e jogos).
**Decisão:** (1) RN06 removida: sem auto-reversão por ganho em 60 s. (2) RN05 sem ponto de restauração do Windows; o app guarda o valor anterior de cada item para o Desfazer. (3) Administrador: o app pede a permissão ao sistema diretamente, com lista fechada de ações. (4) Itens que reduzem proteções (mitigações, VBS, Defender) podem ser oferecidos com aviso. (5) Windows 10 e 11 ao mesmo tempo. (6) Perfis (Jogo, Dia a dia, Privacidade) mais modo Avançado. (7) Benchmark de FPS com o usuário jogando (PresentMon) e, em pesquisa, teste automático e estimativa de FPS para jogo não instalado. Ondas: 1 disco, RAM, inicialização (sem administrador); 2 jogos, benchmark e drivers; 3 administrador, rede e itens avançados. Liberar RAM = fechar processos escolhidos; "limpar RAM" que esvazia o cache fica de fora.
**Descartado:** serviço privilegiado separado da UI (regra anterior); ponto de restauração do Windows como exigência.
**Afeta:** AGENTS.md · docs/regras-de-negocio.md (RN05, RN06, RN20 a RN27) · docs/arquitetura.md

## D-036 · 2026-12-12 · dono · aprovada
**Contexto:** pesquisa de teste automático de FPS e estimativa para jogo não instalado (RN26).
**Decisão:** (1) jogo não instalado: semáforo e comparador de requisitos, sem FPS exato; faixa de FPS só para lista curada, depois. (2) catálogo de jogos e tabela de níveis de hardware empacotados no app, sem rede. (3) catálogo público de jogos e hardware pode entrar no repositório (não é dado pessoal). (4) medição de FPS só no Windows na primeira versão. Detecção de jogos da Steam e da Epic primeiro. Teste sem jogar = benchmark do próprio jogo, guiado, com PresentMon. Regra de drivers (RN10) vale na Fase 3.
**Descartado:** FPS numérico exato; benchmark sintético próprio; consulta à loja da Steam pela rede (por ora); raspar PassMark ou TechPowerUp.
**Afeta:** AGENTS.md · docs/regras-de-negocio.md (RN26)

## D-037 · 2026-12-13 · dono · aprovada
**Contexto:** mockups da Onda 1 (Explorar disco, Limpeza, Otimizações com perfis, Avançado, Benchmark de FPS, "Vai rodar?") em duas variações.
**Decisão:** vale a Variação A (`docs/mockups/otimizacoes-a-2026-12-12.html`) para todas as telas.
**Descartado:** Variação B; mistura das duas.
**Afeta:** afcfe39 · docs/mockups/

## D-038 · 2026-12-13 · dono · aprovada
**Contexto:** Explorar disco precisa deixar o usuário escolher qualquer pasta.
**Decisão:** aprovado o plugin oficial `tauri-plugin-dialog` (crate e `@tauri-apps/plugin-dialog`), com permissão mínima em `capabilities/`. O mockup "Explorar disco" da Variação A é criado pelo designer e aprovado pelo dono antes do código.
**Descartado:** campo de caminho com atalhos fixos; varredura só dos volumes conhecidos.
**Afeta:** docs/arquitetura.md · src-tauri/Cargo.toml · package.json

## D-039 · 2026-12-13 · dono · aprovada
**Contexto:** quadro "Explorar disco" da Variação A (`docs/mockups/explorar-disco-a-2026-12-13.html`).
**Decisão:** desenho aprovado como está; varredura não entra em pasta de nuvem (RN23a).
**Descartado:** varrer nuvem; ajustes no desenho.
**Afeta:** docs/regras-de-negocio.md · docs/mockups/

## D-040 · 2026-12-13 · agente N1 · aprovada
**Contexto:** Etapa 1 da Onda 1, tela Explorar disco pela Variação A.
**Decisão:** Título da tela fica só no cabeçalho do app (sem segundo `h1`); seção da Sidebar "Otimizações"; recusa de nuvem não oferece "Tentar de novo". Conferência da RN23a olha cada componente do caminho, inclusive ``.
**Descartado:** título repetido dentro da tela; seção "Sistema"; repetir botões do erro de permissão na recusa de nuvem.
**Afeta:** 2a41583 · src/screens/ExplorarDisco/, src-tauri/src/explorar/, Sidebar, App.tsx

## D-041 · 2026-12-13 · dono · aprovada
**Contexto:** etapa 2 da Onda 1 (Limpeza): a crate `trash` não lista nem restaura no macOS (docs.rs, issue #8).
**Decisão:** lixeira pela crate `trash` 5.4 no Windows e código próprio com `objc2-foundation` 0.3 no macOS (guarda o caminho devolvido para o Desfazer), atrás de uma interface com versão falsa nos testes. Detalhe da RN23 aprovado como RN23b, com as premissas de 7, 30 e 90 dias, registro de 30 dias, limpeza automática semanal e desligada, e colisão no Desfazer = pular. Resumo diz "movidos para a lixeira".
**Descartado:** quarentena própria (contradiz a RN23); código próprio de COM no Windows; `trash` também no macOS.
**Afeta:** docs/regras-de-negocio.md (RN23b) · AGENTS.md · docs/arquitetura.md

## D-042 · 2026-12-13 · dono · aprovada
**Contexto:** escolha do mockup da tela Limpeza (`docs/mockups/limpeza-1-2026-12-13.html` e `-2-`).
**Decisão:** Variação 1 (coluna de categorias, resumo com medidor, caixas centrais, histórico e limpeza automática como abas). Limpeza automática em "Só aviso", limite de 1.000 MB, semanal; dia e hora definidos como premissa: sábado 10:00.
**Descartado:** Variação 2 (mestre-detalhe, painel lateral, telas próprias); lista montada pela limpeza automática.
**Afeta:** docs/regras-de-negocio.md (RN23b.9) · docs/mockups/

## D-043 · 2026-12-13 · agente N2 · premissa
**Contexto:** tela Limpeza (Variação 1) ligada ao backend.
**Decisão:** o app consulta o aviso semanal ao abrir e a cada 60 s; sábado 10:00 exibido na aba Automática; limite do aviso na tela entre 100 e 100.000 MB (o backend valida). Análise sem percentual nem Cancelar (o backend não tem progresso). A lixeira do sistema nunca entra em "Mover", só em "Apagar de vez…". Lista mostra 100 itens por vez.
**Descartado:** percentual inventado; marcar a lixeira item a item.
**Afeta:** bfd18d2 · src/screens/Limpeza/, src/hooks/

## D-044 · 2026-12-13 · dono · aprovada
**Contexto:** etapa 3 da Onda 1 (Otimizações e Liberar RAM): mexe no registro do Windows, nas preferências do Mac e em processos abertos.
**Decisão:** (1) crate `windows-registry` 0.6.1, só no Windows; (2) fechar processo no Windows com `kill` forçado, sem a crate `windows`, com aviso "pode perder trabalho não salvo"; (3) manter "Reabrir", dizendo que não devolve o estado; (4) Mac sem permissão de Automação: só LaunchAgents; (5) RN24a aprovada, com as premissas de registro de 30 dias, espera de 3 s antes de medir a RAM, composição dos perfis e apps de inicialização sem nenhum app marcado; (6) quadros novos do designer (Liberar RAM, lista de inicialização, estados vazios e "chega na Onda 3") antes do código.
**Descartado:** `reg.exe`; crate `windows`; permissão de Automação no Mac; codar antes dos quadros.
**Afeta:** docs/regras-de-negocio.md (RN24a) · AGENTS.md

## D-045 · 2026-12-14 · agente N1 · aprovada
**Contexto:** backend de Otimizações (etapa 3, parte 1).
**Decisão:** uma trava única (`AtomicBool`) para aplicar, desfazer e fechar programas, como na Limpeza; rollback que falha mantém o registro `Pendente` (com Desfazer) e o erro não diz que nada mudou; erro de banco no fechamento de programas é registrado e não aborta o laço.
**Descartado:** trava por tipo de ação; marcar `Falhou` quando a devolução falha.
**Afeta:** b89c6c9, a900047 · src-tauri/src/otimizacoes/

## D-046 · 2026-12-14 · dono · aprovada
**Contexto:** completar a seção Avançado (ações que exigem administrador), antes planejada para a Onda 3.
**Decisão:** (1) 4 itens só no Windows: telemetria, HAGS, VBS/HVCI e mitigações de CPU (RN24b); (2) elevação reabrindo o próprio programa pelo PowerShell com `-Verb RunAs`, sem crate nova; se falhar na VM, `windows-sys` só com novo ok do dono; (3) drivers, pagefile e rede com rollback de 60 s ficam como parte seguinte; (4) instalação por máquina, porque o `.exe` elevado não pode ficar em pasta gravável por programas comuns; (5) sem assinar o `.exe` por enquanto: o UAC mostra "editor desconhecido" e o mockup aprovado ("Editor verificado") deve ser ajustado; (6) quadro curto do designer para os estados novos antes do código.
**Descartado:** crate `windows-sys` de saída; instalador por usuário; exclusão do Defender, plano de energia, serviços e tarefas nesta etapa.
**Afeta:** docs/regras-de-negocio.md (RN24b) · docs/arquitetura.md


## D-047 · 2026-12-14 · agente N2 · premissa
**Contexto:** tela do Avançado (RN24b): risco médio.
**Decisão:** "Aplicar" em risco médio vai direto ao UAC, sem caixa extra, como no quadro aprovado; só risco alto abre confirmação. O clique mais o UAC contam como confirmação. O plano não mostra valor atual/novo (o Rust não envia); Desfazer aparece sempre que há `registro_id`.
**Descartado:** caixa extra em risco médio; ler o registro na tela (quebra "tela só manda plano_id").
**Afeta:** 6bbb6e8, f6a17c3 · `src/screens/Otimizacoes/AbaAvancado.tsx`

## D-048 · 2026-12-14 · dono · aprovada
**Contexto:** etapa 4 da fase 3 (RN25, RN26); o analista propôs cortar em 4a "Vai rodar?" e 4b benchmark com PresentMon.
**Decisão:** a etapa 4 sai inteira, "Vai rodar?" e Benchmark de FPS juntos, em duas telas. GPU e VRAM no Windows pela `wmi` (já na lista do AGENTS.md). Sem GPU detectada, o semáforo mostra os critérios lidos e marca o resto "não sei avaliar". A tabela de níveis já inclui NVIDIA e AMD de desktop, integradas e Apple Silicon. Como distribuir o PresentMon continua pendente de aprovação do dono.
**Descartado:** cortar em 4a e 4b; deixar GPU e VRAM como "não sei avaliar"; semáforo sem veredito; tabela só de desktop.
**Afeta:** `docs/roadmap.md`

## D-049 · 2026-12-15 · dono · aprovada
**Contexto:** quadro da etapa 4 (Vai rodar? e Benchmark de FPS).
**Decisão:** quadro aprovado; botão "Escolher a placa na lista" no estado "não sei avaliar"; fora do Windows a entrada do Benchmark fica desativada com texto. O dono quer a capa do jogo na imagem, no lugar da letra inicial; a origem das capas está pendente de decisão.
**Descartado:** entrada do Benchmark sumindo fora do Windows.
**Afeta:** docs/regras-de-negocio.md (RN26)

## D-050 · 2026-12-15 · dono · aprovada
**Contexto:** capa do jogo na tela "Vai rodar?" e distribuição do PresentMon.
**Decisão:** (1) capa baixada da CDN pública do Steam quando o jogo é consultado, com letra inicial de reserva; carregada pela própria tela (`<img>`, cache do webview, host liberado na CSP), sem crate HTTP nova; (2) PresentMon empacotado no instalador como recurso do Tauri, só no Windows, com checksum conferido.
**Descartado:** capas locais do Steam; capas empacotadas; baixar o PresentMon na primeira medição.
**Afeta:** docs/regras-de-negocio.md (RN26)

## D-051 · 2026-12-15 · agente N2 · premissa
**Contexto:** etapa 4a, tela "Vai rodar?" (RN26).
**Decisão:** catálogo de 8 jogos, códigos do Steam e níveis de CPU/GPU curados de memória, a conferir na loja (`// PREMISSA:` em `catalogo.rs` e `niveis.rs`); notebook e placa nova fora da tabela dão "não sei avaliar"; VRAM do WMI limitada a 4 GB, então vale a da tabela; Apple Silicon conta metade da RAM como VRAM e o SO dá "não sei avaliar" fora do Windows; disco avaliado é o interno com mais espaço livre; critério abaixo do mínimo dá "provavelmente não roda" e critério não lido tem prioridade; CSP segue `null` (se endurecer, liberar só `img-src https://cdn.cloudflare.steamstatic.com`).
**Descartado:** chute para notebook e placa nova; ler hardware dentro da comparação.
**Afeta:** 7156af4 · src-tauri/src/jogos/, src/screens/VaiRodar/

## D-052 · 2026-12-16 · agente N2 · premissa
**Contexto:** etapa 4b, Benchmark de FPS com PresentMon (RN25, RN26, D-050).
**Decisão:** PresentMon 2.6.1 empacotado, hash SHA-256 fixo nos scripts de download e conferido pelo app antes de executar (SHA-256 escrito à mão, sem crate); só o clique em "Iniciar medição" é o consentimento; medição de 60 s, variação de até 2% conta como sem mudança; só a Steam é detectada; anticheats do catálogo marcados de memória (Elden Ring, GTA V, Helldivers 2), na dúvida o teste fica desligado; o app não pede administrador ao PresentMon; uma medição por vez, com verificar e gravar a sessão sob o mesmo lock (regra no AGENTS.md); erro da estimativa vale a última medição "antes".
**Descartado:** crate `sha2`; caixa de marcar extra para consentimento; baixar o PresentMon na primeira medição.
**Afeta:** 83e2f34, 29cd64e, 7c979bd · src-tauri/src/jogos/, src/screens/Benchmark/, scripts/baixar-presentmon.*

## D-053 · 2026-12-16 · dono · aprovada
**Contexto:** parte seguinte do Avançado (D-046.3): drivers, pagefile e rede com rollback de 60 s.
**Decisão:** etapas 1 a 3: drivers só leitura com link oficial; DNS (Automático, Cloudflare, Google) com "Manter ou voltar" em 60 s sem testar a rede, processo elevado vivo e Desfazer se o app fechar; pagefile só diagnóstico. RN07 reescrita (volta por contagem e clique, não por teste de rede, por causa da RN08), RN10 só leitura, RN24c nova. Quadro do designer antes do código.
**Descartado:** sondar a rede (ping); instalar driver por download próprio; trocar pagefile, MTU e Nagle nesta rodada.
**Afeta:** docs/regras-de-negocio.md (RN07, RN10, RN24c)

## D-054 · 2026-12-16 · dono · aprovada
**Contexto:** quadro do Avançado parte 2 (drivers, DNS, pagefile), cinco pontos em aberto do designer.
**Decisão:** quadro aprovado. (1) ao reabrir, DNS já devolvido mostra "voltou sozinho", não "Pendente"; (2) Pendente só com "Desfazer"; (3) um adaptador por vez durante a contagem de 60 s; (4) pico do pagefile "desde a última inicialização" fica como premissa a conferir no Windows; (5) link do fabricante mostra o domínio.
**Descartado:** "Manter assim" no Pendente; vários adaptadores ao mesmo tempo.
**Afeta:** docs/regras-de-negocio.md (RN24c) · docs/mockups/avancado-parte2-2026-12-16.html

## D-055 · 2026-12-16 · agente N2 · premissa
**Contexto:** etapa 1 da RN24c, Drivers só leitura (revisor reprovou o link `target="_blank"`: o app não tem plugin para abrir endereço externo).
**Decisão:** o endereço oficial aparece como texto selecionável com o domínio e botão "Copiar endereço", sem abrir o navegador; `tauri-plugin-opener` (dependência nova) fica para o dono decidir. Leitura pelo WMI `Win32_PnPSignedDriver` (categorias DISPLAY, NET, MEDIA, a conferir no Windows); lista com vídeo, rede, áudio e qualquer driver não assinado, teto de 200 linhas; assinatura não informada aparece como "Não informado", não "Não assinado".
**Descartado:** `<a target="_blank">`; ampliar `get_avancado` com drivers.
**Afeta:** 7841a65, 9dbb05e · src-tauri/src/drivers/, src/screens/Otimizacoes/SecaoDrivers.tsx

## D-056 · 2026-12-16 · agente N2 · premissa
**Contexto:** etapa 2 da RN24c, DNS com "Manter ou voltar" em 60 s (D-053, D-054).
**Decisão:** módulo `src-tauri/src/dns/`; só IPv4 (1 a 4 endereços), adaptador com DNS manual fora disso fica sem botão e com o motivo; Google 8.8.8.8 e 8.8.4.4, Cloudflare 1.1.1.1 e 1.0.0.1; adaptador elegível = físico, conectado, Ethernet ou Wi-Fi; app e processo elevado conversam por arquivos na pasta temporária (sem crate nova), "Voltar" vence "Manter"; sessão única própria em vez da trava global; `trocar_dns` devolve na hora e a tela relê `get_dns` a cada 1 s durante a contagem; "Manter" só vale se a releitura confirmar. Tudo a conferir em VM Windows (`// PREMISSA:` no código).
**Descartado:** pipe nomeado (exigiria crate); trava global das otimizações; command bloqueante por 60 s; ping para testar a rede (RN08).
**Afeta:** dff14bf · src-tauri/src/dns/, src/screens/Otimizacoes/SecaoDns.tsx, docs/arquitetura.md

## D-057 · 2026-12-16 · agente N2 · premissa
**Contexto:** etapa 3 da RN24c, pagefile só diagnóstico (D-053, D-054 item 4).
**Decisão:** leitura pelo WMI (`Win32_PageFileUsage`, `Win32_ComputerSystem`) com o crate `wmi` já existente; vários arquivos de paginação somam tamanho e pico; sem arquivo, a tela diz que o Windows não informou nenhum; `AutomaticManagedPagefile` ausente aparece como "Não informado"; erro de leitura com termo técnico e prazo de 10 s, como nos drivers. A conferir no Windows 10 e 11.
**Descartado:** PowerShell ou contador `\Paging File(_Total)\% Usage`; qualquer alteração do pagefile.
**Afeta:** 0295111 · src-tauri/src/pagefile/, src/screens/Otimizacoes/SecaoPagefile.tsx, docs/arquitetura.md

## D-058 · 2026-12-16 · dono · aprovada
**Contexto:** a D-055 deixou para o dono decidir o `tauri-plugin-opener` (o app não abria endereço externo).
**Decisão:** aprovada a dependência `tauri-plugin-opener` 2.7.3 (fixada), só com `opener:allow-open-url` e escopo `https://www.nvidia.com/*`, `www.amd.com`, `www.intel.com` e `www.realtek.com` (host exato, sem curinga de subdomínio). Botão "Abrir no navegador" ao lado de "Copiar endereço"; o front só abre URL do backend com host na lista; falha ou host fora da lista cai no Copiar com aviso. O app continua sem baixar nem instalar driver (RN10). Custo: crates `open`, `is-wsl`, `is-docker` e o app passa a poder abrir esses 4 endereços no navegador.
**Descartado:** `opener:default`, abrir caminho local, curinga `*.dominio`, fonte única da lista de hosts (pediria comando novo).
**Afeta:** 0544ac3 · AGENTS.md, src-tauri/capabilities/default.json, src/screens/Otimizacoes/SecaoDrivers.tsx, docs/arquitetura.md, RN10, RN24c.1

## D-059 · 2026-12-16 · dono · aprovada
**Contexto:** Fase 2, ping/jitter e speed test (RN08).
**Decisão:** consentimento a cada teste; destino `speed.cloudflare.com` fixo no Rust; ping por TCP connect com `tokio`; speed test de download com `reqwest` declarado e versão fixada (aceite de uso da Cloudflare a conferir nos Termos antes da etapa 3); mockup do aviso e do resultado antes do código.
**Descartado:** aceite único em Configurações; ICMP (exige administrador ou crate nova); upload e histórico de testes.
**Afeta:** docs/regras-de-negocio.md (RN08a) · etapas 1 a 3 desta fase.

## D-060 · 2026-12-16 · agente N2 · premissa
**Contexto:** ping com consentimento (D-059), etapas 1 e 2.
**Decisão:** nome resolvido uma vez fora da medição; jitter = média da diferença entre amostras consecutivas que responderam (sem 2 respostas, "—"); prazo de 3 s por amostra; cancelar responde na hora e ignora resposta tardia; foco inicial do diálogo em "Cancelar"; texto "10 conexões TCP" (o mockup dizia 20, corrigido).
**Descartado:** DNS dentro de cada amostra; jitter 0 para amostra única; reaproveitar o diálogo da Limpeza.
**Afeta:** ac13a99 · src-tauri/src/rede_ativa/ · src/screens/Detalhe/TestePing.tsx

## D-061 · 2026-12-16 · dono · aprovada
**Contexto:** etapa 3 da Fase 2, speed test de download (D-059). `reqwest` já vem pelo Tauri, mas sem TLS, então não faz HTTPS.
**Decisão:** `reqwest` declarado e fixado com `native-tls` (TLS do sistema), sem outra feature de TLS; risco dos Termos da Cloudflare aceito (nenhuma cláusula permite nem proíbe o endpoint para app de terceiros; um teste por clique, no máximo 15 s; se a Cloudflare limitar ou exigir token, o app mostra "teste indisponível"); teto de 100 MB ou 15 s, o que vier primeiro; em conexão muito rápida a tela mostra "acima de X Mbps".
**Descartado:** `rustls` (mais crates); download pelo navegador embutido (foge da D-059); adiar o speed test.
**Afeta:** AGENTS.md, src-tauri/Cargo.toml, Cargo.lock, RN08a

## D-062 · 2026-12-16 · agente N2 · premissa
**Contexto:** speed test de download (D-059, D-061), etapa 3.
**Decisão:** URL `__down?bytes=99999999` e teto de 99.999.999 bytes (a Cloudflare devolve 403 com 100.000.000, conferido por curl em 2026-12-16); 10 s para a resposta começar e 15 s de leitura contados depois dos cabeçalhos; sem contagem ao vivo (a tela mostra "Medindo download… (até 15 s ou 100 MB)"); redirecionamento não é seguido e qualquer 3xx, erro HTTP ou corte no meio vira "indisponível"; o resultado fica só no card, sem sobrescrever o "↓ Download" da faixa; botões de ping e velocidade juntos, um teste por vez. TLS: OpenSSL no Linux, schannel no Windows, Security.framework no macOS (14 crates novas no Cargo.lock, sem rustls). A conferir contra a Cloudflare e no Windows/macOS.
**Descartado:** evento Tauri de progresso; resultado parcial em conexão cortada; seguir redirecionamentos.
**Afeta:** 21f8138, 5f13eb9 · src-tauri/src/rede_ativa/download.rs, src/screens/Detalhe/TesteVelocidade.tsx, AGENTS.md, docs/arquitetura.md, RN08a

## D-063 · 2026-12-16 · dono · aprovada
**Contexto:** Fase 2, diagnóstico inteligente: escolha do escopo.
**Decisão:** escopo médio, em etapas, com mockup antes: achados explicáveis (evidência, causa provável, recomendação que abre tela existente) sobre o presente, os últimos 5 a 60 min e a tendência de 24 h (agregação no banco). Seção DIAGNÓSTICO na sidebar, uma tela. Só leitura, sem rede, sem IA externa, sem dependência nova. Limiares são premissas revisáveis (marcadas `// PREMISSA:`).
**Descartado:** só o mínimo; processo de CPU e gargalo de disco/GPU (exige coleta nova, fica para depois).
**Afeta:** docs/roadmap.md

## D-064 · 2026-12-16 · dono · aprovada
**Contexto:** Diagnóstico inteligente: escolha do mockup.
**Decisão:** Variação A (feed de achados, gráficos de 24 h numa coluna à direita), `docs/mockups/diagnostico-a-2026-12-16.html`.
**Descartado:** B (lista e detalhe com faixa de calor); mistura A+B.
**Afeta:** docs/mockups/diagnostico-a-2026-12-16.html

## D-065 · 2026-12-16 · agente N2 · premissa
**Contexto:** Diagnóstico etapa 1, janela e cobertura.
**Decisão:** a janela só vale com 90% dela coberta por amostras; buracos de mais de 15 s não contam (`BURACO_SEGUNDOS`). Abaixo disso, "Coletando dados" com progresso. Disco usa a leitura atual. Temperatura reutiliza os limites da RN18; CPU 75%, RAM 85%, swap 25% e disco 90% são constantes novas em `diagnostico-limiares.ts`.
**Descartado:** limiares próprios para temperatura.
**Afeta:** 86633f8 · src/hooks/diagnostico*.ts

## D-066 · 2026-12-16 · agente N2 · premissa
**Contexto:** Diagnóstico etapa 1, regras dos achados.
**Decisão:** swap acima de 25% já gera "RAM pressionada" (Atenção; Crítico se a RAM média chegar ao limite Crítico ou RAM e swap altas juntas). Temperatura dispara com média da janela >= limite de Atenção da RN18 (70 °C); sensor ausente é Info e não impede "Tudo certo". Erro de leitura de CPU, RAM ou disco vira achado Crítico "coleta parada" e pausa os demais.
**Descartado:** —
**Afeta:** 86633f8 · RN28

## D-067 · 2026-12-16 · agente N2 · premissa
**Contexto:** Diagnóstico etapa 2, agregação de 24 h (RN28.8).
**Decisão:** command `get_historico_horas(tipo)` só leitura, agrega no SQLite por hora cheia local (sem `chrono`), lista fechada de 8 tipos, no máximo 25 linhas por tipo. Esperado de 1 amostra por segundo; hora com menos de 50% é incompleta; a hora atual e a de 24 h atrás contam só o trecho dentro da janela.
**Descartado:** agrupar em UTC; dependência nova; validar também `get_historico`.
**Afeta:** 025845f · src-tauri/src/historico/db.rs, src-tauri/src/lib.rs, src/hooks/useHistoricoHoras.ts

## D-068 · 2026-12-17 · agente N2 · premissa
**Contexto:** Diagnóstico etapa 3, tendências de 24 h (RN28.9).
**Decisão:** pico de CPU por hora (>= 6 horas completas, média >= 60% e >= 20 pontos acima das demais) e RAM subindo (>= 4 horas consecutivas crescentes, ganho >= 10 pontos). Só vale hora cheia inteira dentro da janela: a hora em andamento e a primeira parcial ficam de fora, e o filtro mora no front. Gráficos de CPU e RAM por hora em SVG próprio (Recharts não está instalado e dependência nova exige aprovação). `get_historico_horas` assíncrono com `spawn_blocking`; `TZ=UTC` nos testes de Rust por `src-tauri/.cargo/config.toml`.
**Descartado:** campo `parcial` vindo do Rust; instalar Recharts; contar a hora corrente.
**Afeta:** 7ff02d6, 47cd71f · src/hooks/diagnostico-tendencias.ts, src/screens/Diagnostico/, src-tauri/src/lib.rs, src-tauri/.cargo/config.toml

## D-069 · 2026-12-17 · agente N1 · fuso dos testes
**Contexto:** `src-tauri/.cargo/config.toml` (`TZ=UTC`, D-068) também valia para `npm run tauri dev` e build, mudando o fuso do app.
**Decisão:** arquivo removido. Os testes das horas (`db.rs`) calculam o "agora" a partir do deslocamento local que o próprio SQLite usa, então passam em qualquer fuso (conferido em UTC, Asia/Kolkata e America/Sao_Paulo). Gráfico: a hora em andamento ou parcial tem barra própria (preenchimento fraco e contorno tracejado), com texto no title e na legenda.
**Descartado:** definir `TZ` por código nos testes (`set_var` é inseguro na edição 2024 e não vale igual no Windows); dependência nova.
**Afeta:** src-tauri/src/historico/db.rs, src/screens/Diagnostico/GraficoHoras.tsx · substitui a parte do fuso da D-068

## D-070 · 2026-12-17 · agente N1 · aprovada
**Contexto:** Benchmark de FPS, gráfico ao vivo e teste de integração (RN25).
**Decisão:** gráfico em SVG próprio no padrão do `GraficoHoras`, amostras só no estado da tela (até 120, recomeça se a tela reabrir no meio da medição); `pub mod jogos` em `lib.rs` para o teste de integração `src-tauri/tests/benchmark_fluxo.rs` com CSVs fictícios. Faixas de FPS curadas não foram inventadas: seguem vazias até haver medição própria (RN26).
**Descartado:** Recharts; guardar a série parcial no Rust.
**Afeta:** a4d1949 · src/screens/Benchmark/GraficoFps.tsx, src/hooks/useBenchmark.ts, src-tauri/tests/benchmark_fluxo.rs, src-tauri/src/lib.rs

## D-071 · 2026-12-17 · agente N1 · aprovada
**Contexto:** pendências do Diagnóstico (RN28).
**Decisão:** timeout de 10 s no front em `lerHoras` (`Promise.race`); sem resposta, a janela de 24 h mostra `indisponivel` e as outras seguem sem as horas. `textoDuracao` arredonda ao minuto mais próximo (segundos abaixo de 60 s). `get_lista_ram` e gatilhos fixos ficam para decisão do dono.
**Descartado:** cancelar a consulta no Rust (`invoke` não cancela); arredondar para cima.
**Afeta:** fa35616 · src/hooks/useDiagnostico.ts, src/hooks/diagnostico.ts, src/hooks/useDiagnostico.test.tsx

## D-072 · 2026-12-17 · dono · aprovada
**Contexto:** pendências do Diagnóstico (RN28) deixadas para o dono no D-071.
**Decisão:** (A) command `get_consumidores_ram`, só leitura (`ram::consultar`, sem estado): o Diagnóstico deixa de usar `get_lista_ram`, então não troca a lista de PIDs que `fechar_programas` aceita; Liberar RAM segue como era. (B) gatilho de RAM, CPU e disco = menor entre o fixo (85, 75, 90) e o Crítico configurado (RN18); o Atenção da RN18 é fixo (RAM 75, disco 80) e ficou de fora, senão o comportamento padrão mudaria.
**Descartado:** manter `get_lista_ram` no Diagnóstico (sobrescrevia a visão de Liberar RAM); gatilho só fixo (ignorava Crítico configurado abaixo dele).
**Afeta:** src-tauri/src/otimizacoes/{ram,comandos}.rs, lib.rs, src/hooks/diagnostico.ts, src/hooks/useDiagnostico.ts, docs/regras-de-negocio.md (RN28)

## D-073 · 2026-12-17 · agente N1 · aprovada
**Contexto:** pendências menores do Diagnóstico (RN28, D-072).
**Decisão:** a carga alta da causa de temperatura da CPU usa o gatilho de CPU da D-072; a da GPU segue em 75% fixo (a RN18 não tem limite de uso de GPU). Depois do timeout das horas a 2ª consulta não começa (flag `expirou`); a consulta já em curso termina, porque o `invoke` não cancela.
**Descartado:** AbortController; aplicar o Crítico de CPU à GPU.
**Afeta:** 8d04576 · src/hooks/diagnostico.ts, src/hooks/useDiagnostico.ts, docs/regras-de-negocio.md (RN28)

## D-074 · 2026-12-20 · dono · aprovada
**Contexto:** o dono abriu o app no Windows e achou o visual "antigo e legado"; pediu algo moderno. Duas rodadas de mockups com as skills ui-ux-pro-max, frontend-design e design-system e referências do 21st.dev.
**Decisão:** direção "Instrumento" (variação R2 da rodada 2): monocromática, IBM Plex Sans e Mono, barras segmentadas, Health Score em régua de 50 segmentos, cor só para atenção/crítico, tokens em 3 camadas. Substitui o visual de D-032/D-037 (neon `#C6F432`, Anton, sidebar e hero escuros fixos). `docs/visual.md` reescrito.
**Descartado:** R1 Editorial quente, R3 Anéis, e as variações A/B/C da rodada 1.
**Afeta:** docs/visual.md · docs/mockups/redesign*.html

## D-075 · 2026-12-20 · agente N2 · premissa
**Contexto:** correções do primeiro uso no Windows (interface de rede, motivo dos sensores, uso da GPU, VRAM).
**Decisão:** com mais de um adaptador de GPU vale o mais ocupado (o app mostra uma GPU só); a consulta `GPUEngine` roda a cada 2,5 s (limite provisório pela RN11); a regra de interface virtual ficou em Rust (`rede::principal`, sem histerese, para o histórico) e em TS (`redePrincipal.ts`, com histerese). Premissas a confirmar no Windows real.
**Descartado:** levar a histerese para o Rust; reaproveitar 4095 MB como marcador de VRAM truncada (virou o campo `vram_truncada`).
**Afeta:** 2dbc91d, a18185a, bed93e5 · src-tauri/src/coleta/, src-tauri/src/jogos/hardware.rs, src/hooks/redePrincipal.ts

## D-076 · 2026-12-21 · agente N1 · aprovada
**Contexto:** Windows real do dono: uso da CPU cravado em 0% em todos os núcleos e uso da GPU sem leitura com erro WMI engolido.
**Decisão:** `uso_total` da CPU virou `Option<f32>` (sem leitura nunca é 0%); leitura WMI em thread própria (`wmi_leitor.rs`) com conexão reaproveitada, validade de 10 s (`leitura_velha`) e `catch_unwind`; CPU alternativa por WMI após 10 amostras zeradas; Health Score renormaliza os pesos de CPU/GPU sem leitura (RN04); log próprio `otimizaai.log` (rotação em 256 KB, sem crate de log). Limites provisórios a confirmar: 10 amostras, 2,5 s, 256 KB.
**Descartado:** manter f32 com campo de aviso (gravaria 0 no histórico); `log`/`tracing` (dependência nova); somar engines diferentes da GPU; tratar sem leitura como 100 no Health.
**Afeta:** f8f76ae, 6ad6b77, 3b813bb · src-tauri/src/coleta/{wmi_leitor,cpu,cpu_alternativa,gpu_uso,registro}.rs, src-tauri/src/health.rs, docs/regras-de-negocio.md (RN04, RN14b/d/e)

## D-077 · 2026-12-21 · dono · aprovada
**Contexto:** itens N3 do primeiro uso no Windows (temperatura da GPU, speed test "rápido e fraco", Reabrir na Liberar RAM).
**Decisão:** (1) dependência nova `nvml-wrapper` (versão fixada, só Windows, carrega `nvml.dll` em tempo de execução; temperatura, uso e VRAM da GPU NVIDIA, sem administrador; AMD/Intel seguem "indisponível neste hardware"); (2) speed test com 4 conexões paralelas, aquecimento descartado e janela de cerca de 10 s, o que muda o teto de dados da D-061 e o aviso da RN08a (consentimento explícito a cada teste continua); (3) a função "Reabrir" da Liberar RAM é removida por inteiro (botão, chip, notas, aviso da confirmação, comando Rust, regra).
**Descartado:** manter o botão Reabrir com só os textos removidos; LibreHardwareMonitor embutido (exige driver e administrador).
**Afeta:** docs/regras-de-negocio.md (RN08a, Liberar RAM) · AGENTS.md (Stack) · src-tauri/Cargo.toml

## D-078 · 2026-12-21 · dono · aprovada
**Contexto:** no Windows do dono (placa AMD) os contadores PDH/WMI falham (0x80041017) e a tela da GPU mostra tudo "Indisponível".
**Decisão:** ler a GPU AMD pela ADLX (biblioteca do driver Adrenalin, `amdadlx64.dll`) carregada em tempo de execução, igual à NVML (D-077), mas sem crate nova: `LoadLibraryExW`/`GetProcAddress` declarados à mão e as interfaces C++ (vtable) escritas como `#[repr(C)]` a partir dos headers oficiais da AMD. Módulo `coleta/adlx_leitor.rs` (RN14f, extensão AMD).
**Descartado:** crate de bindings da ADLX (dependência nova); LibreHardwareMonitor (exige driver e administrador); ler pelo ADL antigo.
**Afeta:** docs/regras-de-negocio.md (RN14a, RN14f) · AGENTS.md (Stack) · docs/arquitetura.md · src-tauri/src/coleta/{adlx_leitor,gpu,nvml_leitor,mod}.rs · src/hooks/motivos.ts

## D-079 · 2026-12-21 · agente N1 · aprovada
**Contexto:** etapa 1 da migração para a direção Instrumento (D-074).
**Decisão:** tokens em 3 camadas (`--p-*`, `--c-*`, componente) com aliases dos nomes antigos até cada tela migrar; IBM Plex local (latin, woff2 do @fontsource copiados, sem dependência npm, licença OFL ao lado); `--ok` e `--info` neutros; novo papel `--c-ctl` para borda de controle (3:1); CSS de tela não usa hex fixo em `color:` (teste).
**Descartado:** editar todos os CSS Modules já; latin-ext; manter verde e azul.
**Afeta:** 7013b19, 5eeda45 · src/tokens/theme.ts, src/styles/globals.css, src/assets/fonts/, docs/visual.md

## D-080 · 2026-12-21 · dono · aprovada
**Contexto:** primeira versão do Modo mínimo de processos (RN24d, rascunho em `docs/mockups/modo-minimo-rascunho.txt`).
**Decisão:** v1 = lista segura mais itens que o usuário marca (Xbox, Bluetooth, impressão, busca), vale após reiniciar. `SvcHostSplitDisable` fica fora até medir em VM Windows. RN24d aprovada pelo dono e gravada em `regras-de-negocio.md`; código só em etapa própria.
**Descartado:** só lista segura; medir antes; desistir do Modo mínimo.
**Afeta:** docs/mockups/modo-minimo-rascunho.txt, docs/regras-de-negocio.md

## D-081 · 2026-12-23 · agente N2 · premissa
**Contexto:** backend do Modo mínimo (RN24d).
**Decisão:** perfis lidos como "Seguro mais todo o 'depende do uso', menos o que a frase manda manter" (Jogo mantém só Xbox; Trabalho mantém impressão e Bluetooth); nomes e `Start` dos serviços ficam como `// PREMISSA:` até conferir em VM Windows 10 e 11. Desfazer único por lote, um só UAC; confirmação exigida também no backend.
**Descartado:** Desfazer por item; confiar só na caixa da tela.
**Afeta:** 52d31cc · src-tauri/src/otimizacoes/modo_minimo/

## D-082 · 2026-12-23 · dono · aprovada
**Contexto:** o dono quer o Modo mínimo no alcance do Atlas OS.
**Decisão:** lista "depende do uso" ampliada pela política do Atlas e `SvcHostSplitDisable` entra na v1 (reverte o item 6 da D-080); a lista "Nunca" segue fora da tela e do Rust; sem promessa de número de processos.
**Descartado:** incluir itens "Nunca"; manter a v1 pequena.
**Afeta:** docs/regras-de-negocio.md (RN24d)

## D-083 · 2026-12-23 · dono · aprovada
**Contexto:** perfil Jogo do Modo mínimo desliga o Bluetooth de controle (BTAGService, BthAvctpSvc, BluetoothUserService).
**Decisão:** perfis Jogo e Trabalho ficam como estão (premissa D-081 confirmada); o usuário pode marcar ou desmarcar qualquer item.
**Descartado:** Jogo manter o Bluetooth.
**Afeta:** src-tauri/src/otimizacoes/modo_minimo/itens.rs

## D-084 · 2026-12-24 · dono · aprovada
**Contexto:** o dono achou os perfis "inúteis para o app".
**Decisão:** removidos os perfis das Otimizações (Jogo, Dia a dia, Privacidade; RN21, RN24a.8) e do Modo mínimo (Jogo, Trabalho; RN24d.2); a aba "Perfis e ajustes" virou "Ajustes". Lotes antigos com origem `perfil:<id>` seguem listados e desfazíveis ("Lote antigo (perfil <id>)"); sem mudança de banco nem apagar dado. Sobra "perfil" só em outro sentido (perfil de navegador na Limpeza).
**Descartado:** manter só os perfis do Modo mínimo; apagar os lotes antigos.
**Afeta:** src-tauri/src/otimizacoes/ (perfis.rs removido), src/screens/Otimizacoes/, docs/regras-de-negocio.md (RN21, RN24a.8, RN24d.2)

## D-085 · 2026-12-24 · agente (N2) · a confirmar com o dono
**Contexto:** o Modo mínimo só mudava o `Start` e valia após reiniciar o Windows (RN24d.3).
**Decisão:** no mesmo UAC e na lista fechada (D-035), depois de gravar o `Start`, o processo elevado para o serviço com `sc.exe stop <nome>` (sem `/y`, sem derrubar dependentes). O processo normal relê o estado e só diz "parado agora" com STOPPED confirmado; falha de parada mantém o `Start` e o item fica "desligado; vale após reiniciar" com o motivo (por item). O Desfazer restaura o `Start` e, se o serviço rodava antes (campo `rodava` guardado com o valor anterior; registro antigo sem o campo vale `false`), inicia com `sc.exe start`; falha de início é relatada e não desfaz a restauração. `SvcHostSplitDisable` segue só após reiniciar. Decisão e leitura do estado em funções puras testadas no Linux; só `windows::ServicosSc` chama o `sc.exe`.
**Descartado:** crate de serviços do Windows (dependência nova); `sc stop` com `/y` ou `net stop /y` (derruba dependentes); desfazer o `Start` quando a parada falha.
**Afeta:** src-tauri/src/otimizacoes/modo_minimo/ (servicos.rs novo, elevacao, servico, windows), src/screens/Otimizacoes/AbaModoMinimo.tsx, docs/regras-de-negocio.md (RN24d.3, .4, .7)

## D-086 · 2026-12-24 · dono (N3) + agente (N2) · parte a confirmar com o dono
**Contexto:** o dono não quer baixar o `.exe` a cada versão. Aprovou (N3): repositório público, atualização pelas Releases do GitHub e as dependências `tauri-plugin-updater` e `@tauri-apps/plugin-updater`.
**Decisão:** plugin oficial do Tauri (`tauri-plugin-updater` =2.14.1 com `native-tls`, sem `rustls`; `@tauri-apps/plugin-updater` 2.14.1), endpoint fixo `https://github.com/Gustavoaso/otimizaai/releases/latest/download/latest.json`, assinatura minisign (chave pública no `tauri.conf.json`, privada no segredo `TAURI_SIGNING_PRIVATE_KEY` do Actions), NSIS em modo `passive`. Capability só `updater:allow-check` e `updater:allow-download-and-install`. Reinício por command próprio (`reiniciar_app`, `app.restart()`), sem `tauri-plugin-process`. Regras na RN29. **N2:** a checagem automática nasce desligada e a primeira abertura pergunta uma vez, porque o IP chega ao GitHub (mesmo cuidado da RN08a); confirmar com: dono. A trava de "operação em andamento" é conferida pela tela antes de instalar (o plugin instala direto do JS) e pelo `reiniciar_app` no Rust.
**Descartado:** `tauri-plugin-process` (dependência a mais para uma linha de Rust); `rustls` (o projeto usa o TLS do sistema, D-061); `updater:default` (liga também `download` e `install` soltos, sem uso); checagem automática ligada por padrão.
**Afeta:** src-tauri/tauri.conf.json, capabilities/default.json, src-tauri/src/atualizacao.rs, src/hooks/atualizacao.ts, ProvedorAtualizacao.tsx, Configuracoes, Sidebar, .github/workflows/build-windows.yml, AGENTS.md, docs/arquitetura.md

## D-087 · 2026-12-24 · agente (N1/N2) · a confirmar com o dono
**Contexto:** etapa 2 do D-074: Sidebar e Visão Geral idênticas ao mockup R2.
**Decisão:** (N1) a Visão Geral tem cabeçalho próprio e o seletor de janela comanda o gráfico; 1 min a 1 h leem `get_historico` com o dobro da janela (a metade antiga é a linha "antes"), 24 h lê `get_historico_horas` (média por hora). Rodapé da sidebar soma as amostras por hora (`hh:mm gravados`). (N2) badge de Diagnóstico conta achados Crítico/Atenção; o de Otimizações conta ajustes lidos e não aplicados; "thread ativa" = núcleo com 1% de uso ou mais; Rede "Ocioso" abaixo de 0,1 Mbps.
**Descartado:** command Rust novo (o banco não guarda mínimo por hora: em 24 h o Mínimo fica "n/d"); botão "Ativar leitura de sensores" sem ação.
**Afeta:** src/components/Sidebar, src/components/Instrumento, src/screens/Dashboard, src/hooks/useResumoSidebar.ts, useSerieHoras.ts, tokens (`dot`), docs/visual.md

## D-088 · 2026-12-24 · agente (N1/N2) · a confirmar com o dono
**Contexto:** o dono mandou deixar a Visão Geral idêntica ao mockup R2; etapa 1 de 3: nota contínua e vazão de disco.
**Decisão:** (N2) notas por componente viram rampa linear 0–100 (uso 60/75/90 %, temperatura da CPU 60/70/85 °C, disco 65/80/95 %); exatamente 90 % de uso agora dá 0 (antes 50). (N2) vazão de disco = soma do `disk_usage()` dos processos pelo tempo real entre coletas, só no maior volume; sem leitura mostra a capacidade (RN14a). (N1) a tela mostra só "ler", como o mockup.
**Descartado:** atualizar o `sysinfo` (dependência nova, N3); mostrar "ler e escrever".
**Afeta:** 456bec4 · src-tauri/src/health.rs, coleta/disco.rs, src/screens/Dashboard, docs/regras-de-negocio.md (RN04, RN14g)

## D-089 · 2026-12-24 · agente (N1/N2) · a confirmar com o dono
**Contexto:** etapa 3 do D-074: Detalhe da CPU idêntico ao mockup R2 (`id="cpu"` e `id="cpu-alt"`).
**Decisão:** (N1) cabeçalho das telas Instrumento virou `CabecalhoInstrumento` (Visão Geral e CPU); o gráfico reaproveita o de `GraficoVisaoGeral` sem abas; barra de thread é `Segmentos` de 16 passos. (N2) sem dado, o app diz "Indisponível" em vez de inventar: modelo da CPU (subtítulo "Modelo sem leitura"), Base / máx. e card Processos (a coleta não mede CPU por processo); no lugar do botão "Ativar leitura de sensores" (sem ação no app, como em D-087) ficam os avisos de leitura ausente. Estado em texto (RN13): chip só em Atenção/Crítico no Uso e na Temperatura e nome do estado no rótulo de cada barra de thread. Saíram da tela Boost, Tensão, Consumo, C-states e o gráfico de temperatura (não estão no mockup). A CPU deixou de usar o `Header` comum.
**Descartado:** command Rust novo para modelo, frequência base e processos (escopo e dependência); botão sem ação.
**Afeta:** src/screens/Detalhe/DetalheCpu*, src/components/Instrumento/CabecalhoInstrumento*, src/components/Detalhe, src/screens/Dashboard, src/App.tsx

## D-090 · 2026-12-24 · dono · aprovada
**Contexto:** botão "Ativar leitura de sensores" do mockup R2 (D-074) sem ação; temperatura da CPU e de placas Intel não existe no Windows sem driver de sensor.
**Decisão:** usar o LibreHardwareMonitor (LHM, licença MPL-2.0) como programa auxiliar de leitura de sensores, só no Windows, em 3 pedaços da etapa 2a: (1) documentação, (2) programa auxiliar `sensores-helper` (.NET) que imprime os sensores em JSON, (3) código Rust que o inicia e lê. O LHM carrega um driver (WinRing0/PawnIO) e exige administrador: roda só depois do clique do dono em "Ativar leitura de sensores", com UAC do sistema, processo elevado separado, lista fechada (RN30). Revoga o "Descartado" do LHM nas D-077 e D-078 e abre exceção à regra de dependências do AGENTS.md. Leitura de todos os sensores que a biblioteca oferece ficou como etapa 2b, a decidir depois.
**Canal (dono, 2026-12-24):** o UAC não deixa ligar pipes ao processo elevado, então o auxiliar e o app trocam dados por arquivos na pasta de dados do app (saída por rename atômico, arquivo "parar", PID do app); o app segue sem administrador (D-035).
**Instalação (dono, 2026-12-24):** o app passa a ser instalado para todos os usuários (`bundle.windows.nsis.installMode = "perMachine"`, Program Files), para o auxiliar elevado rodar de local gravável só por administrador; o instalador e as atualizações pedem UAC (a conferir em VM com o updater em modo passive).
**Descartado:** manter só NVML/ADLX; LHM sem administrador (não lê CPU); ler todos os sensores já na 2a; named pipe e TCP local para o canal.
**Afeta:** docs/regras-de-negocio.md (RN30) · docs/arquitetura.md · AGENTS.md (Stack) · futuros `sensores-helper/` e `src-tauri/src/coleta/`

## D-091 · 2026-12-24 · dono · aprovada
**Contexto:** na aba 24 h do gráfico da Visão Geral o "Mínimo" ficava "n/d" porque o resumo por hora (RN28.8) trazia só média e máximo.
**Decisão:** o resumo por hora passa a trazer também o mínimo (`MIN(valor)` na mesma consulta ao vivo, sem migration). A aba 24 h mostra o menor valor das horas. Sem janela de 48 h e sem linha do período anterior: RN02 não muda, a retenção segue 24 h. Por isso a aba 24 h continua diferente do mockup nesse ponto (sem período anterior).
**Descartado:** guardar o mínimo em tabela própria (migration); reter 48 h para comparar com o período anterior.
**Afeta:** src-tauri/src/historico/db.rs, src/hooks/useHistoricoHoras.ts, src/screens/Dashboard · docs/regras-de-negocio.md (RN02, RN28.8)

## D-092 · 2026-12-26 · dono · aprovada
**Contexto:** a D-090 exigia clique no botão "Ativar leitura de sensores" e UAC a cada ativação, com troca de arquivos na pasta de dados do app (gravável pelo usuário).
**Decisão:** os sensores (RN30) ligam sozinhos, sem botão, sem UAC depois da instalação e sem opção de desativar. O instalador NSIS (UAC do instalador = consentimento) registra a tarefa agendada `OtimizaAi-Sensores` (privilégio alto, só sob demanda, ação fixa sem argumentos) e a desinstalação a remove; o app a dispara ao abrir com `schtasks /run`. A troca passa para `%ProgramData%\OtimizaAi\sensores\`, pasta criada pelo auxiliar elevado com escrita só de Administradores/SYSTEM; o auxiliar encerra quando o app deixa de existir. Custo aceito: um auxiliar com poder alto registrado de forma permanente; só conta administradora inicia a tarefa. Revisa a D-090 nos pontos botão, UAC por clique e canal por arquivos na pasta do app. Diferença do mockup R2 (D-074): o botão "Ativar leitura de sensores" e a nota "Pede permissão ao sistema" saem; no lugar da lista Componentes fica só o estado da leitura.
**Descartado:** UAC a cada abertura; tarefa com confirmação na primeira abertura.
**Afeta:** sensores-helper/, src-tauri/instalador-hooks.nsh, src-tauri/tauri.conf.json, src-tauri/src/coleta/sensores_helper.rs, src/hooks/sensores.ts, src/screens/Dashboard · docs/regras-de-negocio.md (RN30) · docs/arquitetura.md · AGENTS.md (Stack)

## D-093 · 2026-12-27 · agente N1 · aprovada
**Contexto:** a tarefa agendada elevada dos sensores é criada pelo instalador (escolha do dono: sem botão, sem UAC a cada uso).
**Decisão:** o instalador só registra `OtimizaAi-Sensores` se `$INSTDIR` estiver em Program Files, sem `..` e com conta sem caracteres de XML; fora disso apaga a tarefa antiga e instala sem sensores. A desinstalação apaga `%ProgramData%\OtimizaAi`. Pendente: testar o `.nsh` numa VM Windows (não compila no Linux).
**Descartado:** registrar a tarefa em qualquer pasta (código elevado sem UAC se a pasta for gravável por usuário comum).
**Afeta:** 367a97e, 13a2d2b · `src-tauri/instalador-hooks.nsh`, `sensores_helper.rs`

## D-094 · 2026-12-27 · dono · aprovada
**Contexto:** auditoria de design das Otimizações: abas com 28 px e contraste 1,39:1 da aba ativa, cinco cópias de CSS de abas, barra indeterminada parada e ícones de carregamento sem girar. O dono viu o mockup `docs/mockups/otimizacoes-menu-2026-12-27.html` com duas variações e escolheu a **B** ("sublinhado com acento de seleção").
**Decisão:** abas sublinhadas de 44 px com barra de 3 px e indicador que desliza, num componente único (`src/components/Abas`), e uma barra indeterminada única (trecho de 38% correndo, 1,5 s). Nasce um acento único de seleção, `#4CC2FF` no escuro e `#005FB8` no claro (tokens `--c-sel`, `--c-onsel`, `--c-selbg`), usado só para seleção, foco e progresso, nunca para estado (Normal, Atenção e Crítico seguem neutro, âmbar e vermelho). Exceção registrada em `docs/visual.md`. A Sidebar e o seletor de janela da Visão Geral seguem presos ao mockup R2.
**Descartado:** variação A (segmentado invertido, só neutros).
**Afeta:** `src/components/Abas`, `src/components/Progresso`, `src/tokens/theme.ts`, `src/styles/globals.css` · `docs/visual.md`
