# project-memory

Plugin de Hermes que agrega memoria compartida por proyecto encima de Hindsight. Cubre las etapas 2, 3 y 4 del diseño: `/project use`, inyección por turno, cola de propuestas con verificación y detección por `.hermes/project.yaml`.

## Estado en esta máquina (17 nov 2026)

Está instalado y funcionando, probado de punta a punta con Hermes v0.23.2 y Claude Code como modelo (`claude-sonnet-4-6`, con tu login de `claude`):

- **Servidor Hindsight 1.2.1**: corre en `127.0.0.1:8888` con [hindsight/start.sh](../hindsight/start.sh), Postgres embebido y Claude Code (`haiku`) para extraer hechos. Para que arranque solo, instalá el servicio de usuario:
  ```bash
  ln -sf /mnt/shared/Proyectos/Hermes-Agora/hindsight/hindsight.service ~/.config/systemd/user/ && systemctl --user enable --now hindsight
  ```
  Antes, cerrá el `start.sh` que esté corriendo a mano.
- **Perfiles** `gael` y `amigo`, creados por [setup-profiles.sh](../setup-profiles.sh): proveedor Hindsight con banco privado `person-<perfil>`, este plugin, y `terminal.home_mode: profile` para el amigo.
- **Repos de demo** con archivo marcador: `demo/inari` y `demo/secundaria`.

Qué se comprobó con Hermes real:

1. Dentro de `demo/inari`, el agente del amigo detectó `inari` por el archivo marcador y propuso un hecho (#1).
2. El amigo no pudo verificarlo (no está en `admin_profiles`). Gael lo verificó y se publicó en `project-inari`.
3. En una sesión nueva, el amigo respondió con el hecho sin usar herramientas, citando "verificado por gael". El hecho le llegó por la inyección automática del turno.
4. Gael, en `demo/secundaria`, no recibió nada de Inari.
5. Gael recuerda un dato personal; el amigo no lo sabe.

**Trampas que encontré:**
- Las sesiones locales que pasan por el gateway (por ejemplo `chat -q ... --oneshot`) llegan al comando con `platform="local"` y no con `source=None`. Ya está corregido.
- El gateway local (`hermes gateway run --idle-exit`) mantiene cargada la versión vieja del plugin. Después de copiar código nuevo, corré `hermes gateway stop`.
- `plugins install hindsight` en modo no interactivo saltea las dependencias. Hay que correr `plugins enable hindsight` después.

## Instalación (por perfil)

Copiá la carpeta en `$HERMES_HOME/plugins/` de cada perfil (`~/.hermes/plugins/` para el perfil por defecto, `~/.hermes/profiles/<nombre>/plugins/` para los demás) y habilitala:

```bash
hermes -p amigo plugins enable project-memory
```

Config en el `config.yaml` de cada perfil:

```yaml
plugins:
  entries:
    project-memory:
      settings:
        hindsight_url: http://localhost:8888
        projects: [inari, secundaria]     # en el perfil del amigo: [inari]
        admin_profiles: [gael]
        # opcionales: project_bank_template, inject_limit (6), queue_path, min_reranker (sin piso), timeout (10)
```

La clave de Hindsight del plugin va en el `.env` del perfil como `PROJECT_MEMORY_HINDSIGHT_API_KEY`, separada de la del proveedor.

En un repo, `.hermes/project.yaml`:

```yaml
project: inari
```

## Instalación con un usuario Unix por persona

[setup-profiles.sh](../setup-profiles.sh) tiene dos modos. `MODE=local` (por defecto) es el entorno de prueba de dos perfiles bajo un mismo usuario. Para la instalación real, cada persona corre **como su usuario**:

```bash
MODE=per-user PROJECTS="inari" ADMIN_PERSONS="gael" ./setup-profiles.sh
```

Eso deja `bank_id_template: person-{person}` (la persona es el usuario Unix; todos sus perfiles y bots comparten el banco) y `admin_persons` en el plugin. No usar este modo con los perfiles `gael` y `amigo` de un mismo usuario: `{person}` juntaría sus bancos.

Para llevar los bancos viejos `person-<perfil>` al nombre por persona (nunca borra el origen; simulacro por defecto):

```bash
python project_memory/scripts/migrate_private_banks.py --map person-gael=person-<usuario>          # mira qué copiaría
python project_memory/scripts/migrate_private_banks.py --map person-gael=person-<usuario> --apply  # copia
```

Copia los documentos originales con su mismo `document_id` (se puede repetir sin duplicar); Hindsight vuelve a extraer los hechos con su LLM.

### Cola común entre usuarios Unix

La cola es un SQLite. Con varios usuarios tiene que estar en un directorio de grupo. Se configura con la variable de entorno `PROJECT_MEMORY_QUEUE_PATH` (en el entorno de cada gateway) o con el setting `queue_path`; el setting manda. Preparación, **como administrador del servidor** (esto no lo hace el plugin ni los scripts):

```bash
sudo groupadd hermes-mem
sudo usermod -aG hermes-mem gael && sudo usermod -aG hermes-mem amigo   # y volver a iniciar sus sesiones/servicios
sudo install -d -m 2770 -g hermes-mem /srv/hermes-shared                # setgid: los archivos nuevos heredan el grupo
# cada usuario: PROJECT_MEMORY_QUEUE_PATH=/srv/hermes-shared/queue.db
```

La cola ya se crea con modo 660. SQLite también crea `queue.db-wal`/`-journal` junto al archivo: por eso el directorio (y no solo el archivo) necesita grupo y setgid, y `umask 007` en los servicios. Qué usuario corre Hindsight sigue sin decidirse (PLAN §12).

## Uso

| Dónde | Qué |
| --- | --- |
| Cualquier sesión | `/project use inari`, `/project show`, `/project clear` |
| Solo sesión local (CLI/TUI/desktop) y perfil admin | `/project pending`, `/project verify <id>`, `/project reject <id>` |
| El agente | `project_memory_recall`, `project_memory_propose`, `project_memory_status` |
| Hermes Desktop | Panel "Memoria de proyecto", indicador `◆ inari · N pendientes` en la barra de estado y el comando "Memoria de proyecto: abrir panel" en la paleta (⌘K) |

### Hermes Desktop

El paquete trae su propia parte para Desktop (`desktop/plugin.js`) y un backend (`dashboard/plugin_api.py`, rutas en `/api/plugins/project-memory/`). No hay que modificar Desktop: al copiar la carpeta en `plugins/` de un perfil, Desktop toma la parte de UI sola. Viene apagada: activala en **Capabilities → Plugins**.

El panel muestra, para la conversación enfocada:

- **El proyecto activo** y de dónde sale: vinculado a la sesión o detectado por `.hermes/project.yaml`. Tiene un botón por proyecto permitido para vincular la sesión, y otro para quitar la vinculación.
- **Una búsqueda** en la memoria verificada, con autor y verificador de cada resultado.
- **La cola de propuestas.** El perfil admin ve toda la cola con botones Verificar y Rechazar. Los demás ven solo la de sus proyectos, sin botones.

Se actualiza en vivo: cuando un agente propone o alguien verifica, el backend emite `plugin.project-memory.queue.changed` y el panel se refresca. Al admin le aparece un aviso "Nueva propuesta #N". Si no llega el evento, el panel igual consulta cada 20 s.

Detalles:
- Desktop cuenta como sesión local, como CLI y TUI, así que desde el panel se puede revisar la cola. Los chats de mensajería siguen sin poder.
- La vinculación del panel usa el id guardado de la sesión (`focusedStoredSessionId`), el mismo que recibe el hook del turno.
- Con un backend remoto (`hermes serve` en otra máquina), la parte de Desktop se instala aparte, desde **Install from Git** con Desktop marcado (ver la documentación del SDK).

Para sembrar el banco a mano: proponer y verificar. Lo que se cargue directo en `project-<nombre>` sin la etiqueta `status:verified` **no se recupera**, porque la búsqueda usa `all_strict`.

### Memoria privada y proyectos: cómo se mantiene separada

El proveedor oficial de Hindsight guarda **cada turno** en el banco privado. Dentro de un proyecto eso copiaba los hechos del proyecto a la memoria privada, y desde otro proyecto aparecían. Por eso:

- Hay que poner `"auto_retain": false` en `$HERMES_HOME/hindsight/config.json` de cada perfil ([setup-profiles.sh](../setup-profiles.sh) lo hace).
- El plugin guarda los turnos en el banco privado (`post_llm_call`) **solo cuando la sesión no tiene proyecto** (ni vinculado, ni nativo, ni por `.hermes/project.yaml`, esté o no habilitado). `private_retain: false` lo apaga.
- Dentro de un proyecto, lo personal se guarda solo si se pide ("guardá esto en mi memoria personal"): el agente usa `hindsight_retain`. Recordar sigue funcionando igual desde cualquier proyecto.

Hindsight extrae hechos con un LLM y a veces pierde un dato opaco (un código suelto). Si algo importante no aparece al recordar, repetilo con una frase natural.

### Pruebas

`tests/e2e_isolation.py` corre la matriz completa (2 perfiles × 2 proyectos) contra Hermes y Hindsight reales, con códigos aleatorios, y comprueba que la memoria de usuario es privada pero visible desde cualquier proyecto, y que la de proyecto es visible para todos los perfiles solo dentro de su proyecto: `python tests/e2e_isolation.py` (con un Python que tenga `hindsight-client`).

Pruebas unitarias, desde la carpeta que contiene `project_memory/`:

```bash
python -m pytest project_memory/tests -q    # lógica, backend REST (necesita fastapi+httpx) y, con HINDSIGHT_TEST_URL, Hindsight real
```

```bash
cd project_memory/tests/desktop && REACT_DIR=~/.hermes/hermes-agent/apps/desktop/node_modules node --import ./register.mjs run.mjs
```

## Lo que verifiqué y lo que decidí

Leí Hermes (`NousResearch/hermes-agent`, commit `3f5a11f6`, 17 nov 2026) y Hindsight (`vectorize-io/hindsight`, cliente 1.2.1).

| Punto del diseño | Resultado | Decisión |
| --- | --- | --- |
| Contexto que recibe un plugin común | `ctx.session_cwd()` da el directorio de la sesión, también en el gateway. `ctx.profile_name` da el perfil. El hook `pre_llm_call` recibe `session_id`, `user_message`, `platform` y `sender_id`. | La etapa 4 (archivo marcador) ya está hecha. |
| Inyección del hook | Si el hook devuelve `{"context": ...}`, el texto se agrega al mensaje del usuario y no al prompt del sistema. Un hook que lanza una excepción se salta sin cortar el turno. | Se usa así. Si Hindsight está caído, ese turno no lleva memoria del proyecto. |
| Convivencia con el proveedor | El proveedor inyecta por el canal del gestor de memoria y el plugin por `pre_llm_call`, así que no se pisan. **Falta probarlo con Hermes corriendo.** | — |
| **El proveedor oficial ya tiene bancos por repo** | `bank_id_template` acepta `{project}` (nombre del repo git), hay `.hindsight/config.toml` en repos de confianza y existen `additional_banks` y `recall_additional_banks`. | **No usarlos para bancos de proyecto.** Convierten el banco del proyecto en el primario, y el proveedor guarda cada turno ahí, sin verificación. `recall_additional_banks` es fijo por perfil, no por proyecto. |
| `bank_id_template` | Confirmado: `{profile}`, `{workspace}`, `{project}`, `{platform}`, `{user}`, `{session}`. | Usar `person-{profile}` para el banco privado. |
| `recall_tags_match` | `any` y `all` **incluyen** recuerdos sin tags. `any_strict`, `all_strict` y `exact` los excluyen. | El plugin busca con `["status:verified"]` y `all_strict`. |
| Permisos por banco | No existen. Una clave abre todos los bancos de su tenant. La extensión `StaticKeysTenantExtension` (del registro de extensiones) da un esquema de Postgres por usuario. | Ver "Riesgos que quedan". |
| `MEMORY.md` / `USER.md` | Solo se apagan por perfil (`memory_enabled`, `user_profile_enabled`), no por proyecto. | Fuera del alcance del plugin. |
| Gateways multiplexadas | `ctx.state` y `ctx.get_config` ya están separados por perfil. | El plugin no guarda estado de perfil a nivel de módulo. |
| Revisión "solo desde el CLI" | En CLI, TUI y desktop, el comando recibe `source=None`. En chats de mensajería recibe un `SessionSource`. | `source is None` decide si la sesión es local. |

### Cambios al diseño

1. **Lista `projects` por perfil, que falla cerrada.** Con el diseño original, el perfil del amigo podía hacer `/project use secundaria`, o un repo clonado con un `.hermes/project.yaml` falso podía apuntarlo a otro banco. Ahora un perfil solo ve los proyectos de su lista, y una lista vacía significa ningún proyecto.
2. **La cola es compartida entre perfiles.** `ctx.state` es por perfil, así que la cola no puede vivir ahí: si el amigo propone, vos tenés que ver la propuesta. Va en `queue_path` (por defecto `~/.hermes/project-memory/queue.db`), fuera de `profiles/`.
3. **Filtro de credenciales** al proponer (prefijos `sk-`, `ghp_`, `AKIA`, JWT, `password=`...). Es una ayuda, no reemplaza la revisión.
4. **Sin piso de relevancia por defecto.** Probé `reranker >= 0.25`, como sugiere la guía del proveedor, pero el reranker local le da ~0,003 a un hecho escueto y verificado (`as=d` frente a "¿cuánto vale as?") y lo descartaba. Como el banco del proyecto es chico y curado, se inyectan los 6 más relevantes sin corte. `min_reranker` lo vuelve a activar, solo para la inyección automática.
5. **Si publicar falla, la propuesta vuelve a pendiente**, así no se pierde.
6. **Los proyectos nativos de Hermes cuentan.** Si la conversación está dentro de un proyecto de Hermes (Desktop → Proyectos, `$HERMES_HOME/projects.db`), se usa su slug. Orden: `/project use` > proyecto de Hermes > `.hermes/project.yaml`. Los proyectos nativos son por perfil: dos perfiles comparten memoria cuando sus proyectos tienen el mismo slug (`asd`) y los dos lo tienen en `projects`. `"*"` en `projects` habilita cualquier proyecto.
7. **El banco del proyecto guarda texto literal.** Al verificar, el plugin configura el banco con `retain_extraction_mode: verbatim` y `enable_observations: false`. En el modo por defecto, el LLM de Hindsight decide qué guardar: descartó `as=d` entero y agregó hechos derivados que nadie verificó ("Gaël propuso el hecho…").
8. **Aviso en cada turno.** Cuando hay proyecto activo, el turno lleva una nota que dice que la memoria del proyecto se escribe con `project_memory_propose`. Sin esa nota, el agente usaba `hindsight_retain` o `memory`, que son privados: `as=d` terminó en `person-gael` y por eso aparecía en otros proyectos.

### Riesgos que quedan

- **Las claves están en disco.** La clave del plugin puede escribir en `project-*`. Un agente con terminal que la lea desde `.env` puede saltarse la cola. La clave del proveedor tampoco separa bancos. La solución es la del diseño: el terminal del amigo en Docker, montando solo la carpeta de Inari. Además, `StaticKeysTenantExtension` con un tenant por persona y otro compartido para los proyectos convierte la separación de bancos privados en una pared de verdad.
- **La vinculación usa el `session_id`.** Si Hermes rota la sesión (por ejemplo, al comprimir), la vinculación de `/project use` se pierde y hay que repetirla. Con el archivo marcador eso no pasa.
- Todavía no está probado contra un Hermes y un Hindsight reales. Las pruebas usan fakes que imitan la API leída en el código.
- Fuera de este plugin: los nodos y el navegador remoto, Hermes-Relay y las cuentas por perfil.
