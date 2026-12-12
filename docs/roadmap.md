# Roadmap — OtimizaAí

## Onde parei
- **Último:** 2026-12-12 · tema claro Console (RN19, 1b54ee3); revisor e testador APROVADOS.
- **Bloqueado:** —
- **Próximo:** conferir o tema claro com o app aberto; acertos visuais (dependem do dono dizer onde vê "MBPS" e o que mudar no texto do banco).

## Agora
—

## Próximo
- [visual] Conferir o tema claro com o app aberto, comparando com `docs/mockups/tema-claro-b-console-2026-12-12.html`.
- [melhoria] Evitar o flash escuro ao abrir com tema Claro (guardar a escolha também em `localStorage`).
- [melhoria] Borda dos controles no escuro (`#3A3A3A`, 1,6:1) abaixo de 3:1.
- [visual] Card de Rede mostra "MBPS" em maiúsculas (não reproduzido no código: nenhum estilo põe a unidade em caixa alta); revisar o texto de falha do banco em `GraficoHistorico.tsx`.
- [teste] No Mac e no Windows: compilar, rodar os testes de macOS, `Db::abrir` no Windows e telas em 800x600.
- [teste] `testador-usuario` (nunca rodou) e teste de ponta a ponta coleta → tela.
- [teste] No Windows, com VPN ligada: o sysinfo pode omitir interface sem endereço físico.
- [teste] Leitura de GPU em Mac Intel ou com duas GPUs não conferida (nome e escolha do acelerador).
- [teste] No Mac, com a janela oculta por alguns minutos, conferir um ponto por segundo no banco (App Nap) e que o app abre.

- [limpeza] `saude_disco` (`disco.rs`) e o campo `saude` em `useMetricaDisco.ts` ficaram sem uso.
- [ajuste] Faixas mínimas da RN18 (50% e 60 °C) são inalcançáveis: o Warn fixo (75%, 70 °C) exige Crit maior. Rever faixas ou nota.

## Depois
- Fase 2: diagnóstico inteligente, benchmarks, speed test com consentimento (RN08), ping/jitter, limiares editáveis (hoje só leitura), tema claro.
- Fase 3: otimizações de software e rede. Fase 4: drivers, GPU e S.M.A.R.T. reais. Fase 5: overclock.

## Esperando você
- Confirmar (D-027): coleta recomeça 5 s após um pânico.
- Confirmar (D-029): coleta recomeça após 10 s sem ciclo concluído, mais 5 s de espera.
- Confirmar (D-031): faixas e regras de detalhe da RN18 (Warn fixo, Crit > Warn).
- Health Score: critério da nota de rede (hoje sempre 100, P03). Sem leitura, GPU (Windows) e temperatura da CPU ainda contam como 100.

## Feito
- 2026-12-12 · tema claro Console com Escuro/Claro/Sistema, guardado no banco (1b54ee3) · revisor e testador rápido APROVADOS: cargo 87, UI 173, tipos e lint ok. Visual não conferido com o app aberto.
- 2026-12-12 · limiar Crítico editável em Configurações, guardado no banco (bd6f2b0) · revisor e testador rápido APROVADOS: cargo 82, UI 117, tipos e lint ok. Tela não aberta no app.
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
