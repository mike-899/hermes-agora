#!/usr/bin/env bash
# TUI del instalador. Corre en la máquina del usuario (cualquier Linux o macOS, bash 3.2: sin arrays asociativos).
# Junta respuestas, las escribe en answers.env y corre installer/run.sh en el destino (local o por SSH) con sudo.
# La contraseña de sudo se pide una vez, vive solo en memoria y viaja por stdin a `sudo -S`.
set -euo pipefail
: "${SRC:?correlo con install.sh}" "${WORK:?}"
trap 'rm -rf "$WORK"' EXIT
LOG=$WORK/install.log
ACCENT=212

# ---------- primitivas de UI (gum si está, si no texto plano) ----------
title() { if [ -n "$GUM" ]; then "$GUM" style --border rounded --border-foreground $ACCENT --padding "1 3" --margin "1 0" --bold "$@"; else printf '\n== %s ==\n' "$*"; fi; }
note() { if [ -n "$GUM" ]; then "$GUM" style --foreground 245 "$@"; else printf '%s\n' "$*"; fi; }
warn() { if [ -n "$GUM" ]; then "$GUM" style --foreground 203 --bold "$@"; else printf '! %s\n' "$*"; fi; }
choose() { # choose "pregunta" opción…
  local q=$1; shift
  if [ -n "$GUM" ]; then "$GUM" choose --header "$q" --cursor.foreground $ACCENT "$@"; return; fi
  printf '%s\n' "$q" >&2; local i=1 o; for o in "$@"; do printf '  %d) %s\n' $i "$o" >&2; i=$((i+1)); done
  local n; read -r -p '> ' n; eval "printf '%s\n' \"\${$n}\""
}
ask() { # ask "pregunta" "valor por defecto"
  if [ -n "$GUM" ]; then "$GUM" input --header "$1" --value "${2:-}" --cursor.foreground $ACCENT; return; fi
  local v; read -r -p "$1 [${2:-}] " v; printf '%s\n' "${v:-${2:-}}"
}
secret() {
  if [ -n "$GUM" ]; then "$GUM" input --password --header "$1"; return; fi
  local v; read -r -s -p "$1 " v; echo >&2; printf '%s\n' "$v"
}
confirm() { if [ -n "$GUM" ]; then "$GUM" confirm --selected.background $ACCENT "$1"; else local v; read -r -p "$1 [s/N] " v; [ "$v" = s ]; fi; }
die() { warn "$*"; exit 1; }

# ---------- destino: R ejecuta un comando en la máquina donde se instala ----------
MODE=local SSH_TARGET="" SSH_PORT=22
SSH_OPTS=()
R() { if [ "$MODE" = ssh ]; then ssh "${SSH_OPTS[@]}" -p "$SSH_PORT" "$SSH_TARGET" "$@"; else bash -c "$*"; fi; }
RT() { if [ "$MODE" = ssh ]; then ssh "${SSH_OPTS[@]}" -t -p "$SSH_PORT" "$SSH_TARGET" "$@"; else bash -c "$*"; fi; } # con terminal
SUDO=""   # contraseña de sudo ("" si el usuario remoto es root)
rsudo() { # rsudo "comando" → corre como root en el destino; la contraseña va por stdin y no queda en disco ni en `ps`
  if [ "$RUSER" = root ]; then R "$1"; else { printf '%s\n' "$SUDO"; cat; } | R "sudo -S -p '' bash -c $(printf %q "$1")"; fi
}

# ---------- 1. bienvenida y modo ----------
clear 2>/dev/null || true
title "hermes-agora · instalador" "Hermes personalizado, con su Hub, su memoria y sus apps."
[ -n "$GUM" ] || note "(No se pudo bajar gum: sigo en modo texto.)"
case $(choose "¿Dónde instalo?" "Instalar en esta máquina" "Instalar en otra máquina por SSH") in
  *SSH*) MODE=ssh ;;
esac

if [ "$MODE" = ssh ]; then
  SSH_TARGET=$(ask "Conexión SSH (usuario@host)" "")
  [ -n "$SSH_TARGET" ] || die "Falta la conexión."
  SSH_PORT=$(ask "Puerto SSH" 22)
  # Una sola conexión maestra: la clave o contraseña de SSH se pide una vez para todo el proceso.
  SSH_OPTS=(-o ControlMaster=auto -o "ControlPath=$WORK/ssh-%C" -o ControlPersist=15m -o ServerAliveInterval=20)
  note "Conectando con $SSH_TARGET…"
  ssh "${SSH_OPTS[@]}" -p "$SSH_PORT" "$SSH_TARGET" true || die "No pude conectar con $SSH_TARGET."
fi
RUSER=$(R 'id -un')

# ---------- 2. sudo, una sola vez ----------
if [ "$RUSER" != root ]; then
  for _ in 1 2 3; do
    SUDO=$(secret "Contraseña de sudo de $RUSER (se pide una sola vez)")
    if printf '%s\n' "$SUDO" | R "sudo -S -p '' -v" 2>/dev/null; then break; fi
    warn "Contraseña incorrecta."; SUDO=""
  done
  [ -n "$SUDO" ] || die "Sin sudo no puedo instalar."
fi

# ---------- 3. detección ----------
note "Revisando el destino…"
DETECT=$(R 'bash -s' < "$SRC/installer/detect.sh")
dget() { printf '%s\n' "$DETECT" | sed -n "s/^$1=//p"; }
DISTRO=$(dget distro); ARCH=$(dget arch)
title "Destino: $(dget pretty) · $ARCH · usuario $RUSER"
case $DISTRO in debian|ubuntu|arch) ;; *) die "Distro no soportada ($DISTRO). Por ahora: Debian, Ubuntu o Arch." ;; esac
[ "$ARCH" = x86_64 ] || die "Por ahora el Hub solo se publica para x86_64."
[ "$RUSER" != root ] || die "Entrá con tu usuario (el anfitrión), no como root: el anfitrión es una persona con su propio Hub."
FOUND=$(printf '%s\n' "$DETECT" | sed -n 's/^found=//p')
if [ -n "$FOUND" ]; then
  warn "Encontré una instalación previa de Hermes. Se va a BORRAR todo esto (memoria, chats, configuración):"
  printf '%s\n' "$FOUND" | sed 's/^/   • /'
  confirm "¿Borrar todo y hacer una instalación limpia?" || die "Cancelado: no toqué nada."
fi

# ---------- 4. configuración ----------
title "Configuración"
PERSONAS=$(ask "Otras personas a crear (usuarios Unix, separados por espacio; vacío = ninguna)" "")
for p in $PERSONAS; do printf '%s' "$p" | grep -Eq '^[a-z_][a-z0-9_-]{0,31}$' || die "Nombre de usuario inválido: $p"; done
COMMONS=1; confirm "¿Crear commons (la persona de todos, dueña de lo compartido)?" || COMMONS=0
SHARE_CLAUDE=0
if [ -n "$PERSONAS" ] || [ $COMMONS = 1 ]; then
  confirm "¿Las demás personas usan tu cuenta de Claude? (si no, cada una hace su login después)" && SHARE_CLAUDE=1
fi
MODEL=$(ask "Modelo por defecto" "claude-sonnet-5-5")
case $(choose "¿Desde dónde se va a abrir el Hub?" "Desde la red (LAN o Tailscale)" "Solo desde esta máquina o detrás de un proxy o túnel") in
  *red*) HUB_HOST=0.0.0.0 ;; *) HUB_HOST=127.0.0.1 ;;
esac
PUBLIC_URL=$(ask "URL pública del Hub del anfitrión para el QR (vacío = http://<ip>:7001)" "")
DEVICE=$(ask "Nombre del primer dispositivo a emparejar" "celular")

# ---------- 5. resumen ----------
summary="Modo:        $([ $MODE = ssh ] && echo "SSH → $SSH_TARGET" || echo local)
Destino:     $(dget pretty)
Anfitrión:   $RUSER (Hub en el puerto 7001)
Commons:     $([ $COMMONS = 1 ] && echo sí || echo no)
Personas:    ${PERSONAS:-ninguna}
Modelo:      $MODEL
Hub escucha: $HUB_HOST
Borra Hermes previo: $([ -n "$FOUND" ] && echo SÍ || echo 'no hay')"
title "$summary"
confirm "¿Arranco?" || die "Cancelado."

# ---------- 6. archivos al destino ----------
cat > "$WORK/answers.env" <<EOF
HOST_USER=$(printf %q "$RUSER")
PERSONAS=$(printf %q "$PERSONAS")
COMMONS=$COMMONS
SHARE_CLAUDE=$SHARE_CLAUDE
MODEL=$(printf %q "$MODEL")
HUB_HOST=$HUB_HOST
PUBLIC_URL=$(printf %q "$PUBLIC_URL")
DEVICE=$(printf %q "$DEVICE")
REPO=${HERMES_REPO:-mike-899/hermes-agora}
HERMES_RELEASE=$(printf %q "${HERMES_RELEASE:-latest}")
EOF
# Ruta absoluta resuelta como el usuario: con sudo, $HOME pasa a ser /root (Arch, Ubuntu) y no encontraría los archivos.
DEST=$(R 'printf %s "$HOME"')/.cache/hermes-agora-installer
R "rm -rf $DEST && mkdir -p $DEST"
(cd "$SRC" && tar -cz installer plugin_agora deploy hindsight) | R "tar -xz -C $DEST"
R "cat > $DEST/installer/answers.env" < "$WORK/answers.env"

# ---------- 7. instalación con progreso ----------
# run.sh emite "::step <título>", "::ok", "::fail" y "::show"/"::end" (bloque a mostrar tal cual); el resto es log.
phase() {
  local cur="" showing=0 line
  set +e
  rsudo "bash $DEST/installer/run.sh $1" < /dev/null 2>&1 | while IFS= read -r line; do
    printf '%s\n' "$line" >> "$LOG"
    if [ $showing = 1 ]; then [ "$line" = "::end" ] && showing=0 || printf '%s\n' "$line"; continue; fi
    case $line in
      "::step "*) cur=${line#::step }; printf '  … %s\r' "$cur" ;;
      "::ok")     printf '  \033[32m✓\033[0m %s\n' "$cur" ;;
      "::fail")   printf '  \033[31m✗\033[0m %s\n' "$cur" ;;
      "::show")   showing=1 ;;
    esac
  done
  local rc=${PIPESTATUS[0]}
  set -e
  return "$rc"
}
run_phase() {
  while ! phase "$1"; do
    warn "Falló un paso. Últimas líneas del log:"; tail -n 15 "$LOG" | sed 's/^/   /'
    case $(choose "¿Qué hago?" "Reintentar" "Ver el log completo" "Abortar") in
      Reintentar) ;;
      Ver*) ${PAGER:-less} "$LOG"; confirm "¿Reintentar?" || die "Abortado. Log: guardalo antes de salir: $LOG" ;;
      *) cp "$LOG" "./hermes-agora-install.log" 2>/dev/null; die "Abortado. Log en ./hermes-agora-install.log" ;;
    esac
  done
}

title "Instalando"
run_phase base

# Login de Claude: interactivo y como el anfitrión (no necesita sudo).
if ! R 'claude auth status >/dev/null 2>&1'; then
  title "Login de Claude" "Abrí el link que aparece y pegá el código."
  RT 'claude auth login' || die "El login de Claude falló. Volvé a correr el instalador."
fi

run_phase rest
cp "$LOG" "./hermes-agora-install.log" 2>/dev/null || true
title "hermes-agora instalado" "Abrí la app (o el link de arriba) y emparejá con el QR." "Log: ./hermes-agora-install.log"
