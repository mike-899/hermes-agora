# ToDo

Vocabulario en [AGENTS.md](AGENTS.md#vocabulario-y-paradigma).

- [ ] **Instalador de agora**: un script que instale todo (Hermes, Hindsight, Plugin-Agora, Agora-Hub, Agora-Desktop), configure perfiles y personas, y deje una instalación de agora limpia. Base posible: `scripts/setup-profiles.sh` y `deploy/README.md`.
- [x] **Agora-CLI** (`installer/agora`): `status`, `pair`, `devices`, `revoke`, `project list|members|add-member|remove-member`, `user add|remove`. Falta: perfiles y cola de memoria.
- [x] Renombrado: `plugin_agora/` (Plugin-Agora), `agora-hub`, «Agora».
- [x] **Miembros y admin por proyecto** en `.agora/project.yaml` (v0.2.0-rc1). Se suman con `agora project add-member`.
- [ ] **Commons como persona**: bots, memoria privada, chats y tipos de chat con ámbito commons.
- [ ] Bots creados antes del 2026-12-06 tienen `ui_meta['hermes-bots']`: el Hub ya no los lista (instalación limpia, sin migración).
- [ ] **Invitación**: cómo el admin suma a otra persona a un proyecto si cada una tiene su propio Hub.
- [ ] **Salida**: qué pasa con la memoria privada, la de bot y los chats al sacar a alguien de un proyecto o borrar un usuario.
- [ ] Definir quién administra commons y si un bot de commons puede leer la memoria de un proyecto.
- [x] **Anfitrión**: `agora user add/remove`, solo como root (sin probar en una instalación real).
