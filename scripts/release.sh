#!/usr/bin/env bash
# Release de Agora: UNA versión para Hub, web, shell de escritorio y shell Android, publicada como GitHub Release
# (las apps se actualizan desde ahí, sin depender del Hub de nadie). Requiere `gh` autenticado.
# Uso: scripts/release.sh 0.2.0 "notas"   (sin notas usa "Agora <versión>")
# Fuente de verdad de la versión: shell/src-tauri/tauri.conf.json (Android deriva versionName/versionCode de ahí).
set -euo pipefail
V=${1:?versión X.Y.Z}; NOTES=${2:-"Agora $V"}
cd "$(dirname "$0")/.."
REPO=${HERMES_REPO:-mike-899/hermes-agora}
BASE=https://github.com/$REPO/releases/download/v$V
OUT=$(mktemp -d)
# tauri-cli solo lee el CONTENIDO de la clave en TAURI_SIGNING_PRIVATE_KEY; NO_STRIP evita el fallo de linuxdeploy con binutils nuevos.
export TAURI_SIGNING_PRIVATE_KEY=${TAURI_SIGNING_PRIVATE_KEY:-$(cat "${TAURI_SIGNING_KEY_FILE:-$HOME/.tauri/hermes.key}")} TAURI_SIGNING_PRIVATE_KEY_PASSWORD=${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-} NO_STRIP=true

export HERMES_KEYSTORE=${HERMES_KEYSTORE:-$HOME/.tauri/hermes-android.jks} HERMES_KEYSTORE_PASSWORD=${HERMES_KEYSTORE_PASSWORD:-$(cat "$HOME/.tauri/hermes-android.pass")}

# 1. misma versión en todo
sed -i -E "0,/\"version\": \"[^\"]+\"/s//\"version\": \"$V\"/" shell/src-tauri/tauri.conf.json web/package.json
sed -i -E "0,/^version = \"[^\"]+\"/s//version = \"$V\"/" hub/Cargo.toml shell/src-tauri/Cargo.toml
sed -i -E "s/^VERSION=[^ ]+/VERSION=$V/" installer/agora

# 2. builds
(cd web && npm ci && npm run build)
# Hub en contenedor con glibc vieja (bookworm, 2.36) para que corra en Debian 12+; el target va aparte del de hub/target.
docker run --rm -v "$PWD":/src -w /src -e CARGO_TARGET_DIR=/src/hub/target/bookworm -u "$(id -u):$(id -g)" -e CARGO_HOME=/src/hub/target/bookworm/.cargo rust:1-bookworm cargo build --release --manifest-path hub/Cargo.toml
(cd shell && cargo tauri build --bundles appimage && cargo tauri android build --apk)

# 3. publicar como GitHub Release (latest.json y android.json salen de /releases/latest/download/)
AI=$(ls shell/src-tauri/target/release/bundle/appimage/*.AppImage)
APK=shell/src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk
# Hub + web para install.sh (lo baja de /releases/latest/download/agora-hub-linux-x86_64.tar.gz).
mkdir -p "$OUT/hubpkg"; cp hub/target/bookworm/release/hub "$OUT/hubpkg/"; cp -r web/build "$OUT/hubpkg/web"
tar -C "$OUT/hubpkg" -czf "$OUT/agora-hub-linux-x86_64.tar.gz" hub web; rm -rf "$OUT/hubpkg"
AIN=Hermes-$V.AppImage; cp "$AI" "$OUT/$AIN"; cp "$AI.sig" "$OUT/$AIN.sig"; cp "$APK" "$OUT/hermes-$V.apk"
IFS=. read -r MA MI PA <<<"${V%%-*}"   # 0.2.0-rc1 → 0 2 0
cat > "$OUT/latest.json" <<JSON
{ "version": "$V", "notes": "$NOTES", "pub_date": "$(date -u +%FT%TZ)",
  "platforms": { "linux-x86_64": { "signature": "$(cat "$AI.sig")", "url": "$BASE/$AIN" } } }
JSON
echo "{ \"versionCode\": $((MA*1000000+MI*1000+PA)), \"version\": \"$V\", \"apk\": \"hermes-$V.apk\", \"sha256\": \"$(sha256sum "$APK" | cut -d' ' -f1)\" }" > "$OUT/android.json"
# Con sufijo (-rc1) es pre-release: /releases/latest no lo ve, así que las apps instaladas no se actualizan a él.
PRE=(); [ "$V" = "${V%%-*}" ] || PRE=(--prerelease)
gh release create "v$V" "${PRE[@]}" --repo "$REPO" --title "Agora v$V" --notes "$NOTES" "$OUT"/*
echo "Publicado Agora v$V en https://github.com/$REPO/releases/tag/v$V. Las apps instaladas lo detectan al abrir."
