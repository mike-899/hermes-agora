#!/usr/bin/env bash
# Instalador de hermes-agora. Corre en cualquier Linux o macOS (bash 3.2+, curl, tar) y tiene dos modos:
#   Local: instala en esta máquina (Debian, Ubuntu o Arch).
#   SSH:   la TUI corre acá e instala en otra máquina (Debian, Ubuntu o Arch) por SSH.
# Uso:  curl -fsSL https://raw.githubusercontent.com/mike-899/hermes-agora/main/install.sh | bash
#       ./install.sh            (desde un clon del repo: usa los archivos locales)
# La TUI solo junta respuestas en answers.env; installer/run.sh hace todo sin preguntar nada.
set -euo pipefail
REPO=${HERMES_REPO:-mike-899/hermes-agora}
REF=${HERMES_REF:-main}
GUM_V=0.16.2
WORK=$(mktemp -d "${TMPDIR:-/tmp}/hermes-agora.XXXXXX")
trap 'rm -rf "$WORK"' EXIT

# 1. Archivos del instalador: el clon local si estamos en uno; si no, el tarball de GitHub.
SRC=$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd || true)
if [ ! -f "$SRC/installer/run.sh" ]; then
  echo "Bajando hermes-agora ($REF)…"
  mkdir "$WORK/src"
  curl -fsSL "https://codeload.github.com/$REPO/tar.gz/$REF" | tar -xz -C "$WORK/src" --strip-components=1
  SRC=$WORK/src
fi

# 2. gum (TUI): binario estático en la carpeta temporal; sin él, preguntas en texto plano.
os=$(uname -s); arch=$(uname -m); [ "$arch" = aarch64 ] && arch=arm64
GUM=""
if command -v gum >/dev/null; then GUM=gum
elif curl -fsSL "https://github.com/charmbracelet/gum/releases/download/v$GUM_V/gum_${GUM_V}_${os}_${arch}.tar.gz" 2>/dev/null | tar -xz -C "$WORK" 2>/dev/null; then
  GUM=$(find "$WORK" -name gum -type f -perm -u+x | head -1)
fi
export GUM SRC WORK
# Con `curl | bash` stdin es el script: la TUI lee del teclado. Se redirige recién acá; un `exec </dev/tty` arriba
# hacía que bash leyera el resto del script desde el teclado y se colgara sin mostrar nada.
if [ -t 0 ]; then exec bash "$SRC/installer/tui.sh"; else exec bash "$SRC/installer/tui.sh" </dev/tty; fi
