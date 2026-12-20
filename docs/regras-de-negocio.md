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
- **RN01a:** a "interface de rede principal" (Dashboard, tela de Rede, histórico) é a de maior tráfego (down + up) entre as **físicas**. Adaptadores cujo nome contém "LightWeight Filter", "Virtual", "vEthernet", "VPN", "VMware", "VirtualBox", "Npcap", "Bluetooth", "Loopback", "Teredo", "isatap" ou "WAN Miniport" (sem diferenciar maiúsculas) não entram; se todos forem assim, não se filtra. Empate de tráfego (rede parada) vai para a de maior total acumulado. Na tela, a escolhida só troca quando outra tem mais que o dobro do tráfego dela (para não alternar a cada segundo); o histórico gravado não tem essa histerese.
- **RN02:** histórico de 24 h no banco local (configurável).
- **RN03:** alerta térmico com temperatura ≥ 85 °C (CPU ou GPU), configurável por componente. Texto: "CPU em [X°C] — acima do limite configurado de [Y°C]". Só alerta na UI e notificação do SO; sem push.
- **RN04:** Health Score de 0–100, média ponderada ajustável em configuração. Pesos: CPU 30, GPU 20, RAM 25 e Disco 15, divididos por 0,90 (≈ 33,3%, 22,2%, 27,8% e 16,7%). A rede não entra na nota. A temperatura entra no score da CPU (vale o pior entre uso e temperatura). Estado: Ok ≥ 80, Atenção ≥ 50, Crítico abaixo.
- **RN05:** nenhuma otimização sem confirmação do usuário e sem guardar o valor anterior de cada item, que permite o "Desfazer". O ponto de restauração do Windows não é exigido (D-035).
- **RN06:** (removida, D-035) o app não reverte sozinho por falta de ganho em 60 s. Onde o ganho é medível (RAM livre, espaço, FPS), o app mostra o antes e o depois como informação, nunca como promessa.
- **RN07:** toda alteração de rede (RN24c.2) volta sozinha em 60 s se o usuário não clicar em "Manter". O app não testa a rede para saber se caiu (RN08); vale só a contagem e o clique do usuário.
- **RN08:** speed test e testes ativos de rede (inclusive ping) só com consentimento explícito (protege franquia de dados).
- **RN08a:** (D-059) consentimento a cada teste, sem aceite guardado, sem teste agendado nem em segundo plano. O aviso antes de cada teste diz: o destino (`speed.cloudflare.com`), que o IP do usuário chega a esse servidor e, no speed test, a estimativa de dados gastos. Um teste por vez, com botão Cancelar. O destino é fixo no código (nunca vem da tela). Ping = latência de conexão TCP (não ICMP), 10 amostras, mediana, jitter (desvio médio entre amostras consecutivas) e perda. Speed test: só download, até 15 s ou 100 MB, o que vier primeiro (D-061); velocidade = bytes recebidos ÷ tempo, sem contar a conexão; se chegar aos 100 MB antes dos 15 s, a tela diz "acima de X Mbps"; se a Cloudflare não responder, limitar ou recusar, a tela diz que o teste está indisponível, em texto claro. Resultado só na tela, sem histórico. Os testes nunca alimentam o rollback da RN07.
- **RN09:** overclock/undervolt só se hardware e SO permitirem; senão, aviso claro (ex.: Apple Silicon não permite).
- **RN10:** drivers só de fontes oficiais, com verificação de assinatura e checksum. Nesta fase o app só lê os drivers instalados e indica a página oficial do fabricante e a abre no navegador padrão (só domínio da lista fechada); não baixa nem instala (RN24c.1).
- **RN11:** app consome < 2% de CPU em repouso (só monitoramento passivo). Medição não exigida (D-020); `scripts/medir-consumo.py` (macOS) fica disponível.
- **RN12:** dados de rede são só metadados (processo, volume, destino); nunca conteúdo de pacotes.
- **RN13:** estado nunca indicado só por cor; sempre texto ou símbolo junto.
- **RN14:** erros e mensagens em português direto, com causa e ação sugerida.
- **RN15:** leitura com mais de 5 s é falha da coleta (coleta parada ou travada): a métrica aparece como indisponível e a curva é interrompida, nunca o último valor como se fosse o atual. Se a coleta cair por uma falha interna (pânico) ou travar (10 s sem concluir um ciclo), ela recomeça sozinha após 5 s com um coletor novo, sem repetir as notificações já enviadas (RN17). Enquanto isso a tela mostra a falha, com texto.
- **RN16:** se o banco do histórico não abrir (permissão, disco cheio, arquivo corrompido), o app não fecha: segue com histórico só em memória e mostra na tela um aviso fixo, com a causa e o que fazer. Sem a pasta de dados do app, o banco fica na pasta temporária do sistema, nunca em caminho relativo.
- **RN17:** notificação nativa do sistema quando uma métrica **entra** em Crítico, pelos limites da tela Configurações: uso da CPU ≥ 90%, temperatura da CPU ou da GPU ≥ 85 °C (RN03), RAM ≥ 90%, maior volume do disco ≥ 95%. Atenção não notifica. Uma notificação por entrada: só há outra depois de a métrica cair mais de 5 pontos (% ou °C) abaixo do limite e, no mínimo, 5 min após a anterior (se ainda estiver crítica ao fim do intervalo, notifica então). Leitura com falha não notifica. O texto traz o estado ("Crítico"), a métrica, o valor e o limite. Falha ao enviar não interrompe a coleta. Premissas revisáveis: nível, folga, intervalo e volume.
- **RN14a:** leitura que o sistema não entrega nunca aparece só como "Indisponível": a tela diz o motivo em uma frase. O Rust devolve o motivo junto da métrica (`temperatura_motivo` na CPU e na GPU, `uso_motivo` na GPU): `sem_sensor_no_windows` ("o Windows não expõe a temperatura sem um driver de sensor"; no Windows o `sysinfo` só lista um sensor chamado "Computer"), `sem_sensor`, `leitura_invalida`, `contador_indisponivel`, `sem_dados`, `sem_leitura_neste_sistema`. Esta etapa só explica; não lê temperatura de outra fonte.
- **RN14b:** uso da GPU no Windows vem do contador de desempenho `GPUEngine` (WMI), como o Gerenciador de Tarefas: soma os processos por adaptador e tipo de engine (3D, Copy, VideoDecode...) e vale o tipo mais ocupado, no máximo 100%. **PREMISSA:** com mais de um adaptador vale o mais ocupado, porque o app mostra uma GPU só. A consulta custa mais que a coleta de 1 s, então roda no máximo a cada 2,5 s e a leitura anterior é reaproveitada (RN11). Falha vira "sem leitura" com motivo, nunca erro nem zero inventado.
- **RN14c:** a VRAM da placa de vídeo no Windows (RN26) vem do registro (`HardwareInformation.qwMemorySize`, 64 bits, em `HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11cd-bfc1-08002be10318}`, ligado à placa pelo `DriverDesc` igual ao nome), só leitura. O `AdapterRAM` do WMI tem 32 bits e satura em 4095 MB; ele só vale como alternativa quando o registro não traz a placa, e a partir de 4095 MB é marcado como "pode estar truncado" (o veredito então usa a tabela de níveis ou diz que não sabe, como antes).
- **RN18:** limiares editáveis na tela Configurações: uso da CPU e da RAM, maior volume do disco (50% a 100%) e temperatura da CPU e da GPU (60 a 100 °C). Padrões: CPU 90%, RAM 90%, disco 95%, temperaturas 85 °C (RN03, RN17). Valor fora da faixa é recusado com texto que diz o motivo (RN14). O limiar muda o estado "Crítico" na tela e a notificação (RN17); o Health Score (RN04) não muda. A escolha fica no banco local e vale após reabrir. Botão "Restaurar padrão", sem confirmação. O limite de Atenção (Warn) continua fixo e o Crítico precisa ser maior que ele. Premissa revisável: as faixas.
- **RN19:** tema com três opções: Escuro (padrão), Claro e Sistema (segue o do computador). A escolha fica no banco local. No claro, estado continua com texto ou símbolo junto da cor (RN13) e o contraste é conferido.
- **RN20:** fluxo de toda otimização: plano → confirmação → guardar valor anterior → aplicar → "Desfazer". Cada item mostra categoria ("desempenho" ou "privacidade e conforto"), risco, se exige administrador e a fonte do ganho. O texto de ganho vem do valor medido, nunca de promessa de porcentagem.
- **RN21:** otimizações aparecem em três perfis prontos (Jogo, Dia a dia, Privacidade) e num modo Avançado com todos os itens, filtrável por risco. Windows 10 e 11 (Home e Pro) e macOS.
- **RN22:** itens que reduzem proteções (mitigações do processador, VBS/HVCI, Defender, exclusões) podem ser oferecidos, só como opção avançada com aviso claro do risco e "Desfazer" (D-035).
- **RN23:** limpeza de disco: varredura com lista e mapa de tamanhos; sugestões por categoria com motivo e nível de confiança; só itens de confiança Alta vêm pré-marcados; documentos antigos e pastas de nuvem só em "revisar". Apagar vai para a lixeira, com lista gravada antes e "Desfazer limpeza"; "apagar de vez" exige confirmação extra. Nunca sugere sistema, `.git`, chaves, fotos nem pasta de nuvem. Limpeza automática: o app monta a lista, mostra, pede confirmação e só então apaga.
- **RN23a:** a varredura de "Explorar disco" é só leitura e não entra em pasta de nuvem (OneDrive, iCloud, Dropbox, Google Drive): mostra a linha como "Nuvem · não analisada". Pasta sem permissão aparece como "Sem acesso"; links simbólicos não são seguidos. Nunca oferece administrador para ler pasta alheia.
- **RN23b (Limpeza, detalhe):**
  1. **Categorias** (lista fechada por SO; a tela manda só ids de um plano gerado pelo backend, D-035). *Alta* (pré-marcada): temporários do usuário com mais de 7 dias; só as pastas de cache dos navegadores (nunca cookies, senhas ou histórico); relatórios de falha com mais de 30 dias. *Média* (só em "revisar"): cache por app, logs com mais de 30 dias, miniaturas (Windows), instaladores (`.exe .msi .dmg .pkg`) e documentos em Downloads com mais de 90 dias. Lixeira do sistema: só em "revisar" e só como "apagar de vez". // PREMISSA: 7, 30 e 90 dias.
  2. **Nunca entra:** sistema (Windows, Program Files, ProgramData, System Volume Information; `/System`, `/Library`, `/usr`, `/private`, `/Applications`), `.git`, chaves e cofres (`.ssh`, `.gnupg`, `*.pem *.key *.pfx *.p12 *.kdbx`), fotos e vídeos, qualquer pasta de nuvem em qualquer componente do caminho (RN23a), links simbólicos e junções, pasta sem acesso.
  3. **Antes de apagar** o backend refaz o plano: caminho canônico dentro da raiz permitida, não é link, mesmo tamanho e data da listagem; senão o item é pulado.
  4. **Registro gravado antes de apagar** (SQLite): por limpeza (`id`, data, estado) e por item (caminho original, tipo, bytes, data, categoria, estado, referência na lixeira, motivo). Estados: `pendente`, `na_lixeira`, `pulado`, `restaurado`, `indisponivel`, `apagado_de_vez`. Item só vira `na_lixeira` depois de conferido; itens `pendente` de limpeza interrompida são reconciliados ao abrir. Registro guardado por 30 dias. // PREMISSA: 30 dias.
  5. **Em uso ou sem permissão:** pulado, com o motivo; nunca pede administrador; a limpeza continua e o resumo diz quantos foram pulados.
  6. **Resumo honesto:** "X MB movidos para a lixeira"; o espaço só volta ao esvaziá-la.
  7. **Desfazer limpeza:** restaura os itens `na_lixeira`. Se o caminho original já existe, não sobrescreve: pula e avisa. Item que o usuário já tirou da lixeira vira `indisponivel`.
  8. **Apagar de vez:** só em "revisar", nunca pré-marcado; caixa extra com contagem e MB, padrão "Cancelar", sem Desfazer.
  9. **Limpeza automática:** desligada por padrão; modo "Só aviso": uma vez por semana, aos sábados às 10:00 (horário local, com o app aberto), soma só os itens Alta e, se passar de 1.000 MB, notifica "há X MB para limpar"; não monta lista. Nada é apagado sem abrir a tela Limpeza e confirmar. // PREMISSA: semanal, sábado 10:00, limite de 1.000 MB.
  10. **Lixeira por SO (D-041):** Windows pela crate `trash`; macOS por código próprio (`NSFileManager`), guardando o caminho devolvido; ambos atrás de uma interface, com versão falsa nos testes. A lixeira real, arquivo em uso, permissão do macOS e volume externo só se conferem à mão numa VM.
- **RN24a (Otimizações e Liberar RAM, detalhe; sem administrador):**
  1. **Itens da Onda 1.** Windows: apps de inicialização, Game DVR, transparência, ID de publicidade, experiências personalizadas e dicas. Mac: apps de inicialização (só LaunchAgents do usuário; sem permissão de Automação) e animações do Dock e das janelas. Cada ajuste guarda o valor anterior e tem "Desfazer" (RN20). "Reduzir transparência" no Mac fica fora.
  2. **Apps de inicialização:** desligar não apaga o programa; ligar de novo restaura. O item entra no perfil sem nenhum app marcado; o usuário marca na lista.
  3. **Promessa de ganho:** só onde o app mede (RAM livre e número de apps de inicialização). Ajuste de registro não promete desempenho.
  4. **Liberar RAM:** o usuário marca os processos; o app mede a RAM livre, fecha, espera 3 s e mede de novo. Windows: encerramento forçado (`kill`). Aviso fixo: "pode perder trabalho não salvo". "Reabrir" abre o programa de novo, mas não devolve o trabalho perdido, e a tela diz isso.
  5. **Nunca fecha (lista fixa):** processos do sistema, antivírus, anticheat e o próprio OtimizaAí.
  6. **Diagnóstico de memória:** só leitura (uso, cache, maiores consumidores); o diagnóstico de memória do Windows fica fora.
  7. **Registro:** histórico de otimizações e fechamentos guardado por 30 dias.
  8. **Perfis (premissa):** Jogo = Game DVR desligado + apps de inicialização + animações reduzidas (Mac); Dia a dia = apps de inicialização + dicas desligadas (Windows) ou animações reduzidas (Mac); Privacidade = ID de publicidade, experiências personalizadas e dicas (só Windows; vazio no Mac). Liberar RAM nunca roda sozinho dentro de um perfil.
  9. **Fora:** Game Mode, energia e GPU preferida (Onda 2); o que exige administrador está na RN24b.
- **RN24b (Avançado, exige administrador; só Windows; D-046):**
  1. **Itens (registro da máquina):** telemetria opcional (risco médio, vale na hora); agendamento de GPU por hardware, HAGS (médio, vale após reiniciar); VBS/HVCI (alto); mitigações de CPU (alto, vale após reiniciar). Mac: nenhum item.
  2. **Risco alto:** nunca vem marcado, nunca entra em perfil, confirmação própria com padrão "Cancelar" e aviso de que reduz a segurança do Windows. Se o BIOS ou a política travar o recurso, o item fica "indisponível" com o motivo.
  3. **Administrador:** a tela pede a ação; o app abre o UAC e só então aplica, só ids de uma lista fechada, com valores validados no processo elevado (D-035). UAC negado: nada muda e a tela diz isso. Depois de aplicar, o app relê o registro e só diz "aplicado" se a leitura confirmar.
  4. **Desfazer:** todo item guarda o valor anterior (RN20) e o Desfazer também pede administrador. Item que vale após reiniciar mostra "vale após reiniciar" até o reinício.
  5. **Mitos:** cinco cartões fixos, sem ação; o texto é "sem ganho comprovado", não "medimos", porque o app não mede.
  6. **Fora desta etapa:** exclusão do Defender, plano de energia (Onda 2), serviços e tarefas, drivers, pagefile e rede com rollback de 60 s (RN24c).
  7. **Premissas (a conferir numa VM com Windows):** chaves de HAGS e de mitigações no Windows cliente e o comportamento no Windows 10 Home; marcadas `// PREMISSA:` no código.
- **RN24c (Avançado, parte 2; só Windows; D-053):**
  1. **Drivers (só leitura):** lista versão, data, fabricante e se está assinado (sem administrador); para placa de vídeo, rede e áudio mostra o link da página oficial do fabricante, com o domínio à vista ao lado do texto. O botão "Abrir no navegador" abre essa página no navegador padrão, só se o domínio estiver na lista fechada do app; "Copiar endereço" continua como alternativa. Nunca baixa nem instala. Sem leitura: estado de erro com o motivo. Instalar pelo Windows Update fica para depois.
  2. **Rede, só DNS:** lista fechada de servidores (Automático, Cloudflare, Google) por adaptador elegível; aviso de que as consultas de nome passam a ir a esse terceiro. Confirmação com padrão "Cancelar", UAC, depois contagem de 60 s com "Manter" e "Voltar agora". O processo elevado fica vivo e volta sozinho ao valor anterior (Automático ou o endereço manual) se não houver "Manter". App fechado no meio: o registro fica Pendente e a tela oferece Desfazer na próxima abertura. UAC negado: nada muda. Depois de aplicar, o app relê o DNS e só diz "aplicado" se a leitura confirmar. Ao reabrir, se o processo elevado já tiver devolvido o valor anterior, a tela mostra "voltou sozinho" e não "Pendente"; o Pendente só tem "Desfazer" (sem "Manter assim"). Um adaptador por vez: durante a contagem de 60 s os outros ficam travados.
  3. **Pagefile (só diagnóstico):** mostra tamanho atual, se é gerenciado pelo sistema e o pico de uso (premissa: desde a última inicialização do Windows). Não altera nada; a troca de tamanho fica para depois e exige aprovação do dono.
  4. **Fora desta etapa:** MTU, Nagle, instalar driver, trocar pagefile.
  5. **Premissas (a conferir numa VM com Windows):** cmdlets de DNS e contadores do pagefile nas versões 10 e 11; marcadas `// PREMISSA:`.
- **RN24:** liberar RAM: lista os processos que mais consomem, o usuário escolhe quais fechar, e o app mostra a RAM livre antes e depois. Nunca fecha processo do sistema nem anticheat. Não esvazia o cache do sistema.
- **RN25:** benchmark de FPS com o usuário jogando: o app mede média, 1% low e frame time (PresentMon) antes e depois das otimizações e mostra o resultado. Jogos com anticheat ficam com o teste desligado até serem testados. Durante a medição a tela mostra um gráfico ao vivo do "FPS agora" (uma amostra por segundo, a mesma leitura do número ao lado), com o último valor, o mínimo e o máximo em texto. Sem amostra ainda, diz que aguarda os primeiros quadros; ao reabrir a tela no meio da medição o gráfico recomeça dali (não se guarda o histórico da medição em curso).
- **RN26:** jogo não instalado: o app compara o computador com os requisitos oficiais do jogo e mostra um semáforo ("roda", "roda com ajustes", "provavelmente não roda") com o critério à vista (CPU, GPU, VRAM, RAM, disco, SO). Nunca mostra FPS exato; uma faixa de FPS com nível de confiança só aparece para jogos de uma lista curada com medições próprias, rotulada "estimativa, não medição". O catálogo de jogos e a tabela de níveis de CPU e GPU ficam dentro do app, sem rede (D-036). Exceção (D-050): a capa do jogo vem da CDN pública da loja do Steam, pedida pela tela só pelo código do jogo consultado, sem outro dado; sem rede ou sem capa, a tela mostra a letra inicial. O PresentMon vai empacotado no instalador. Quando o usuário mede um jogo (RN25), o app guarda o erro da estimativa e mostra a precisão real. Teste sem jogar: usa o benchmark do próprio jogo, guiado, medido pelo PresentMon; sem benchmark sintético próprio. Medição de FPS só no Windows na primeira versão; jogo com anticheat fica com o teste desligado. Sem GPU detectada, o usuário pode escolher a placa numa lista do catálogo; o veredito usa a escolhida e diz que é informada por ele. Fora do Windows, a entrada do Benchmark de FPS fica desativada na barra lateral, com o texto "só no Windows".
- **RN27:** ações que exigem administrador pedem a permissão ao sistema e só executam ações de uma lista fechada; alvos (processos, chaves, caminhos) passam por lista de permissão; nunca comando livre vindo da tela.
- **RN28:** (D-063, D-064) diagnóstico inteligente: tela "Diagnóstico", seção DIAGNÓSTICO da sidebar. Só leitura: sem rede, sem IA externa, sem ação automática; usa o que o app já coleta (histórico e leituras atuais).
  1. **Achado:** cada um tem gravidade (Crítico, Atenção ou Info, sempre com símbolo e texto, RN13), título, evidência com números, causa provável marcada como **hipótese** (nunca afirmada) e, no máximo, uma recomendação que só abre uma tela já existente do app (nunca aplica nada, RN05). Quando há achado de RAM, mostra até 3 maiores consumidores de memória (a mesma lista de "Liberar RAM", lida pelo command `get_consumidores_ram`, só leitura: não grava a lista que `fechar_programas` aceita, D-072).
  2. **Janelas:** 5 min (padrão), 60 min e 24 h. A de 24 h analisa tendências por hora (item 9) e vale só com horas completas; o painel lateral com os gráficos de CPU e RAM por hora aparece em qualquer janela.
  3. **Achados da etapa 1:** RAM pressionada (uso médio da janela acima de 85% e/ou swap acima de 25% agora; Crítico se o uso médio chegar ao limite Crítico da RN18 ou se os dois ocorrerem juntos); CPU alta sustentada (uso médio acima de 75%; Crítico a partir do limite Crítico da RN18; **não aponta processo**, porque o app não mede CPU por processo); temperatura alta (CPU ou GPU, média da janela a partir do limite de Atenção, Crítico a partir do limite Crítico da RN18/RN03, informando a carga da CPU no mesmo período); disco quase cheio (maior volume acima de 90%; Crítico a partir do limite Crítico da RN18); sensor de temperatura indisponível (Info).
  4. **Dados insuficientes:** a análise da janela só vale com pelo menos 90% dela coberta por amostras (buracos de mais de 15 s não contam); senão a tela diz quanto falta e não palpita sobre RAM, CPU e temperatura. O disco usa a leitura atual e não espera a janela.
  5. **Coleta parada (RN15):** vira um achado Crítico e **pausa os demais**: sem amostras novas, qualquer conclusão seria sobre dado velho, e a tela não mostra achados antigos.
  6. **"Tudo certo":** sem achados, a tela diz o que foi verificado e os maiores valores da janela.
  7. **Limiares são premissas** (marcadas `// PREMISSA:` no código, num só arquivo) e a tela avisa isso, com atalho para os limiares de Configurações (RN18). Os limiares de temperatura e os limites Críticos são os da RN18, não valores novos. **Gatilho (D-072):** nos achados de RAM, CPU e disco, o gatilho é o **menor** entre o valor fixo (85%, 75%, 90%) e o limite Crítico da RN18 configurado (o Atenção da RN18 é fixo, não configurável, e não entra: baixaria o gatilho padrão); se o Crítico configurado for menor que o fixo (ex.: 70% de CPU), ele dispara o achado (em 72%, por exemplo). Sem configuração, vale o fixo. O mesmo gatilho de CPU define a "carga alta" citada na causa do achado de temperatura da CPU (a da GPU segue 75% fixo, pois a RN18 não tem limite de uso de GPU). A comparação segue "acima de". A gravidade continua a das regras do item 3.
  8. **Agregação de 24 h (etapa 2 do D-063):** só leitura, feita no próprio banco (o app não traz as ~86 mil linhas por tipo à memória). O histórico das últimas 24 h de um tipo já gravado (`cpu_uso`, `cpu_temp`, `gpu_uso`, `gpu_temp`, `ram_uso`, `disco_uso`, `rede_down_mbps`, `rede_up_mbps`; outro tipo é recusado) é resumido por **hora cheia**, com início da hora, média, máximo e quantidade de amostras; no máximo 25 linhas por tipo (a hora de 24 h atrás e a atual vêm parciais). **PREMISSA:** a hora cheia é a do fuso local do sistema. Uma hora é **incompleta** quando tem menos de 50% das amostras esperadas (1 por segundo, contando só o trecho da hora que cai dentro da janela; **PREMISSA** revisável); hora incompleta não entra em tendência (etapa 3). O critério de 50% só marca o gráfico: para tendência, o front só aceita **hora cheia inteira dentro da janela**, ou seja, exclui a hora em andamento (`hora + 1 h > agora`) e a primeira hora, cortada pelo início da janela (`hora < agora - 24 h`), porque o banco conta como esperado só o trecho decorrido dessas horas. Hora sem amostra não gera linha. O command roda fora da thread da interface (`spawn_blocking`) e continua só leitura, para a consulta não travar a tela.
  9. **Tendências de 24 h (etapa 3 do D-063):** só na janela de 24 h, só com **horas completas** (hora incompleta, hora em andamento e primeira hora parcial, item 8, nunca entram, nem na contagem mínima de 6 horas). Cada achado segue o item 1 (gravidade com símbolo e texto, evidência com números, causa como hipótese, no máximo uma recomendação que abre tela existente). Os valores abaixo são premissas, marcadas `// PREMISSA:` em `diagnostico-limiares.ts`:
     - **Dados insuficientes:** com menos de 6 horas completas (CPU e RAM), a tela diz quantas há e quantas faltam e não palpita; o disco e a coleta parada (item 5) seguem valendo.
     - **Pico de CPU por hora do dia:** com pelo menos 6 horas completas, a hora de maior média é achado de Atenção se essa média for de 60% ou mais **e** estiver pelo menos 20 pontos acima da média das demais horas completas. Evidência: hora do dia (fuso local), média e média das outras. Causa (hipótese): tarefa agendada, backup, atualização ou jogo/uso recorrente nesse horário. Não aponta processo (o app não mede CPU por processo).
     - **RAM subindo:** a sequência mais recente de horas completas consecutivas (horas vizinhas, cada média maior que a anterior) com **4 horas ou mais** (mais de 3 h de subida) e ganho total de **10 pontos percentuais ou mais** é achado de Atenção; Crítico se a última média chegar ao limite Crítico de RAM da RN18. Causa (hipótese): vazamento de memória ou programa que acumula cache. Recomendação: abrir Liberar RAM, com os mesmos maiores consumidores do item 1.
     - **"Tudo certo"** na janela de 24 h diz o que foi verificado (tendência de CPU por hora, tendência de RAM, disco e coleta) e os maiores valores por hora.
     - **Gráficos:** CPU e RAM das últimas 24 h, média por hora; hora incompleta aparece com marca distinta (tracejada) e legenda em texto, nunca só por cor.
  10. **Fora do diagnóstico:** processo que mais usa CPU; gargalo de disco ou GPU (exigem coleta nova); tendência de temperatura, disco e rede.

## Telas

Navegação por sidebar recolhível (MONITORAMENTO, DIAGNÓSTICO, OTIMIZAÇÕES, DRIVERS, HARDWARE; só a primeira existia na Fase 1). Rodapé fixo com temperatura e carga de CPU/GPU.

| Tela | O que mostra |
|---|---|
| Visão Geral | Health Score, cards CPU/GPU/RAM/Disco/Rede/Temperatura, gráficos de área em tempo real |
| CPU | Uso por núcleo, frequência, boost, temperatura, tensão, consumo, C-states |
| GPU | Uso, VRAM, clocks, temperatura, consumo, ventoinha, throttling |
| RAM | Uso, cache, swap, pressão, frequência/timings |
| Disco | Uso, IOPS, latência, throughput, S.M.A.R.T., temperatura |
| Rede | Banda por interface/processo, ping, jitter, Wi-Fi (básico na Fase 1) |
| Diagnóstico | Achados explicáveis com gravidade, evidência, causa provável e recomendação (RN28) |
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
