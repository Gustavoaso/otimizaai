#!/usr/bin/env python3
"""Medição manual da RN11 (macOS): CPU do app e dos processos WebKit dele.

Uso, com o .app aberto e a janela visível: python3 -I scripts/medir-consumo.py [segundos]

Sai com código 1 se o total passar de LIMITE_CPU_PCT (RN11) ou se nenhuma linha
for gravada na janela (medição sem dados é inválida).
Também conta as linhas gravadas por tipo na janela (esperado: uma por segundo).
Os processos WebKit são os que o macOS atribui ao app como "responsável".
"""
import ctypes
import os
import sqlite3
import subprocess
import sys
import time

BANCO = os.path.expanduser(
    '~/Library/Application Support/com.gustavosoares.otimizaai/otimizaai_historico.db'
)

LIMITE_CPU_PCT = 2.0  # RN11: app < 2% de CPU em repouso

try:
    responsavel = ctypes.CDLL('/usr/lib/libSystem.B.dylib').responsibility_get_pid_responsible_for_pid
except (OSError, AttributeError):
    sys.exit(
        'Não achei responsibility_get_pid_responsible_for_pid em libSystem '
        '(só existe no macOS): sem ela não dá para somar os processos WebKit do app.'
    )


def saida(*comando):
    return subprocess.run(comando, capture_output=True, text=True).stdout


def segundos_de_cpu(pid):
    total = 0.0
    for parte in saida('ps', '-o', 'cputime=', '-p', str(pid)).strip().split(':'):
        total = total * 60 + float(parte)
    return total


def processos_do_app():
    achados = saida('pgrep', '-f', 'otimizaai.app/Contents/MacOS').split()
    if len(achados) != 1:
        sys.exit(f'Abra exatamente uma instância do otimizaai.app (achadas: {len(achados)}).')
    principal = int(achados[0])
    processos = {principal: 'principal'}
    for linha in saida('ps', '-axo', 'pid=,comm=').splitlines():
        pid, nome = linha.strip().split(None, 1)
        if 'WebKit' in nome and responsavel(int(pid)) == principal:
            processos[int(pid)] = os.path.basename(nome)
    return processos


def linhas_gravadas(desde, ate):
    banco = sqlite3.connect(f'file:{BANCO}?mode=ro', uri=True)
    consulta = (
        'SELECT tipo, COUNT(*) FROM metricas '
        'WHERE timestamp >= ? AND timestamp < ? GROUP BY tipo'
    )
    linhas = banco.execute(consulta, (desde, ate)).fetchall()
    banco.close()
    return linhas


duracao = int(sys.argv[1]) if len(sys.argv) > 1 else 60
processos = processos_do_app()
antes = {pid: segundos_de_cpu(pid) for pid in processos}
inicio, cronometro = int(time.time()), time.monotonic()
time.sleep(duracao)
gastos = {pid: segundos_de_cpu(pid) - antes[pid] for pid in processos}
decorrido = time.monotonic() - cronometro

for pid, nome in processos.items():
    print(f'{nome:30} {gastos[pid]:6.2f} s = {100 * gastos[pid] / decorrido:4.1f}% de um núcleo')
total = sum(gastos.values())
total_pct = 100 * total / decorrido
print(f'{"total":30} {total:6.2f} s = {total_pct:4.1f}% em {decorrido:.0f} s')
linhas = linhas_gravadas(inicio, inicio + duracao)
print('linhas gravadas na janela:', linhas)

erros = []
if not linhas:
    erros.append('nenhuma linha gravada na janela: medição inválida (janela visível? app em execução?)')
if total_pct > LIMITE_CPU_PCT:
    erros.append(f'consumo {total_pct:.1f}% acima do limite de {LIMITE_CPU_PCT:.0f}% (RN11)')
if erros:
    sys.exit('REPROVADO: ' + '; '.join(erros))
print('APROVADO: dentro do limite da RN11')
