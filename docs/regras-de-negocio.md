# Regras de negócio — OtimizaAí

Toda regra nova entra aqui antes do código.

## Objetivo

App desktop pessoal (Windows 10/11 x64 e macOS 12+, Apple Silicon e Intel) de monitoramento e otimização de hardware. Dashboard em tempo real, diagnóstico de gargalos e otimizações reversíveis com medição antes/depois. Sem distribuição pública e sem App Store por enquanto.

Deu certo quando: o painel mostra CPU, GPU, RAM, disco, rede e temperatura com atualização ≤ 1 s; o Health Score reflete o estado real da máquina; toda otimização aplicada tem medição antes/depois gravada.

## Perfis, login e dados

- Um único usuário (o dono): lê tudo e aplica otimizações com confirmação. Sem login.
- Tudo fica na máquina; nada sai do dispositivo (telemetria e nuvem fora do escopo).
- Guardado localmente: métricas (séries de 24 h), snapshots de configuração antes de otimizações, log de auditoria das ações aplicadas.
- Sem dado pessoal ou de saúde (LGPD não se aplica). Repositório e testes só com dados fictícios.

## Ações e volta

| Ação | Condição | Tem volta? |
|---|---|---|
| Aplicar otimização | Confirmação explícita + valor anterior guardado | Sim ("Desfazer") |
| Desativar módulo | Nenhuma | Sim |
| Limpar histórico | Confirmação | Não |

## Regras

- **RN01:** coleta a cada 1 s (configurável de 500 ms a 10 s).
- **RN02:** histórico de 24 h no banco local (configurável).
- **RN03:** alerta térmico com temperatura ≥ 85 °C (CPU ou GPU), configurável por componente. Texto: "CPU em [X°C] — acima do limite configurado de [Y°C]". Só alerta na UI e notificação do SO; sem push.
- **RN04:** Health Score de 0–100, média ponderada ajustável em configuração. Pesos: CPU 30, GPU 20, RAM 25 e Disco 15, divididos por 0,90 (≈ 33,3%, 22,2%, 27,8% e 16,7%). A rede não entra na nota. A temperatura entra no score da CPU (vale o pior entre uso e temperatura). Estado: Ok ≥ 80, Atenção ≥ 50, Crítico abaixo.
- **RN05:** nenhuma otimização sem confirmação do usuário e sem guardar o valor anterior de cada item, que permite o "Desfazer". O ponto de restauração do Windows não é exigido (D-035).
- **RN06:** (removida, D-035) o app não reverte sozinho por falta de ganho em 60 s. Onde o ganho é medível (RAM livre, espaço, FPS), o app mostra o antes e o depois como informação, nunca como promessa.
- **RN07:** rollback automático de rede em 60 s se a conexão cair após alteração de rede.
- **RN08:** speed test e testes ativos de rede (inclusive ping) só com consentimento explícito (protege franquia de dados).
- **RN09:** overclock/undervolt só se hardware e SO permitirem; senão, aviso claro (ex.: Apple Silicon não permite).
- **RN10:** drivers só de fontes oficiais, com verificação de assinatura e checksum.
- **RN11:** app consome < 2% de CPU em repouso (só monitoramento passivo). Medição não exigida (D-020); `scripts/medir-consumo.py` (macOS) fica disponível.
- **RN12:** dados de rede são só metadados (processo, volume, destino); nunca conteúdo de pacotes.
- **RN13:** estado nunca indicado só por cor; sempre texto ou símbolo junto.
- **RN14:** erros e mensagens em português direto, com causa e ação sugerida.
- **RN15:** leitura com mais de 5 s é falha da coleta (coleta parada ou travada): a métrica aparece como indisponível e a curva é interrompida, nunca o último valor como se fosse o atual. Se a coleta cair por uma falha interna (pânico) ou travar (10 s sem concluir um ciclo), ela recomeça sozinha após 5 s com um coletor novo, sem repetir as notificações já enviadas (RN17). Enquanto isso a tela mostra a falha, com texto.
- **RN16:** se o banco do histórico não abrir (permissão, disco cheio, arquivo corrompido), o app não fecha: segue com histórico só em memória e mostra na tela um aviso fixo, com a causa e o que fazer. Sem a pasta de dados do app, o banco fica na pasta temporária do sistema, nunca em caminho relativo.
- **RN17:** notificação nativa do sistema quando uma métrica **entra** em Crítico, pelos limites da tela Configurações: uso da CPU ≥ 90%, temperatura da CPU ou da GPU ≥ 85 °C (RN03), RAM ≥ 90%, maior volume do disco ≥ 95%. Atenção não notifica. Uma notificação por entrada: só há outra depois de a métrica cair mais de 5 pontos (% ou °C) abaixo do limite e, no mínimo, 5 min após a anterior (se ainda estiver crítica ao fim do intervalo, notifica então). Leitura com falha não notifica. O texto traz o estado ("Crítico"), a métrica, o valor e o limite. Falha ao enviar não interrompe a coleta. Premissas revisáveis: nível, folga, intervalo e volume.
- **RN18:** limiares editáveis na tela Configurações: uso da CPU e da RAM, maior volume do disco (50% a 100%) e temperatura da CPU e da GPU (60 a 100 °C). Padrões: CPU 90%, RAM 90%, disco 95%, temperaturas 85 °C (RN03, RN17). Valor fora da faixa é recusado com texto que diz o motivo (RN14). O limiar muda o estado "Crítico" na tela e a notificação (RN17); o Health Score (RN04) não muda. A escolha fica no banco local e vale após reabrir. Botão "Restaurar padrão", sem confirmação. O limite de Atenção (Warn) continua fixo e o Crítico precisa ser maior que ele. Premissa revisável: as faixas.
- **RN19:** tema com três opções: Escuro (padrão), Claro e Sistema (segue o do computador). A escolha fica no banco local. No claro, estado continua com texto ou símbolo junto da cor (RN13) e o contraste é conferido.
- **RN20:** fluxo de toda otimização: plano → confirmação → guardar valor anterior → aplicar → "Desfazer". Cada item mostra categoria ("desempenho" ou "privacidade e conforto"), risco, se exige administrador e a fonte do ganho. O texto de ganho vem do valor medido, nunca de promessa de porcentagem.
- **RN21:** otimizações aparecem em três perfis prontos (Jogo, Dia a dia, Privacidade) e num modo Avançado com todos os itens, filtrável por risco. Windows 10 e 11 (Home e Pro) e macOS.
- **RN22:** itens que reduzem proteções (mitigações do processador, VBS/HVCI, Defender, exclusões) podem ser oferecidos, só como opção avançada com aviso claro do risco e "Desfazer" (D-035).
- **RN23:** limpeza de disco: varredura com lista e mapa de tamanhos; sugestões por categoria com motivo e nível de confiança; só itens de confiança Alta vêm pré-marcados; documentos antigos e pastas de nuvem só em "revisar". Apagar vai para a lixeira, com lista gravada antes e "Desfazer limpeza"; "apagar de vez" exige confirmação extra. Nunca sugere sistema, `.git`, chaves, fotos nem pasta de nuvem. Limpeza automática: o app monta a lista, mostra, pede confirmação e só então apaga.
- **RN23a:** a varredura de "Explorar disco" é só leitura e não entra em pasta de nuvem (OneDrive, iCloud, Dropbox, Google Drive): mostra a linha como "Nuvem · não analisada". Pasta sem permissão aparece como "Sem acesso"; links simbólicos não são seguidos. Nunca oferece administrador para ler pasta alheia.
- **RN24:** liberar RAM: lista os processos que mais consomem, o usuário escolhe quais fechar, e o app mostra a RAM livre antes e depois. Nunca fecha processo do sistema nem anticheat. Não esvazia o cache do sistema.
- **RN25:** benchmark de FPS com o usuário jogando: o app mede média, 1% low e frame time (PresentMon) antes e depois das otimizações e mostra o resultado. Jogos com anticheat ficam com o teste desligado até serem testados.
- **RN26:** jogo não instalado: o app compara o computador com os requisitos oficiais do jogo e mostra um semáforo ("roda", "roda com ajustes", "provavelmente não roda") com o critério à vista (CPU, GPU, VRAM, RAM, disco, SO). Nunca mostra FPS exato; uma faixa de FPS com nível de confiança só aparece para jogos de uma lista curada com medições próprias, rotulada "estimativa, não medição". O catálogo de jogos e a tabela de níveis de CPU e GPU ficam dentro do app, sem rede (D-036). Quando o usuário mede um jogo (RN25), o app guarda o erro da estimativa e mostra a precisão real. Teste sem jogar: usa o benchmark do próprio jogo, guiado, medido pelo PresentMon; sem benchmark sintético próprio. Medição de FPS só no Windows na primeira versão; jogo com anticheat fica com o teste desligado.
- **RN27:** ações que exigem administrador pedem a permissão ao sistema e só executam ações de uma lista fechada; alvos (processos, chaves, caminhos) passam por lista de permissão; nunca comando livre vindo da tela.

## Telas

Navegação por sidebar recolhível (MONITORAMENTO, DIAGNÓSTICO, OTIMIZAÇÕES, DRIVERS, HARDWARE; só a primeira existe na Fase 1). Rodapé fixo com temperatura e carga de CPU/GPU.

| Tela | O que mostra |
|---|---|
| Visão Geral | Health Score, cards CPU/GPU/RAM/Disco/Rede/Temperatura, gráficos de área em tempo real |
| CPU | Uso por núcleo, frequência, boost, temperatura, tensão, consumo, C-states |
| GPU | Uso, VRAM, clocks, temperatura, consumo, ventoinha, throttling |
| RAM | Uso, cache, swap, pressão, frequência/timings |
| Disco | Uso, IOPS, latência, throughput, S.M.A.R.T., temperatura |
| Rede | Banda por interface/processo, ping, jitter, Wi-Fi (básico na Fase 1) |
| Configurações | Intervalo de coleta, limites de alerta, tema |

## Fases

- **Fase 1:** monitoramento, histórico, Health Score, alertas.
- **Fase 2:** diagnóstico inteligente, benchmarks, speed test, limiares editáveis, tema claro.
- **Fase 3:** otimizações de software, rede e jogos (limpeza de disco, RAM, inicialização, benchmark de FPS, ajustes de Windows e macOS, drivers).
- **Fase 4:** GPU e S.M.A.R.T. reais (NVML/Metal), temperaturas sem drivers. Antecipado a pedido do dono: uso e nome da GPU no macOS.
- **Fase 5:** overclock/undervolt (NVML/NVAPI, ADL/ADLX).
- **Futuro:** overlay estilo RTSS, auto-update.

## Premissas revisáveis

| # | Premissa | Revisar até |
|---|---|---|
| P01 | Textos de erro em português direto | Fase 2 |
| P02 | Histórico padrão de 24 h | Fase 2 |
| P03 | Pesos do Health Score (RN04); rede fora da nota | Fase 2 |
| P04 | Dados de GPU e temperatura são best-effort (variam por SO/driver); uso e nome da GPU só no macOS por enquanto | Fase 4 |
| P05 | Faixas dos limiares editáveis (RN18) | Fase 2 |
