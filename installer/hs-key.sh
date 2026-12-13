#!/usr/bin/env bash
# Da a una persona su clave de Hindsight. Corre como root; idempotente.
# Uso: hs-key.sh <persona> <usuario que corre Hindsight> [archivo de claves]
# La clave queda en ~/.hermes/.env de la persona (HINDSIGHT_API_KEY y AGORA_HINDSIGHT_API_KEY, que lee Hermes);
# Hindsight solo ve su sha256 en el archivo de claves (hindsight/agora_auth.py).
set -euo pipefail
p=$1 owner=$2 KEYS=${3:-/etc/agora/hindsight-keys}
h=$(getent passwd "$p" | cut -d: -f6) g=$(id -gn "$p")
env=$h/.hermes/.env
install -d -m 755 "$(dirname "$KEYS")"
[ -f "$KEYS" ] || install -m 600 -o "$owner" /dev/null "$KEYS"
key=$(sed -n 's/^HINDSIGHT_API_KEY=//p' "$env" 2>/dev/null | head -1 || true)
if [ -z "$key" ]; then
  key=$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')
  install -d -o "$p" -g "$g" -m 700 "$h/.hermes"
  printf 'HINDSIGHT_API_KEY=%s\nAGORA_HINDSIGHT_API_KEY=%s\n' "$key" "$key" >> "$env"
  chown "$p:$g" "$env"; chmod 600 "$env"
fi
hash=$(printf %s "$key" | sha256sum | cut -d' ' -f1)
new=$({ grep -v "^$p " "$KEYS" || true; echo "$p $hash"; })
printf '%s\n' "$new" > "$KEYS"   # reescribe en el lugar: conserva dueño y modo 600
chown "$owner" "$KEYS"; chmod 600 "$KEYS"
