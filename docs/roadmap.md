# Roadmap — OtimizaAí

## Onde parei
- **Último:** etapa 11 (correções de segurança no `lib.rs`), commit 676d000.
- **Bloqueado:** testes finais incompletos: sem Rust instalado, `cargo test` nunca rodou.
- **Próximo:** telas de detalhe e nova rodada dos testes finais.

## Agora
—

## Próximo
- [feature] Telas de detalhe CPU, GPU, RAM, Disco e Rede (`App.tsx` só renderiza Dashboard ou Configurações; os itens da sidebar só trocam o título). Os gráficos de 5 min leem `get_historico`.
- [feature] Disparar a notificação nativa quando uma métrica passa do limiar (plugin registrado em `lib.rs`, sem chamada na UI).
- [seguranca] Definir uma CSP restritiva na WebView (`tauri.conf.json`, hoje `null`); proposta, aguardando ok do dono (D-009).
- [teste] Rodar `cargo test` e repetir o testador completo (depende do Rust instalado).
- [teste] Repetir `seguranca` completo após as 4 correções da etapa 11, e rodar o `testador-usuario` (nunca rodou).
- [teste] Trocar o benchmark simbólico de RN11 (`src/benchmark/consumo.test.ts`) por medição real de CPU% do processo.

## Depois
- Fase 2: diagnóstico inteligente, benchmarks, speed test com consentimento (RN08), ping/jitter, limiares editáveis (hoje só leitura), tema claro.
- Fase 3: otimizações de software e rede. Fase 4: drivers, GPU e S.M.A.R.T. reais. Fase 5: overclock.

## Esperando você
- Instalar o Rust (`rustup`): sem ele o `cargo test` e o app Tauri não compilam.

## Feito
- 2026-11-22 · Etapas 1–10 aprovadas pelo testador: fundação (465a97f), dashboard e tema (511bd11), coleta CPU (b2fbc1f), GPU (292e5b3), RAM (9f4cbe9), disco (896c44a), rede (7e1a8e1), histórico SQLite (7583e3a), Health Score e alertas (8568242), preparação dos testes finais (d3ad009).
- Etapa 11 (676d000): 4 correções de segurança (caminho do banco, `unwrap` em Mutex, validação de `tipo`, purge ao iniciar). Testador finalizou INCOMPLETO por falta do `cargo`.
