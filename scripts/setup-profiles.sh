#!/usr/bin/env bash
# Etapa 1 + plugin: perfiles alice y bob, cada uno con su banco privado person-<perfil> en el
# Hindsight local (hindsight/start.sh) y el plugin project-memory. Se puede correr varias veces.
# Modelo: Anthropic usando el login de Claude Code de esta máquina (provider claude-code).
#
# Dos modos (variable MODE):
#   MODE=local (por defecto)  Entorno de prueba: dos perfiles (alice, bob) bajo UN usuario Unix, banco person-<perfil>.
#   MODE=per-user             Instalación real, un usuario Unix por persona: se corre una vez COMO ese usuario y
#                             configura su perfil por defecto (~/.hermes) con banco person-{person} (= usuario Unix,
#                             compartido por todos sus perfiles/bots) y admin_persons. Variables:
#                               PROJECTS="inari secundaria"   proyectos que esta persona puede usar
#                               ADMIN_PERSONS="alice"          usuarios Unix que verifican la cola
#                               PROJECT_MEMORY_QUEUE_PATH     cola compartida (ver project_memory/README.md)
#                             Ej.:  MODE=per-user PROJECTS="inari" ADMIN_PERSONS="alice" ./setup-profiles.sh
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
HINDSIGHT_URL="${HINDSIGHT_URL:-http://127.0.0.1:8888}"
MODEL="${MODEL:-claude-sonnet-4-6}"

MODE="${MODE:-local}"

if [ "$MODE" = per-user ]; then
  home="$HOME/.hermes"
  hermes config set model.provider claude-code
  hermes config set model.default "$MODEL"
  hermes plugins list 2>/dev/null | grep -q hindsight || hermes plugins install hindsight
  yes | hermes plugins enable hindsight --no-allow-tool-override
  mkdir -p "$home/hindsight"
  cat > "$home/hindsight/config.json" <<EOF
{"mode": "local_external", "api_url": "$HINDSIGHT_URL", "bank_id_template": "person-{person}", "recall_sync": true, "auto_retain": false}
EOF
  hermes config set memory.provider hindsight
  rm -rf "$home/plugins/project-memory"
  mkdir -p "$home/plugins"
  cp -r "$HERE/project_memory" "$home/plugins/project-memory"
  rm -rf "$home/plugins/project-memory/tests" "$home/plugins/project-memory/scripts" "$home/plugins/project-memory/__pycache__"
  hermes plugins enable project-memory
  list=$(printf '"%s",' ${PROJECTS:-}); list="[${list%,}]"
  admins=$(printf '"%s",' ${ADMIN_PERSONS:-}); admins="[${admins%,}]"
  hermes config set plugins.entries.project-memory.settings.hindsight_url "$HINDSIGHT_URL"
  hermes config set plugins.entries.project-memory.settings.projects "$list"
  hermes config set plugins.entries.project-memory.settings.admin_persons "$admins"
  hermes gateway stop >/dev/null 2>&1 || true
  echo "Listo (persona $(id -un)). Banco privado: person-$(id -un)."
  exit 0
fi

declare -A PROJECTS=([alice]="inari secundaria" [bob]="inari")

for p in alice bob; do
  home="$HOME/.hermes/profiles/$p"
  [ -d "$home" ] || hermes profile create "$p" --no-credentials

  hermes -p "$p" config set model.provider claude-code
  hermes -p "$p" config set model.default "$MODEL"

  # Memoria privada: proveedor oficial Hindsight, banco propio por perfil.
  hermes -p "$p" plugins list 2>/dev/null | grep -q hindsight || hermes -p "$p" plugins install hindsight
  # En modo no interactivo el install saltea las dependencias; enable las prepara (pide confirmación).
  yes | hermes -p "$p" plugins enable hindsight --no-allow-tool-override
  mkdir -p "$home/hindsight"
  cat > "$home/hindsight/config.json" <<EOF
{"mode": "local_external", "api_url": "$HINDSIGHT_URL", "bank_id": "person-$p", "recall_sync": true, "auto_retain": false}
EOF
  hermes -p "$p" config set memory.provider hindsight

  # Memoria de proyecto: este plugin.
  rm -rf "$home/plugins/project-memory"
  mkdir -p "$home/plugins"
  cp -r "$HERE/project_memory" "$home/plugins/project-memory"
  rm -rf "$home/plugins/project-memory/tests" "$home/plugins/project-memory/__pycache__"
  hermes -p "$p" plugins enable project-memory
  list=$(printf '"%s",' ${PROJECTS[$p]}); list="[${list%,}]"
  hermes -p "$p" config set plugins.entries.project-memory.settings.hindsight_url "$HINDSIGHT_URL"
  hermes -p "$p" config set plugins.entries.project-memory.settings.projects "$list"
  # shortcut: en MODE=local las dos "personas" son el mismo usuario Unix, así que ambas quedan admin; lo reemplaza el instalador.
  hermes -p "$p" config set plugins.entries.project-memory.settings.admin_persons "[\"$(whoami)\"]"
done

# Trampa 4 del diseño: que Bob no use tus credenciales de git/ssh.
hermes -p bob config set terminal.home_mode profile
# El gateway local compartido mantiene cargado el código viejo del plugin: reiniciarlo.
hermes gateway stop >/dev/null 2>&1 || true
echo "Listo. Probá: hermes -p bob chat"
