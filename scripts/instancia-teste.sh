#!/usr/bin/env bash
set -euo pipefail

PROJETO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PID_FILE="$TMPDIR/otimizaai-instancia-teste.pid"
PORT=1421

subir() {
    echo "OtimizaAí — subindo instância de teste..."

    # Verificar que não está apontando para banco de produção
    if [ -f "$PROJETO_DIR/.env" ]; then
        if grep -q "PROD" "$PROJETO_DIR/.env" 2>/dev/null; then
            echo "ERRO: .env parece apontar para produção. Abortando." >&2
            exit 1
        fi
    fi

    # Subir o front-end em modo dev (sem Rust — apenas web preview)
    cd "$PROJETO_DIR"
    npx --no vite --port "$PORT" --host localhost &
    VITE_PID=$!
    echo "$VITE_PID" > "$PID_FILE"
    echo "Vite rodando (PID $VITE_PID) em http://localhost:$PORT"
    echo "PID gravado em $PID_FILE"
}

derrubar() {
    if [ -f "$PID_FILE" ]; then
        while IFS= read -r pid; do
            kill "$pid" 2>/dev/null && echo "Processo $pid encerrado" || true
        done < "$PID_FILE"
        rm -f "$PID_FILE"
        echo "Instância de teste derrubada."
    else
        echo "Nenhuma instância de teste encontrada (PID file não existe)."
    fi
}

case "${1:-}" in
    subir)   subir ;;
    derrubar) derrubar ;;
    *)
        echo "Uso: $0 subir|derrubar"
        exit 1
        ;;
esac
