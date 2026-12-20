#!/bin/sh
# Instala el control de chats de WhatsApp de Agora en el adaptador de Hermes (idempotente).
# Uso: apply.sh [carpeta del adaptador]   (por defecto ~/.hermes/hermes-agent/plugins/platforms/whatsapp)
set -e
D=${1:-$HOME/.hermes/hermes-agent/plugins/platforms/whatsapp}
H=$(cd "$(dirname "$0")" && pwd)
[ -f "$D/adapter.py" ] || { echo "no hay adaptador en $D" >&2; exit 1; }
cp "$H/agora_gate.py" "$D/agora_gate.py"
if grep -q agora_gate "$D/adapter.py"; then echo "adaptador ya parchado"; else
  patch -s "$D/adapter.py" < "$H/adapter.patch" && echo "adaptador parchado"
fi
echo "Reiniciá el gateway para aplicarlo."
