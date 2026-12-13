#!/usr/bin/env bash
# Configura UNA persona; corre como ese usuario (lo llama run.sh). Idempotente.
# Uso: persona.sh <puerto> <modelo> <host del hub> <url pública o ""> <ruta de la cola>
set -euo pipefail
PORT=$1 MODEL=$2 HOST=$3 PUBLIC=$4 QUEUE=$5
ME=$(id -un) H=$HOME/.hermes
HINDSIGHT_URL=http://127.0.0.1:8888
umask 007   # la cola compartida necesita grupo con escritura

# Asistente (perfil default): modelo y memoria privada en Hindsight, banco person-<persona>.
hermes config set model.provider claude-code
hermes config set model.default "$MODEL"
[ -d "$H/plugins/hindsight" ] || hermes plugins install hindsight
hermes plugins enable hindsight --no-allow-tool-override < <(yes)   # `yes |` con pipefail muere por SIGPIPE (141)
mkdir -p "$H/hindsight"
cat > "$H/hindsight/config.json" <<EOF
{"mode": "local_external", "api_url": "$HINDSIGHT_URL", "bank_id_template": "person-{person}", "recall_sync": true, "auto_retain": false}
EOF
hermes config set memory.provider hindsight

# Plugin-Agora (proyectos, memoria de proyecto). Cada persona es admin de lo suyo.
rm -rf "$H/plugins/agora"; mkdir -p "$H/plugins"
cp -r /opt/hermes-agora/plugin "$H/plugins/agora"
hermes plugins enable agora
S=plugins.entries.agora.settings
hermes config set $S.hindsight_url "$HINDSIGHT_URL"
hermes config set $S.projects "[]"
hermes config set $S.admin_persons "[]"   # el admin de cada proyecto sale de su .agora/project.yaml
hermes config set $S.queue_path "$QUEUE"

# Agora-Hub: instancia hub@<puerto> de systemd --user.
STATE=$HOME/.local/state/agora-hub
mkdir -p "$HOME/.config/agora-hub" "$STATE"
{
  echo "HUB_ADDR=$HOST:$PORT"
  echo "HUB_STATE=$STATE"
  echo "HUB_WEB=/opt/hermes-agora/hub/web"
  echo "HERMES_BIN=/usr/local/bin/hermes"
  [ -n "$PUBLIC" ] && echo "HUB_PUBLIC_URL=$PUBLIC"
  [ "$(cat /opt/hermes-agora/host 2>/dev/null)" = "$ME" ] && echo "HUB_HOST=1"
} > "$HOME/.config/agora-hub/$PORT.env"
chmod 600 "$HOME/.config/agora-hub/$PORT.env"

# MCP hermes-ui → el MISMO Hub (regla dura del AGENTS.md). Token de dispositivo propio para Hermes.
HUB_STATE=$STATE hub revoke hermes-agent >/dev/null 2>&1 || true
TOKEN=$(HUB_STATE=$STATE hub pair hermes-agent | sed -n 2p)
hermes config set mcp_servers.hermes-ui.url "http://127.0.0.1:$PORT/mcp"
hermes config set mcp_servers.hermes-ui.headers.Authorization "Bearer $TOKEN"

# Solo el anfitrión: `sudo agora user …` desde su Hub necesita setuid, que la unidad endurecida bloquea.
D=$HOME/.config/systemd/user/hub@.service.d
if [ "$(cat /opt/hermes-agora/host 2>/dev/null)" = "$ME" ]; then
  mkdir -p "$D"; printf '[Service]\nNoNewPrivileges=no\nRestrictSUIDSGID=no\n' > "$D/host.conf"
else rm -f "$D/host.conf"; fi

systemctl --user daemon-reload
systemctl --user enable "hub@$PORT"
systemctl --user restart "hub@$PORT"
echo "persona $ME lista: hub@$PORT"
