# Roadmap — OtimizaAí

## Onde parei
- **Último:** 2026-12-06 · consumo: menos releitura de disco e sensores, WAL, rede dividida pelo tempo, script de medição que reprova (7e27bb6); revisor e testador aprovaram, medição real pendente.
- **Bloqueado:** —
- **Próximo:** medir o consumo real com `scripts/medir-consumo.py` (bug de RN11 aberto) e gravação do histórico fora da janela.

## Agora
—

## Próximo
- [bug] Card RAM usa limiar `>` e o detalhe usa `>=`; a curva dos cards não mostra o buraco depois de falha da coleta.
- [bug] Histórico só é purgado ao abrir o app (RN de 24 h).
- [visual] Conferir as telas em 800x600; mostrar o topo da escala no card de Rede.
- [feature] Disparar a notificação nativa quando uma métrica passa do limiar (plugin registrado em `lib.rs`, sem chamada na UI).
- [teste] Repetir o testador completo (`cargo test` já passa).
- [teste] Repetir `seguranca` completo após as 4 correções da etapa 11, e rodar o `testador-usuario` (nunca rodou).
- [teste] Testes de coleta (`cpu.rs`, `gpu.rs`, `rede.rs`) só checam valores montados no teste e `saude_ok` em `lib.rs` é placeholder; injetar fonte de dados e validar a leitura real.
- [bug] Banco que não abre (permissão, disco cheio, corrompido) ainda derruba o app sem aviso (`lib.rs`); o caminho alternativo relativo também precisa de revisão.
- [teste] Integração do histórico com arquivo real (reabertura, persistência) e `Db::abrir` no Windows.
- [docs] `AGENTS.md` cita o branch `agente/otimizaai` e commits pelo runner; o trabalho está no `dev`.
- [bug] Consumo acima da RN11 (< 2%): última medição antiga com ~7,5% de um núcleo. Aberto até `scripts/medir-consumo.py` (60 s, app aberto) sair com APROVADO. RN11 no Windows sem validação.
- [bug] Histórico só grava com a janela ativa: a gravação é `setInterval` na UI (`useMetricaCpu.ts`, `useMetricaDisco.ts`); janela oculta ou Mac suspenso deixa buracos. Mover a coleta para o Rust muda a arquitetura (decidir com o dono).
- [teste] Leitura de GPU em Mac Intel ou com duas GPUs não conferida (nome e escolha do acelerador).

## Depois
- Fase 2: diagnóstico inteligente, benchmarks, speed test com consentimento (RN08), ping/jitter, limiares editáveis (hoje só leitura), tema claro.
- Fase 3: otimizações de software e rede. Fase 4: drivers, GPU e S.M.A.R.T. reais. Fase 5: overclock.

## Esperando você
- Health Score: critério da nota de rede (hoje sempre 100, P03). Sem leitura, GPU (Windows) e temperatura da CPU ainda contam como 100.
- Confirmar (D-013): gráfico de detalhe relê a cada 5 s e interrompe a linha em buracos acima de 15 s.
- Confirmar (D-013): Normal/Atenção/Crítico usa os limiares da tela Configurações.

## Feito
- 2026-11-22 · Etapas 1–10 aprovadas pelo testador: fundação (465a97f), dashboard e tema (511bd11), coleta CPU (b2fbc1f), GPU (292e5b3), RAM (9f4cbe9), disco (896c44a), rede (7e1a8e1), histórico SQLite (7583e3a), Health Score e alertas (8568242), preparação dos testes finais (d3ad009).
- Etapa 11 (676d000): 4 correções de segurança (caminho do banco, `unwrap` em Mutex, validação de `tipo`, purge ao iniciar). Testador finalizou INCOMPLETO por falta do `cargo`.
- 2026-11-26 · Rust instalado (rustc/cargo 1.100.0); código ajustado ao `sysinfo` 0.32 e teste de Health Score corrigido (509f885). Testador rápido APROVADO: cargo 22, UI 30, tipos e lint ok.
- 2026-12-05 · App fechava na primeira abertura (pasta do banco não existia), corrigido (40ade14). Testador rápido APROVADO: cargo 24, UI 30, tipos e lint ok.
- 2026-12-05 · Telas de detalhe com gráficos de 5 min; corrigidos histórico vazio e Mbps (0b7bceb, 7e7c23e). Revisor e testador APROVADOS na 2ª tentativa: UI 68, cargo 26.
- 2026-12-05 · Valores inventados removidos da tela; estado escrito nos cards (0be50c2, 1cdce55). Revisor e testador APROVADOS na 2ª tentativa: UI 86, cargo 26.
- 2026-12-05 · GPU lida pelo IOKit no macOS (66d81f9). Revisor e testador APROVADOS: UI 86, cargo 31.
