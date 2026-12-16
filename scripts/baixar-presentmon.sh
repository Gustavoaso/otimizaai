#!/usr/bin/env bash
# Baixa o PresentMon (D-050) da página oficial de releases da Intel e confere o SHA-256 antes de
# guardar. Rode uma vez antes de `npm run tauri build` no Windows. O binário não vai para o git.
#   Fonte: https://github.com/GameTechDev/PresentMon/releases/tag/v2.6.1
#   O mesmo valor está em src-tauri/src/jogos/presentmon.rs (um teste confere que os dois batem).
set -euo pipefail

VERSAO="2.6.1"
SHA256="809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a"
URL="https://github.com/GameTechDev/PresentMon/releases/download/v${VERSAO}/PresentMon-${VERSAO}-x64.exe"
DESTINO="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/recursos/presentmon/PresentMon.exe"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "Baixando PresentMon ${VERSAO}..."
curl --fail --location --silent --show-error --output "$TMP/PresentMon.exe" "$URL"

if command -v sha256sum >/dev/null 2>&1; then
  OBTIDO="$(sha256sum "$TMP/PresentMon.exe" | cut -d' ' -f1)"
else
  OBTIDO="$(shasum -a 256 "$TMP/PresentMon.exe" | cut -d' ' -f1)"
fi

if [ "$OBTIDO" != "$SHA256" ]; then
  echo "ERRO: SHA-256 diferente do esperado. Nada foi guardado." >&2
  echo "  esperado: $SHA256" >&2
  echo "  obtido:   $OBTIDO" >&2
  exit 1
fi

mv "$TMP/PresentMon.exe" "$DESTINO"
echo "OK: PresentMon ${VERSAO} conferido e guardado em $DESTINO"
