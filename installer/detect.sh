#!/usr/bin/env bash
# Corre en el destino SIN sudo (por stdin). Imprime key=value: distro, arquitectura y restos de Hermes a borrar.
. /etc/os-release 2>/dev/null || true
id=${ID:-desconocida}
case " ${ID:-} ${ID_LIKE:-} " in
  *" arch "*) id=arch ;; *" ubuntu "*) id=ubuntu ;; *" debian "*) id=debian ;;
esac
echo "distro=$id"
echo "pretty=${PRETTY_NAME:-$(uname -s)}"
echo "arch=$(uname -m)"
# Misma lista que borra purge() en run.sh. Sin sudo no se ven los homes ajenos de modo 700: se informan como posibles.
for h in /root /home/*; do
  for p in .hermes .local/bin/hermes .local/bin/hub .config/hermes-hub .config/systemd/user/hub@.service .config/systemd/user/hermes-gateway.service; do
    [ -e "$h/$p" ] && echo "found=$h/$p"
  done
  ls -d "$h"/.local/state/hermes-hub* 2>/dev/null | sed 's/^/found=/'
done
for p in /opt/hermes-agora /usr/local/bin/hermes /usr/local/bin/hub /etc/systemd/system/hermes-agora-hindsight.service; do
  [ -e "$p" ] && echo "found=$p"
done
command -v hermes >/dev/null && echo "found=$(command -v hermes) (en el PATH)"
true
