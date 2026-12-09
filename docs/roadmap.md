# Roadmap — OtimizaAí

## Onde parei
- **Último:** 2026-12-09 · notificação nativa quando uma métrica entra em Crítico (64d2717); testes passaram.
- **Bloqueado:** —
- **Próximo:** reiniciar a coleta se a thread parar.

## Agora
—

## Próximo
- [visual] Conferir as telas em 800x600; mostrar o topo da escala no card de Rede.
- [teste] Repetir o testador completo (`cargo test` já passa).
- [teste] Repetir `seguranca` completo após as 4 correções da etapa 11, e rodar o `testador-usuario` (nunca rodou).
- [teste] Testes de coleta (`cpu.rs`, `gpu.rs`, `rede.rs`) só checam valores montados no teste e `saude_ok` em `lib.rs` é placeholder; injetar fonte de dados e validar a leitura real.
- [teste] Integração do histórico com arquivo real (reabertura, persistência) e `Db::abrir` no Windows.
- [teste] Leitura de GPU em Mac Intel ou com duas GPUs não conferida (nome e escolha do acelerador).
- [teste] No Mac, com a janela oculta por alguns minutos, conferir um ponto por segundo no banco (App Nap) e que o app abre.
- [bug] Se a thread de coleta parar, só reabrir o app volta a coletar (`historico/gravacao.rs`).

## Depois
- Fase 2: diagnóstico inteligente, benchmarks, speed test com consentimento (RN08), ping/jitter, limiares editáveis (hoje só leitura), tema claro.
- Fase 3: otimizações de software e rede. Fase 4: drivers, GPU e S.M.A.R.T. reais. Fase 5: overclock.

## Esperando você
- Confirmar (D-025): só Crítico notifica; repete após cair mais de 5 pontos e passar 5 min; no disco vale o maior volume. Um pico de 1 s de CPU já notifica.
- Conferir a notificação no app instalado (Windows e macOS); só testada com envio simulado.
- Confirmar (D-024): banco que não abre → segue em memória com aviso na tela (RN16); sem pasta de dados, usa `temp_dir()/OtimizaAi/`.
- Conferir no app aberto o aviso do banco (pasta sem permissão de escrita); só testado por teste automático.
- Confirmar: leitura vence depois de 5 s (RN15); se o intervalo de coleta virar configurável, o limite acompanha.
- Health Score: critério da nota de rede (hoje sempre 100, P03). Sem leitura, GPU (Windows) e temperatura da CPU ainda contam como 100.
- Confirmar (D-013): gráfico de detalhe relê a cada 5 s e interrompe a linha em buracos acima de 15 s.
- Confirmar (D-013): Normal/Atenção/Crítico usa os limiares da tela Configurações.

## Feito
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
