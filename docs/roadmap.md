# Roadmap — OtimizaAí

## Onde parei
- **Último:** 2026-12-05 · app `.app` abre no macOS (correção do fechamento na primeira abertura, 40ade14).
- **Bloqueado:** —
- **Próximo:** telas de detalhe e nova rodada dos testes finais.

## Agora
—

## Próximo
- [feature] Telas de detalhe CPU, GPU, RAM, Disco e Rede (`App.tsx` só renderiza Dashboard ou Configurações; os itens da sidebar só trocam o título). Os gráficos de 5 min leem `get_historico`.
- [feature] Disparar a notificação nativa quando uma métrica passa do limiar (plugin registrado em `lib.rs`, sem chamada na UI).
- [teste] Repetir o testador completo (`cargo test` já passa).
- [teste] Repetir `seguranca` completo após as 4 correções da etapa 11, e rodar o `testador-usuario` (nunca rodou).
- [teste] Testes de coleta (`cpu.rs`, `gpu.rs`, `rede.rs`) só checam valores montados no teste e `saude_ok` em `lib.rs` é placeholder; injetar fonte de dados e validar a leitura real.
- [teste] Trocar o benchmark simbólico de RN11 (`src/benchmark/consumo.test.ts`) por medição real de CPU% do processo.
- [bug] Banco que não abre (permissão, disco cheio, corrompido) ainda derruba o app sem aviso (`lib.rs`); o caminho alternativo relativo também precisa de revisão.
- [teste] Integração do histórico com arquivo real (reabertura, persistência) e `Db::abrir` no Windows.
- [docs] `AGENTS.md` cita o branch `agente/otimizaai` e commits pelo runner; o trabalho está no `dev`.
- [bug] Conferir com o app no .app: 63 registros em 192 s (esperado 1 por segundo) e ~5% de um núcleo em 60 s no processo principal (RN11 pede < 2%); causa não investigada.

## Depois
- Fase 2: diagnóstico inteligente, benchmarks, speed test com consentimento (RN08), ping/jitter, limiares editáveis (hoje só leitura), tema claro.
- Fase 3: otimizações de software e rede. Fase 4: drivers, GPU e S.M.A.R.T. reais. Fase 5: overclock.

## Esperando você
—

## Feito
- 2026-11-22 · Etapas 1–10 aprovadas pelo testador: fundação (465a97f), dashboard e tema (511bd11), coleta CPU (b2fbc1f), GPU (292e5b3), RAM (9f4cbe9), disco (896c44a), rede (7e1a8e1), histórico SQLite (7583e3a), Health Score e alertas (8568242), preparação dos testes finais (d3ad009).
- Etapa 11 (676d000): 4 correções de segurança (caminho do banco, `unwrap` em Mutex, validação de `tipo`, purge ao iniciar). Testador finalizou INCOMPLETO por falta do `cargo`.
- 2026-11-26 · Rust instalado (rustc/cargo 1.100.0); código ajustado ao `sysinfo` 0.32 e teste de Health Score corrigido (509f885). Testador rápido APROVADO: cargo 22, UI 30, tipos e lint ok.
- 2026-12-05 · App fechava na primeira abertura (pasta do banco não existia), corrigido (40ade14). Testador rápido APROVADO: cargo 24, UI 30, tipos e lint ok.
