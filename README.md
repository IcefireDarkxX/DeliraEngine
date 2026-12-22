# DeliraEngine

Motore grafico 3D con motore fisico e scripting Lua, scritto in Rust.

## Funzionalità

- **Renderer wgpu + winit**: finestra, camera orbitale, depth buffer, shader PBR (GGX) con luce direzionale, ambient, roughness e metallic per mesh
- **Geometria**: primitive cube e UV sphere, caricamento modelli OBJ (con normalizzazione delle normali e triangolazione dei poligoni)
- **Fisica a corpi rigidi**: forme sphere e box, gravità, integrazione semi-implicita, solver a impulsi sequenziali con attrito e restitution, manifold SAT a 15 assi con clipping della faccia incidente; i corpi connessi da un joint non collidono tra loro
- **Joint**: spherical (point-to-point) e fixed (vincolo lineare + angolare)
- **Ragdoll**: componente humanoid a 11 corpi e 10 joint spherical, con pose statica attivabile/disattivabile da Lua per l'effetto ragdoll
- **Scripting Lua 5.4** (via `mlua`): spawn di corpi e joint, gravità, camera, letture/scritture di stato, callback `tick(dt)` per frame

## Requisiti

- Rust stable con Cargo
- GPU con supporto Vulkan, DirectX 12 o Metal

## Build e test

```bash
cargo build --workspace
cargo test --workspace
```

## Esecuzione

```bash
cargo run -p delira_app -- scripts/demo.lua
```

Il demo crea una torre di box, palline rimbalzanti, un pendolo con joint sferico, una coppia vincolata con joint fisso e un ragdoll che viene attivato dopo 3 secondi e collassa; la camera orbita automaticamente. Premi **Esc** per uscire.

## Struttura del workspace

| Crate | Responsibility |
| --- | --- |
| `delira_core` | Transform, scene graph, camera rig, fixed timestep |
| `delira_render` | Renderer wgpu, mesh, parser OBJ, shader WGSL |
| `delira_physics` | Corpi rigidi, collisioni, solver, joint |
| `delira_ragdoll` | Componente ragdoll: scheletro humanoid e RagdollSystem |
| `delira_script` | Binding Lua per le API del motore |
| `delira_app` | Binary `delira` che integra tutti i moduli |

## API Lua

Tutte le funzioni stanno nella tabella globale `engine`.

- `engine.spawn_body(opts) -> handle`
  - `shape`: `"ball"` (con `radius`) oppure `"box"` (con `half_extents = {x, y, z}`)
  - `position`, `rotation` (quaternion `{x, y, z, w}`), `lin_vel`, `ang_vel`: tabelle vettoriali
  - `density` (default 1), `static` (default false), `restitution` (default 0), `friction` (default 0.6)
- `engine.spawn_joint(opts)`: `type` `"spherical"` o `"fixed"`, `body1`, `body2`, `anchor1`, `anchor2` (ancore in coordinate locali)
- `engine.spawn_ragdoll(offset) -> handle`: crea uno scheletro humanoid in pose statica nell'offset indicato
- `engine.set_ragdoll_active(handle, bool)`: `true` attiva l'effetto ragdoll (corpi dinamici), `false` torna alla pose statica
- `engine.ragdoll_count() -> integer`
- `engine.set_gravity({x, y, z})`
- `engine.get_position(handle)`, `engine.get_rotation(handle)`, `engine.get_linear_velocity(handle)`
- `engine.set_position(handle, vec)`, `engine.set_linear_velocity(handle, vec)`, `engine.set_angular_velocity(handle, vec)`
- `engine.set_camera({yaw, pitch, distance, target})`
- `engine.body_count() -> integer`
- `engine.log(message)`
- `function tick(dt)` globale, opzionale, chiamata a ogni frame

I vettori possono essere tabelle con campi `x/y/z` oppure array `{x, y, z}`.

## Limitazioni note

- Nessun sampling di texture: i materiali usano colore, roughness e metallic
- Box-box: il caso edge-edge usa un contatto approssimato
- Nessun sleeping dei corpi e rimozione dei corpi non supportata
