# Desplegar el Hub

Una instancia del Hub por persona (cada una con su usuario Unix, su Hermes y su puerto).

```bash
cargo build --release --manifest-path hub/Cargo.toml
install -Dm755 hub/target/release/hub ~/.local/bin/hub
(cd web && npm ci && npm run build)            # genera web/build

mkdir -p ~/.config/hermes-hub ~/.config/systemd/user
cat > ~/.config/hermes-hub/7001.env <<'ENV'
HUB_ADDR=127.0.0.1:7001          # en el servidor: la IP de Tailscale
HUB_STATE=/home/USUARIO/.local/state/hermes-hub-7001
HUB_WEB=/ruta/a/web/build
HERMES_BIN=/ruta/absoluta/a/hermes
HUB_PUBLIC_URL=https://hub.ejemplo.ts.net   # opcional: URL que lleva el QR de `hub pair`
ENV
cp deploy/hub@.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now hub@7001
loginctl enable-linger "$USER"                 # que siga corriendo sin sesión abierta
```

Notas:
- `EnvironmentFile` no expande `%h` ni `$HOME`: escribí rutas absolutas en el `.env` .
- Emparejar un dispositivo: `HUB_STATE=... HUB_ADDR=... hub pair celular` (usa las mismas variables que la instancia) e imprime token y QR.
- Revocar: `hub revoke celular`; las conexiones abiertas de ese dispositivo se cierran en unos segundos.
- Logs: `journalctl --user -u hub@7001 -f`.
