# ToDo

Vocabulario en [AGENTS.md](AGENTS.md#vocabulario-y-paradigma).

- [ ] **Instalador de agora**: un script que instale todo (Hermes, Hindsight, Plugin-Agora, Agora-Hub, Agora-Desktop), configure perfiles y personas, y deje una instalación de agora limpia. Base posible: `scripts/setup-profiles.sh` y `deploy/README.md`.
- [ ] **Agora-CLI** (`agora --help`): hay uno mínimo en `installer/agora` (`status`, `pair`, `devices`, `revoke`). Falta: perfiles, proyectos (sumar miembros), cola de memoria.
- [ ] Renombrar `project_memory/` → Plugin-Agora y el resto de nombres viejos.
- [x] **Miembros y admin por proyecto** en `.agora/project.yaml` (v0.2.0-rc1). Falta un comando para sumar miembros (hoy se edita el archivo).
- [ ] **Commons como persona**: bots, memoria privada, chats y tipos de chat con ámbito commons.
- [ ] Bots creados antes del 2026-12-06 tienen `ui_meta['hermes-bots']`: el Hub ya no los lista (instalación limpia, sin migración).
- [ ] **Invitación**: cómo el admin suma a otra persona a un proyecto si cada una tiene su propio Hub.
- [ ] **Salida**: qué pasa con la memoria privada, la de bot y los chats al sacar a alguien de un proyecto o borrar un usuario.
- [ ] Definir quién administra commons y si un bot de commons puede leer la memoria de un proyecto.
- [ ] **Anfitrión**: `agora user add/remove` en Agora-CLI, solo para el anfitrión.
