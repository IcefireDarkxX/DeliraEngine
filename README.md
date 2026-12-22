# DeliraEngine

Motore grafico 3D con motore fisico e scripting Lua, scritto in Rust.

## Stack tecnico

- **Rust + Cargo** (workspace con crate dedicate)
- **wgpu + winit** per rendering GPU e gestione finestra
- **Lua** (via `mlua`) per gli script di sviluppo/gioco
- Fisica a corpi rigidi con collisioni e constraints

## Struttura del workspace

| Crate | Responsibility |
| --- | --- |
| `delira_core` | Type comuni, math, scene graph, time |
| `delira_render` | Renderer wgpu: finestra, camera, mesh, shader, materiali |
| `delira_physics` | Motore fisico: corpi rigidi, collisioni, constraints |
| `delira_script` | Binding Lua per le API del motore |
| `delira_app` | Binary applicativo che integra tutti i moduli |

## Stato del progetto

Lavoro in corso: la prima versione funzionante sarà consegnata tramite pull request.
