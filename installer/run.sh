#!/usr/bin/env bash
# Instalación sin interacción, como root, en Debian, Ubuntu o Arch. Lee answers.env (lo escribe tui.sh).
# Uso: sudo bash run.sh update (sin purga ni preguntas: lo usa `agora update`)
#      sudo bash run.sh base   (sistema, limpieza de Hermes, dependencias, Claude Code)
#      sudo bash run.sh rest   (Hermes, Hindsight, Hub, personas, verificación y emparejado)
# Entre las dos fases la TUI hace el login interactivo de Claude del anfitrión.
# Protocolo de salida para la TUI: "::step <título>", "::ok", "::fail", y "::show" … "::end" (se muestra tal cual).
# Cada paso es idempotente: si falla, la TUI reintenta la fase entera.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/answers.env"
OPT=/opt/hermes-agora
SHARED=/srv/hermes-shared
HERMES_GIT=https://github.com/NousResearch/hermes-agent.git
HERMES_COMMIT=ae2a81ccc00e9b7c06301523e5bb09608397149c   # último commit probado con hermes-agora; subirlo a mano tras probar
PY=3.14
export UV_PYTHON_INSTALL_DIR=$OPT/python UV_CACHE_DIR=$OPT/.uv-cache DEBIAN_FRONTEND=noninteractive
[ "$(id -u)" = 0 ] || { echo "run.sh necesita root"; exit 1; }

step() { # step "Título" función
  echo "::step $1"
  set +e; ( set -e; "$2" ) 2>&1; local rc=$?; set -e
  if [ $rc = 0 ]; then echo "::ok"; else echo "::fail"; exit $rc; fi
}
home_of() { getent passwd "$1" | cut -d: -f6; }
# Corre como la persona, con su bus de systemd --user (linger activo).
as() {
  local u=$1 uid; shift; uid=$(id -u "$u")
  runuser -u "$u" -- env -i HOME="$(home_of "$u")" USER="$u" LOGNAME="$u" PATH=/usr/local/bin:/usr/bin:/bin \
    XDG_RUNTIME_DIR=/run/user/$uid DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$uid/bus "$@"
}
# Anfitrión 7001, commons 7002, el resto desde 7003 (orden de answers.env).
all_personas() { echo "$HOST_USER"; [ "$COMMONS" = 1 ] && echo commons; for p in $PERSONAS; do echo "$p"; done; }
port_of() { local i=7001 p; for p in $(all_personas); do [ "$p" = "$1" ] && { echo $i; return; }; i=$((i+1)); done; return 1; }

# ---------------- fase base ----------------
preflight() {
  command -v systemctl >/dev/null || { echo "Hace falta systemd."; exit 1; }
  [ "$(uname -m)" = x86_64 ] || { echo "Solo x86_64 por ahora."; exit 1; }
  id "$HOST_USER" >/dev/null
  [ "$HOST_USER" != root ] || { echo "El anfitrión tiene que ser un usuario común con sudo, no root."; exit 1; }
  local avail; avail=$(df -BG --output=avail "$(dirname "$OPT")" | tail -1 | tr -dc 0-9)
  [ "${avail:-0}" -ge 6 ] || { echo "Hace falta al menos 6 GB libres en $(dirname "$OPT") (hay ${avail:-0} GB)."; exit 1; }
  local p seen=" $HOST_USER "
  for p in commons $PERSONAS; do
    [ "$p" = commons ] && [ "$COMMONS" != 1 ] && continue
    printf '%s' "$p" | grep -Eq '^[a-z_][a-z0-9_-]{0,31}$' || { echo "Nombre de persona inválido: $p"; exit 1; }
    case " $PERSONAS " in *" commons "*|*" root "*) echo "Nombre reservado en las personas: commons y root"; exit 1 ;; esac
    case $seen in *" $p "*) echo "Persona repetida: $p"; exit 1 ;; esac
    seen="$seen$p "
    ! id "$p" >/dev/null 2>&1 || echo "Aviso: el usuario $p ya existe; se reutiliza."
  done
}

# Puertos del Hub y de Hindsight libres (después de la purga: así lo nuestro de antes ya no cuenta).
ports() {
  local n=0 p; for p in $(all_personas); do n=$((n+1)); done
  for p in $(seq 7001 $((7000+n))) 8888; do
    if (exec 3<>/dev/tcp/127.0.0.1/$p) 2>/dev/null; then echo "El puerto $p está ocupado por otro programa; liberalo y reintentá."; exit 1; fi
  done
}

purge() {
  # Todo rastro de Hermes (de fábrica o nuestro), de todos los usuarios. La TUI ya mostró la lista y pidió confirmación.
  systemctl disable --now hermes-agora-hindsight.service 2>/dev/null || true
  local h u
  for h in /root /home/*; do
    [ -d "$h" ] || continue
    u=$(stat -c %U "$h")
    if id "$u" >/dev/null 2>&1 && [ -S "/run/user/$(id -u "$u")/bus" ]; then
      as "$u" systemctl --user stop 'hub@*' hermes-gateway.service 2>/dev/null || true
      as "$u" systemctl --user disable 'hub@*' hermes-gateway.service 2>/dev/null || true
    fi
    # Al anfitrión no se le termina la sesión (es la de quien instala).
    [ "$u" = root ] || [ "$u" = "$HOST_USER" ] || loginctl terminate-user "$u" 2>/dev/null || true
    pkill -9 -u "$u" -f 'hermes_cli|bin/hermes |hermes gateway|hindsight-api|/hub serve' 2>/dev/null || true
    sleep 1
    rm -rf "$h/.hermes" "$h/.pg0" "$h/.local/bin/hermes" "$h/.local/bin/hub" "$h/.config/agora-hub" "$h"/.local/state/agora-hub* \
      "$h/.config/systemd/user/hub@.service" "$h/.config/systemd/user/hermes-gateway.service" \
      "$h/.config/systemd/user/hindsight.service" "$h"/.config/systemd/user/default.target.wants/hub@* \
      || { sleep 2; rm -rf "$h/.hermes" "$h"/.local/state/agora-hub*; }   # procesos que tardaron en morir
  done
  rm -rf "$OPT" /usr/local/bin/hermes /usr/local/bin/hub /usr/local/bin/agora /etc/sudoers.d/agora /etc/systemd/user/hub@.service \
    /etc/systemd/system/hermes-agora-hindsight.service
  systemctl daemon-reload 2>/dev/null || true
}

deps() {
  local osid; osid=$(. /etc/os-release; echo " ${ID:-} ${ID_LIKE:-} ")
  # Node >= 22 con npm: si ya hay, no se toca (un Node de otra fuente choca con el paquete npm de la distro).
  node_ok() { command -v npm >/dev/null && [ "$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0)" -ge 22 ]; }
  case $osid in
    *" arch "*) pacman -Syu --needed --noconfirm curl ca-certificates git tar gzip xz sudo $(node_ok || echo nodejs npm) ;;
    *) apt-get update -q
       apt-get install -yq --no-install-recommends curl ca-certificates git tar gzip xz-utils sudo
       if ! node_ok; then
         curl -fsSL https://deb.nodesource.com/setup_22.x | bash -
         apt-get install -yq --no-install-recommends nodejs
       fi ;;
  esac
  node_ok
  if ! command -v uv >/dev/null; then
    curl -fsSL https://astral.sh/uv/install.sh | env UV_INSTALL_DIR=/usr/local/bin UV_NO_MODIFY_PATH=1 sh
  fi
  mkdir -p "$OPT"
  uv python install "$PY"
}

claude_cli() {
  # Global (npm) para que todas las personas lo tengan en /usr/local/bin o /usr/bin.
  npm install -g --no-fund --no-audit --allow-scripts=@anthropic-ai/claude-code @anthropic-ai/claude-code
  command -v claude
}

# ---------------- fase rest ----------------
inst_hermes() {
  # Instalación propia, no el instalador de Hermes: un venv de solo lectura compartido y un wrapper.
  [ -d "$OPT/hermes-agent/.git" ] || git clone --quiet --filter=blob:none "$HERMES_GIT" "$OPT/hermes-agent"
  git -C "$OPT/hermes-agent" fetch --quiet origin "$HERMES_COMMIT" 2>/dev/null || true
  git -C "$OPT/hermes-agent" checkout --quiet --force "$HERMES_COMMIT"
  (cd "$OPT/hermes-agent" && UV_PROJECT_ENVIRONMENT=$OPT/venv uv sync --frozen --no-dev --python "$PY" \
    --extra anthropic --extra mcp --extra pty --extra web)
  # Dependencias de plugins acá, como root: el venv es de solo lectura para las personas.
  uv pip install --python "$OPT/venv/bin/python" "hindsight-client>=0.10.1,<2"
  printf '#!/bin/sh\nexec %s/venv/bin/hermes "$@"\n' "$OPT" > /usr/local/bin/hermes
  chmod 755 /usr/local/bin/hermes
  chmod -R a+rX "$OPT"
  hermes --version
}

inst_hindsight() {
  # Un solo Hindsight por máquina, como el anfitrión (usa su login de Claude). Solo escucha en 127.0.0.1.
  # Torch en CPU salvo que haya GPU NVIDIA (la versión con CUDA pesa varios GB). .ok marca una instalación completa.
  if [ ! -f "$OPT/hindsight/.ok" ]; then
    rm -rf "$OPT/hindsight"; uv venv --python "$PY" "$OPT/hindsight"
    uv pip install --python "$OPT/hindsight/bin/python" --torch-backend "$(command -v nvidia-smi >/dev/null && echo auto || echo cpu)" hindsight-api
    touch "$OPT/hindsight/.ok"
  fi
  install -D -m 644 "$HERE/../hindsight/agora_auth.py" "$OPT/hindsight-ext/agora_auth.py"
  cat > /etc/systemd/system/hermes-agora-hindsight.service <<EOF
[Unit]
Description=Hindsight (memoria de hermes-agora)
After=network.target

[Service]
User=$HOST_USER
Environment=HINDSIGHT_API_HOST=127.0.0.1 HINDSIGHT_API_PORT=8888 HINDSIGHT_API_LLM_PROVIDER=claude-code HINDSIGHT_API_LLM_MODEL=haiku
# Una clave por persona y cada una solo en sus bancos (hindsight/agora_auth.py; claves de installer/hs-key.sh).
Environment=PYTHONPATH=$OPT/hindsight-ext HINDSIGHT_API_TENANT_EXTENSION=agora_auth:Tenant HINDSIGHT_API_TENANT_KEYS=/etc/agora/hindsight-keys
Environment=HINDSIGHT_API_OPERATION_VALIDATOR_EXTENSION=agora_auth:Validator HINDSIGHT_API_OPERATION_VALIDATOR_KEYS=/etc/agora/hindsight-keys
Environment=PATH=/usr/local/bin:/usr/bin:/bin
ExecStart=$OPT/hindsight/bin/hindsight-api
Restart=on-failure
RestartSec=5
TimeoutStopSec=75

[Install]
WantedBy=multi-user.target
EOF
  systemctl daemon-reload
  systemctl enable --now hermes-agora-hindsight.service
}

inst_hub() {
  local t; t=$(mktemp -d)
  # HERMES_RELEASE=vX.Y.Z-rcN baja un pre-release (no figura en /latest).
  local rel=releases/latest/download; [ "${HERMES_RELEASE:-latest}" = latest ] || rel=releases/download/$HERMES_RELEASE
  curl -fsSL "https://github.com/$REPO/$rel/agora-hub-linux-x86_64.tar.gz" | tar -xz -C "$t"
  rm -rf "$OPT/hub"; mkdir -p "$OPT/hub"; mv "$t/hub" "$t/web" "$OPT/hub/"; rm -rf "$t"
  ln -sf "$OPT/hub/hub" /usr/local/bin/hub
  install -m 755 "$HERE/agora" /usr/local/bin/agora   # Agora-CLI
  # El Hub del anfitrión (corre sin root) crea/borra personas desde Ajustes: solo estos dos comandos, sin contraseña.
  echo "$HOST_USER" > "$OPT/host"
  install -m 600 "$HERE/answers.env" "$OPT/answers.env"   # lo reusa `agora update`
  printf '%s ALL=(root) NOPASSWD: /usr/local/bin/agora user add *, /usr/local/bin/agora user remove *\n' "$HOST_USER" > /etc/sudoers.d/agora.new
  chmod 440 /etc/sudoers.d/agora.new
  visudo -cf /etc/sudoers.d/agora.new >/dev/null && mv /etc/sudoers.d/agora.new /etc/sudoers.d/agora || { rm -f /etc/sudoers.d/agora.new; echo "sudoers inválido: Ajustes > Usuarios no estará disponible"; }
  chmod -R a+rX "$OPT/hub"
  # Unidad de usuario global: cada persona la activa como hub@<puerto>.
  sed -e "s|^ExecStart=.*|ExecStart=/usr/local/bin/hub serve|" -e "s|^ReadWritePaths=.*|ReadWritePaths=%h $SHARED|" \
    "$HERE/../deploy/hub@.service" > /etc/systemd/user/hub@.service
}

personas() {
  # Grupo y carpeta comunes para la cola de memoria de proyecto (setgid: los archivos heredan el grupo).
  getent group hermes-mem >/dev/null || groupadd hermes-mem
  install -d -m 2770 -g hermes-mem "$SHARED" "$SHARED/whatsapp"   # spool de WhatsApp: <persona>/in y out
  local p src
  src=$(home_of "$HOST_USER")/.claude/.credentials.json
  rm -rf "$OPT/plugin"; cp -r "$HERE/../plugin_agora" "$OPT/plugin"; rm -rf "$OPT/plugin/tests" "$OPT/plugin/scripts"
  rm -rf "$OPT/whatsapp"; cp -r "$HERE/../plugin_agora/whatsapp" "$OPT/whatsapp"; chmod -R a+rX "$OPT/whatsapp"   # se aplica al adaptador de Hermes aquí abajo
  [ -f "$OPT/hermes-agent/plugins/platforms/whatsapp/adapter.py" ] && { sh "$OPT/whatsapp/apply.sh" "$OPT/hermes-agent/plugins/platforms/whatsapp" || echo "aviso: no pude parchar el adaptador de WhatsApp"; }   # como root: el checkout de Hermes es de solo lectura
  cp "$HERE/persona.sh" "$OPT/persona.sh"; install -m 755 "$HERE/hs-key.sh" "$OPT/hs-key.sh"; chmod -R a+rX "$OPT/plugin" "$OPT/persona.sh"
  for p in $(all_personas); do
    id "$p" >/dev/null 2>&1 || { useradd -m -s /bin/bash "$p"; chmod 700 "$(home_of "$p")"; }
    usermod -aG hermes-mem "$p"
    install -d -o "$p" -g hermes-mem -m 2770 "$SHARED/whatsapp/$p" "$SHARED/whatsapp/$p/in" "$SHARED/whatsapp/$p/out"
    if [ "$p" != "$HOST_USER" ] && [ "$SHARE_CLAUDE" = 1 ] && [ -f "$src" ]; then
      install -d -o "$p" -g "$p" -m 700 "$(home_of "$p")/.claude"
      install -o "$p" -g "$p" -m 600 "$src" "$(home_of "$p")/.claude/.credentials.json"
    fi
    loginctl enable-linger "$p"
    for _ in $(seq 30); do [ -S "/run/user/$(id -u "$p")/bus" ] && break; sleep 1; done
    echo "— $p (puerto $(port_of "$p"))"
    bash "$OPT/hs-key.sh" "$p" "$HOST_USER"
    as "$p" bash "$OPT/persona.sh" "$(port_of "$p")" "$MODEL" "$HUB_HOST" "$([ "$p" = "$HOST_USER" ] && echo "$PUBLIC_URL")" "$SHARED/queue.db"
  done
}

verify() {
  local p ok=1 code
  for p in $(all_personas); do
    if as "$p" systemctl --user is-active --quiet "hub@$(port_of "$p")"; then echo "hub de $p: activo"; else echo "hub de $p: CAÍDO"; ok=0; fi
  done
  code=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:7001/" || true)
  echo "web del anfitrión: HTTP $code"; [ "$code" = 200 ] || ok=0
  # Que el 200 sea de nuestro Hub y no de otro servidor: sirve el index.html de la web instalada.
  [ "$(curl -sf "http://127.0.0.1:7001/" | sha256sum)" = "$(sha256sum < "$OPT/hub/web/index.html")" ] || { echo "el puerto 7001 no sirve la web de hermes-agora"; ok=0; }
  # Hindsight baja modelos la primera vez: no se espera, solo se informa.
  systemctl is-active --quiet hermes-agora-hindsight && echo "hindsight: activo (el primer arranque puede tardar)" || echo "hindsight: todavía no arrancó"
  [ $ok = 1 ]
}

# Actualización sin purga (`agora update`): personas = quienes ya tienen Hub, incluidas las de `agora user add`.
# No vuelve a correr persona.sh para no pisar el modelo ni la config que cada persona cambió.
update_personas() {
  rm -rf "$OPT/plugin"; cp -r "$HERE/../plugin_agora" "$OPT/plugin"; rm -rf "$OPT/plugin/tests" "$OPT/plugin/scripts"
  rm -rf "$OPT/whatsapp"; cp -r "$HERE/../plugin_agora/whatsapp" "$OPT/whatsapp"; chmod -R a+rX "$OPT/whatsapp"   # se aplica al adaptador de Hermes aquí abajo
  [ -f "$OPT/hermes-agent/plugins/platforms/whatsapp/adapter.py" ] && { sh "$OPT/whatsapp/apply.sh" "$OPT/hermes-agent/plugins/platforms/whatsapp" || echo "aviso: no pude parchar el adaptador de WhatsApp"; }   # como root: el checkout de Hermes es de solo lectura
  cp "$HERE/persona.sh" "$OPT/persona.sh"; install -m 755 "$HERE/hs-key.sh" "$OPT/hs-key.sh"; chmod -R a+rX "$OPT/plugin" "$OPT/persona.sh"
  local env p h port
  for env in /home/*/.config/agora-hub/*.env; do
    [ -f "$env" ] || continue
    h=${env%/.config/agora-hub/*}; p=$(stat -c %U "$h"); port=$(basename "$env" .env)
    echo "— $p (puerto $port)"
    install -d -m 2770 -g hermes-mem "$SHARED/whatsapp"; install -d -o "$p" -g hermes-mem -m 2770 "$SHARED/whatsapp/$p" "$SHARED/whatsapp/$p/in" "$SHARED/whatsapp/$p/out"
    bash "$OPT/hs-key.sh" "$p" "$HOST_USER"
    # La persona y cada bot (perfil) tienen su copia del plugin: se renuevan todas.
    as "$p" bash -c 'for d in ~/.hermes ~/.hermes/profiles/*; do [ -d "$d/plugins/agora" ] || continue; rm -rf "$d/plugins/agora" && cp -r /opt/hermes-agora/plugin "$d/plugins/agora"; done'
    as "$p" systemctl --user restart "hub@$port"
    as "$p" systemctl --user try-restart hermes-gateway.service || true
  done
  systemctl restart hermes-agora-hindsight.service
}

pair() {
  local env; env=$(home_of "$HOST_USER")/.config/agora-hub/7001.env
  as "$HOST_USER" bash -c "set -a; . '$env'; hub revoke '$DEVICE' >/dev/null 2>&1 || true"
  echo "::show"
  # Sin URL pública y escuchando en 0.0.0.0, el QR lleva una IP real: Tailscale (100.x) si hay, si no la primera.
  local url=$PUBLIC_URL ip
  if [ -z "$url" ] && [ "$HUB_HOST" = 0.0.0.0 ]; then
    ip=$(ip -4 -o addr show scope global | awk '{sub("/.*","",$4); print $4}' | sort -r | grep -m1 '^100\.' || ip -4 -o addr show scope global | awk '{sub("/.*","",$4); print $4; exit}'); url=http://$ip:7001
  fi
  as "$HOST_USER" bash -c "set -a; . '$env'; ${url:+HUB_PUBLIC_URL='$url'} hub pair '$DEVICE'"
  echo "::end"
}

case ${1:?base|rest} in
  base) step "Revisando el sistema" preflight
        step "Borrando Hermes previo" purge
        step "Revisando los puertos" ports
        step "Instalando dependencias (git, node, uv, Python $PY)" deps
        step "Instalando Claude Code" claude_cli ;;
  rest) step "Instalando Hermes" inst_hermes
        step "Instalando Hindsight (memoria)" inst_hindsight
        step "Instalando Agora-Hub" inst_hub
        step "Configurando personas" personas
        step "Verificando" verify
        step "Emparejando '$DEVICE'" pair ;;
  update) step "Actualizando Hermes" inst_hermes
          step "Actualizando Hindsight" inst_hindsight
          step "Actualizando Agora-Hub" inst_hub
          step "Actualizando personas" update_personas ;;
esac
