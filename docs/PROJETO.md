# Projeto: OtimizaAí

> Aprovado pelo dono em (pendente — validação 1 do `novo-projeto`). Toda regra nova entra aqui antes do código.

## 1. Problema e objetivo

- **Hoje:** Ferramentas de monitoramento existentes são ou multiplataforma mas superficiais (Activity Monitor), ou profundas mas só Windows e com visual datado (HWiNFO, MSI Afterburner). Não há uma ferramenta que una visibilidade total, diagnóstico inteligente e otimizações com medição antes/depois em Windows e macOS num mesmo app moderno.
- **Objetivo:** App desktop de monitoramento e otimização para uso pessoal, Windows + macOS, com dashboard em tempo real, diagnóstico de gargalos e otimizações reversíveis com comprovação de ganho.
- **Deu certo quando:** O painel em tempo real mostra CPU, GPU, RAM, disco, rede e temperatura com atualização ≤ 1 s; o History Score reflete um estado real da máquina; toda otimização aplicada tem medição antes/depois gravada.

## 2. Plataformas

Windows 10/11 (x64) e macOS 12+ (Apple Silicon + Intel) · Uso pessoal · Sem distribuição pública por enquanto · Sem App Store

## 3. Perfis e permissões

| Perfil | Acesso |
|---|---|
| Único usuário (dono) | Lê tudo; aplica otimizações com confirmação |

Sem autenticação multi-usuário. O serviço privilegiado (coleta de baixo nível) roda separado da UI via IPC.

## 4. Login e conta

Sem login. App local, dados ficam na máquina. Nenhum dado sai do dispositivo por padrão (telemetria opt-in, fora desta versão).

## 5. Fluxos principais (Fase 1)

`Iniciar app → Serviço de coleta sobe → UI conecta via IPC → Dashboard atualiza a cada 1 s`

`Dashboard → Selecionar métrica → Ver histórico das últimas 24 h com gráfico de série temporal`

| Ação | Condição | Tem volta? |
|---|---|---|
| Aplicar otimização | Snapshot tirado + confirmação explícita | Sim — botão "Desfazer" |
| Desativar módulo | Sem condição | Sim |
| Limpar histórico | Confirmação do usuário | Não |

## 6. Regras de negócio

- **RN01:** Coleta de métricas a cada **1 segundo** (intervalo padrão configurável: 500 ms a 10 s).
- **RN02:** Histórico retido por **24 horas** no banco local (padrão configurável).
- **RN03:** Alerta térmico disparado quando temperatura ≥ **85 °C** (CPU ou GPU); configurável por componente.
- **RN04:** Health Score de 0–100 calculado como média ponderada: CPU (20%), GPU (20%), RAM (20%), Disco (20%), Rede (10%), Temperatura (10%). Fórmula ajustável em configuração.
- **RN05:** Nenhuma otimização aplicada sem ponto de restauração criado antes.
- **RN06:** Toda otimização permanece ativa apenas se ganho comprovado na medição após **60 segundos**; caso contrário, revertida automaticamente.
- **RN07:** Rollback de rede automático em **60 segundos** se a conexão cair após uma alteração de rede.
- **RN08:** Speed test e testes ativos de rede só executam com consentimento explícito do usuário (proteção de franquia de dados).
- **RN09:** Overclock/undervolt só disponível se hardware e SO permitirem; exibe aviso claro quando não for possível (ex.: Apple Silicon não permite).
- **RN10:** Drivers instalados somente de fontes oficiais com verificação de assinatura e checksum.
- **RN11:** App consome < **2% de CPU** em estado de repouso (somente monitoramento passivo, sem otimização ativa).

## 7. Telas e navegação (Fase 1)

| Tela | Localização | O que mostra |
|---|---|---|
| Dashboard | Tela principal (sidebar: "Visão Geral") | Health Score, cards de CPU/GPU/RAM/Disco/Rede/Temperatura, gráficos de área em tempo real |
| Detalhe de CPU | Sidebar: MONITORAMENTO > CPU | Uso por núcleo/thread, freq., clock boost, temp., tensão, consumo, C-states |
| Detalhe de GPU | Sidebar: MONITORAMENTO > GPU | Uso, VRAM, clocks, temp., consumo, fan, throttling |
| Detalhe de RAM | Sidebar: MONITORAMENTO > RAM | Uso, cache, swap/pagefile, pressão, freq./timings |
| Detalhe de Disco | Sidebar: MONITORAMENTO > Disco | Uso, IOPS, latência, throughput, S.M.A.R.T., temperatura |
| Detalhe de Rede | Sidebar: MONITORAMENTO > Rede | Banda por interface/processo, ping, jitter, Wi-Fi (Fase 1 básico) |
| Configurações | Sidebar: rodapé ⚙ | Intervalo de coleta, limites de alerta, tema |

Navegação: **sidebar** esquerda com categorias recolhíveis (MONITORAMENTO, DIAGNÓSTICO, OTIMIZAÇÕES, DRIVERS, HARDWARE — fases futuras). Rodapé da sidebar: temperatura e carga de CPU/GPU sempre visíveis.

## 8. Textos

- **Erros e sucesso:** PREMISSA — textos em português, diretos; erros mostram causa e ação sugerida.
- **Alertas de temperatura:** "CPU em [X°C] — acima do limite configurado de [Y°C]"
- **Sem notificações push** (Fase 1) — só alertas na UI.

## 9. Dados

- **Guardados localmente:** métricas de hardware (séries temporais, 24 h), snapshots de configuração antes de otimizações, log de auditoria de ações aplicadas.
- **Pessoais/saúde:** nenhum dado pessoal ou de saúde. LGPD não se aplica (uso pessoal, sem backend).
- **Arquivos:** banco SQLite local (`~/.otimizaai/history.db`), config JSON (`~/.otimizaai/config.json`), snapshots em `~/.otimizaai/snapshots/`.
- **Dados iniciais:** métricas coletadas em tempo real. Nenhum dado externo. Repositório só com dados fictícios.

## 10. Integrações

| Integração | Fase 1 | Fases futuras |
|---|---|---|
| LibreHardwareMonitor (Windows) | Coleta de sensores (temperaturas, tensão, consumo) | — |
| WMI / PDH / ETW (Windows) | Métricas de processo, disco, rede | Drivers, overclock |
| IOKit / powermetrics (macOS) | Temperaturas, consumo, ventoinhas | — |
| sysinfo (crate Rust, cross-platform) | CPU, RAM, disco, rede básico | — |
| NVML / NVAPI (NVIDIA) | — | Fase 5 (overclock GPU) |
| ADL / ADLX (AMD) | — | Fase 5 (overclock GPU) |
| Speed test (librespeed ou similar) | — | Fase 2 (rede) |

## 11. Fora desta versão (Fase 1)

- Diagnóstico inteligente e Health Score detalhado (Fase 2)
- Benchmarks integrados (Fase 2)
- Otimizações de software e rede (Fase 3)
- Gerenciamento de drivers (Fase 4)
- Overclock/undervolt (Fase 5)
- Overlay estilo RTSS (futuro)
- Auto-update do app (futuro)
- Telemetria opt-in e nuvem (fora do escopo)

## 12. Premissas revisáveis

O desenvolvedor **pode** criar premissas (valor conservador, `PREMISSA:` no código, listado aqui).

| # | Premissa | Onde | Revisar até |
|---|---|---|---|
| P01 | Textos de erro em português direto | UI, mensagens de alerta | Fase 2 |
| P02 | Intervalo de histórico padrão = 24 h | config.json, RN02 | Fase 2 |
| P03 | Pesos do Health Score (RN04) | motor de cálculo | Fase 2 |
