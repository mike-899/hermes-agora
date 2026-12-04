# Despliegue en vps-1 (dominio público)

Estado: **plan, nada desplegado**. Revisado en solo lectura el 2026-12-04. Complementa `deploy/README.md` (receta del Hub por usuario).

## Estado actual de vps-1
- Debian 13, 4 CPU, 7,8 GB RAM, 88 GB libres. Todo corre como root.
- Gateway de Hermes v0.23.5: unidad de usuario `hermes-gateway.service` (`Restart=always`, linger activo), escucha en `127.0.0.1:37351`.
- Tailscale (`100.104.158.45`) y `cloudflared` con túnel **por token** (`/etc/cloudflared/token`). Su ingress está en el panel de Cloudflare Zero Trust, no en un `config.yml`; no se vio qué sirve hoy.
- `claude` 2.1.332 ya logueado (claude.ai).
- **No hay**: Hub, Hindsight, `uv`, `cargo`, proxy, perfiles `gael`/`amigo` (`~/.hermes/profiles`), backups.
- Firewall iptables con todo en ACCEPT (solo reglas de Tailscale); públicamente solo escucha SSH. SSH: `PermitRootLogin yes`; `PasswordAuthentication no` en `sshd_config` pero `yes` en `sshd_config.d/50-cloud-init.conf` → verificar cuál gana y desactivar.

## Decisión: exposición por dominio público
Hub en `127.0.0.1:7001` → túnel cloudflared → `https://<hostname>`. Cloudflare termina TLS y pasa WebSocket. No se abre ningún puerto. El token de dispositivo es la única barrera, por eso los puntos de seguridad de abajo son previos a abrirlo.

Pendiente del usuario: hostname, y añadir en el panel de Cloudflare el ingress `<hostname>` → `http://localhost:7001` (no tocar el túnel sin confirmar qué otras cosas sirve).

## Checklist
1. **HTTPS/proxy**: túnel cloudflared (arriba). `HUB_PUBLIC_URL=https://<hostname>` para el QR de `hub pair`. Opcional: Cloudflare Access delante de la web (las apps Tauri necesitarían service token).
2. **systemd**: plantilla `deploy/hub@.service` (usuario, con hardening). Crear usuario Unix no-root con linger y home 700. Unidades nuevas: `hub@`, Hindsight. Compilar el Hub en local (la VPS no tiene `cargo`) y copiar binario + `web/build`. Logs: `journalctl --user -u hub@PUERTO`.
3. **Auth del LLM**: Hindsight usa provider `claude-code`; hay que loguear `claude` bajo el usuario que lo ejecute (hoy solo root). Decidir usuario y dónde vive el secreto; nunca en el repo.
4. **Tokens de dispositivo**. Ya hecho: un token por dispositivo, solo sha256 en disco, comparación en tiempo constante, `hub revoke` cierra conexiones en ~3 s, token del WS como subprotocolo `hub-token.<t>` (no en URL). Falta (según el código revisado):
   - límite de intentos fallidos por IP (IP real en `CF-Connecting-IP`);
   - tope de tamaño de mensaje en el WebSocket (hoy solo `/upload` tiene `DefaultBodyLimit`);
   - comando `rotate`;
   - comprobar `Origin` del WS;
   - atar el actor de chats compartidos al token (ver ToDo).
5. **Backups** (nada programado): `$HUB_STATE`, `~/.hermes/projects.db`, `.env`, `config.yaml`, base de Hindsight (pg0), `.hermes-ui/` de cada proyecto. Propuesta: timer diario con `restic`/`rsync` al NAS por Tailscale. Definir qué se migra desde local y qué arranca limpio.
6. **Actualización/healthcheck**: script de despliegue (build local → copiar → reiniciar) guardando el binario anterior para rollback; endpoint `/health` en el Hub y chequeo externo.

## Orden sugerido
Esperar a que terminen las fases en curso (cambian el Hub) → puntos de seguridad del 4 → crear usuario y unidades (2, 3) → túnel y hostname (1) → backups y script (5, 6) → prueba e2e desde el celular (emparejar, chatear, refrescar a mitad de respuesta).

## No verificado
Contenido real del túnel actual, tamaño de las bases de datos, qué gana en la config de SSH, comportamiento del WS detrás de Cloudflare (timeouts de inactividad: probar ping/keepalive).
