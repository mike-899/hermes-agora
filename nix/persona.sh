#!/usr/bin/env bash
# Configura UNA persona en NixOS; corre como ese usuario desde agora-setup-<persona>.service. Idempotente.
# Es installer/persona.sh sin systemd --user: la unidad del Hub la declara el módulo y acá solo se escribe su config.
# Entorno: AGORA_PORT AGORA_MODEL AGORA_HOST AGORA_PUBLIC AGORA_QUEUE AGORA_PLUGIN AGORA_WEB AGORA_HINDSIGHT (1|0) AGORA_HERMES_BIN
set -euo pipefail
umask 007   # la cola compartida necesita grupo con escritura
H=$HOME/.hermes
HINDSIGHT_URL=http://127.0.0.1:8888

hermes config set model.provider claude-code
hermes config set model.default "$AGORA_MODEL"
if [ "$AGORA_HINDSIGHT" = 1 ]; then
  [ -d "$H/plugins/hindsight" ] || hermes plugins install hindsight
  hermes plugins enable hindsight --no-allow-tool-override < <(yes)
  mkdir -p "$H/hindsight"
  cat > "$H/hindsight/config.json" <<JSON
{"mode": "local_external", "api_url": "$HINDSIGHT_URL", "bank_id_template": "person-{person}", "recall_sync": true, "auto_retain": false}
JSON
  hermes config set memory.provider hindsight
fi

rm -rf "$H/plugins/agora"; mkdir -p "$H/plugins"
cp -r --no-preserve=mode "$AGORA_PLUGIN" "$H/plugins/agora"
hermes plugins enable agora
S=plugins.entries.agora.settings
hermes config set $S.hindsight_url "$HINDSIGHT_URL"
hermes config set $S.projects "[]"
hermes config set $S.admin_persons "[]"
hermes config set $S.queue_path "$AGORA_QUEUE"

# Misma config que lee la unidad del Hub; `agora` (CLI) la busca acá.
STATE=$HOME/.local/state/agora-hub
mkdir -p "$HOME/.config/agora-hub" "$STATE"
{
  echo "HUB_ADDR=$AGORA_HOST:$AGORA_PORT"
  echo "HUB_STATE=$STATE"
  echo "HUB_WEB=$AGORA_WEB"
  echo "HERMES_BIN=$AGORA_HERMES_BIN"
  [ -n "$AGORA_PUBLIC" ] && echo "HUB_PUBLIC_URL=$AGORA_PUBLIC"
} > "$HOME/.config/agora-hub/$AGORA_PORT.env"
chmod 600 "$HOME/.config/agora-hub/$AGORA_PORT.env"

# MCP hermes-ui → el MISMO Hub.
HUB_STATE=$STATE hub revoke hermes-agent >/dev/null 2>&1 || true
TOKEN=$(HUB_STATE=$STATE hub pair hermes-agent | sed -n 2p)
hermes config set mcp_servers.hermes-ui.url "http://127.0.0.1:$AGORA_PORT/mcp"
hermes config set mcp_servers.hermes-ui.headers.Authorization "Bearer $TOKEN"
echo "persona $(id -un) lista: puerto $AGORA_PORT"
