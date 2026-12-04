#!/usr/bin/env bash
# Release de Hermes Agora: UNA versión para Hub, web, shell de escritorio y shell Android.
# Uso: scripts/release.sh 0.2.0 "notas"   (sin notas usa "Hermes Agora <versión>")
# Fuente de verdad de la versión: shell/src-tauri/tauri.conf.json (Android deriva versionName/versionCode de ahí).
set -euo pipefail
V=${1:?versión X.Y.Z}; NOTES=${2:-"Hermes Agora $V"}
cd "$(dirname "$0")/.."
SHELL_OUT=${HUB_SHELL:-${HUB_STATE:-$HOME/.local/state/hermes-hub}/shell}
BASE=${HUB_PUBLIC_URL:?HUB_PUBLIC_URL (URL pública del Hub, p. ej. https://hub.ejemplo.ts.net)}
export TAURI_SIGNING_PRIVATE_KEY_PATH=${TAURI_SIGNING_PRIVATE_KEY_PATH:-$HOME/.tauri/hermes.key} TAURI_SIGNING_PRIVATE_KEY_PASSWORD=${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}

# 1. misma versión en todo
sed -i -E "0,/\"version\": \"[^\"]+\"/s//\"version\": \"$V\"/" shell/src-tauri/tauri.conf.json web/package.json
sed -i -E "0,/^version = \"[^\"]+\"/s//version = \"$V\"/" hub/Cargo.toml shell/src-tauri/Cargo.toml

# 2. builds
(cd web && npm ci && npm run build)
cargo build --release --manifest-path hub/Cargo.toml
(cd shell && cargo tauri build --bundles appimage && cargo tauri android build --apk)

# 3. publicar en $HUB_SHELL (el Hub lo sirve en /shell/ y los clientes se actualizan solos)
mkdir -p "$SHELL_OUT"
AI=$(ls shell/src-tauri/target/release/bundle/appimage/*.AppImage)
APK=shell/src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
cp "$AI" "$AI.sig" "$SHELL_OUT/"; cp "$APK" "$SHELL_OUT/hermes-$V.apk"
IFS=. read -r MA MI PA <<<"$V"
cat > "$SHELL_OUT/latest.json" <<JSON
{ "version": "$V", "notes": "$NOTES", "pub_date": "$(date -u +%FT%TZ)",
  "platforms": { "linux-x86_64": { "signature": "$(cat "$AI.sig")", "url": "$BASE/shell/$(basename "$AI")" } } }
JSON
echo "{ \"versionCode\": $((MA*1000000+MI*1000+PA)), \"version\": \"$V\", \"apk\": \"hermes-$V.apk\", \"sha256\": \"$(sha256sum "$APK" | cut -d' ' -f1)\" }" > "$SHELL_OUT/android.json"
echo "Publicado Hermes Agora v$V en $SHELL_OUT. Reiniciá el Hub si cambió hub/ o web/ (systemctl --user restart hub@PUERTO)."
