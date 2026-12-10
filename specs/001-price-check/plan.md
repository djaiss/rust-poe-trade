# Implementation Plan: Price check

**Branch**: `feat/price-check` | **Date**: 2026-12-10 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/001-price-check/spec.md`

## Summary

Porter le price check d'Awakened PoE Trade en Rust pour Hyprland : `Ctrl + D` / `Ctrl + Alt + D`
copient l'objet survolé, l'analysent comme le parser d'APT, et affichent une fenêtre overlay
native avec filtres et résultats du site de trade officiel. Approche (voir
[research.md](./research.md)) : raccourcis via les raccourcis globaux Hyprland ajoutés seulement
quand le jeu a le focus, copie via `send_shortcut`, presse-papiers via `wlr-data-control`,
fenêtre `layer-shell` rendue par `iced` en logiciel, données du jeu d'APT embarquées avec
leurs index. La logique d'APT (parser, filtres, requêtes) est portée dans des crates pures,
testées contre un oracle qui exécute le code d'APT.

## Technical Context

**Language/Version**: Rust stable ≥ 1.93, édition 2024

**Primary Dependencies**: `iced` (rendu logiciel) + `iced_layershell`, `wayland-client` /
`wayland-protocols` (global shortcuts Hyprland), `wl-clipboard-rs`, `ureq` (`rustls`),
`serde`/`serde_json`, données embarquées avec index fnv1a-32 (research R9), `regex`, `tracing`. Tests : `criterion`.
Versions exactes fixées au spike R6.

**Storage**: fichier JSON de configuration compatible APT (`contracts/config.md`) ; données du
jeu embarquées dans le binaire ; cache HTTP en mémoire pour la session.

**Testing**: `cargo test` (unitaires + golden files comparés à l'oracle APT), `criterion`,
vérification manuelle en jeu (`quickstart.md`).

**Target Platform**: Linux (Arch/Omarchy), Hyprland sous Wayland (configuration en Lua), PoE via
Steam/Proton (XWayland).

**Project Type**: application de bureau (overlay) + bibliothèques internes.

**Performance Goals**: fenêtre affichée < 100 ms après le raccourci ; démarrage < 500 ms ;
analyse d'un objet < 1 ms.

**Constraints**: RSS au repos < 50 Mo ; CPU au repos 0 % ; aucun webview ; pas de `tokio` ;
aucune lecture de `/dev/input` ni droit supplémentaire ; une seule action envoyée au jeu par
appui ; respect des limites de débit du site de trade.

**Scale/Scope**: un utilisateur, une machine ; ~4 Mo de données du jeu ; portage d'environ
40 fichiers d'APT (parser, filtres, trade, fenêtre).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principe | Vérification | Statut |
|---|---|---|
| I. Linux d'abord | Appels directs aux sockets Hyprland et protocoles Wayland, aucune abstraction multiplateforme ; validation en jeu (`quickstart.md` §3) | ✅ |
| II. Parité APT | Chaque module cite son fichier APT de référence ; divergences listées plus bas | ✅ |
| III. Interface et raccourcis | Raccourcis et défauts d'APT, config au même schéma avec import, fenêtre de même largeur et disposition ; écarts dus à Wayland documentés | ✅ |
| IV. Rust natif | Binaire unique, pas d'Electron/Node à l'exécution (Node seulement pour générer l'oracle de test) ; `fmt`/`clippy`/`test` dans le quickstart | ✅ |
| V. Oracle de test | Crates pures `poe-parser` et `poe-trade`, golden files générés par le code d'APT, procédure manuelle en jeu | ✅ |
| VI. Performance | Rendu logiciel sans GPU, données sans copie, pas de runtime async, interrogation du curseur seulement fenêtre ouverte, mesures dans le quickstart ; spike mémoire avant le reste | ✅ sous réserve du spike R6 |
| Règles de GGG | Une copie par appui, aucune lecture mémoire, limiteur de débit porté d'APT | ✅ |

**Divergences documentées par rapport à APT** :
- Raccourcis consommés par Hyprland au lieu d'être observés par `uiohook` : le jeu ne voit pas
  `Ctrl + D` (identique au comportement d'APT sous Windows).
- Pas de navigateur intégré (constitution, principe VI) : liens ouverts avec `xdg-open`.
- Suivi de la souris par interrogation de Hyprland pendant que la fenêtre rapide est ouverte, au
  lieu d'un hook global de la souris.

**Re-check après Phase 1** : le design (data-model, contracts) ne crée aucune nouvelle violation.
Le seul risque ouvert est le budget mémoire d'iced (R6), traité par un spike bloquant avec un
plan B défini (`smithay-client-toolkit` + `tiny-skia` sans framework).

## Project Structure

### Documentation (this feature)

```text
specs/001-price-check/
├── plan.md              # This file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/           # Phase 1
│   ├── config.md
│   ├── hyprland.md
│   └── external-apis.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
Cargo.toml                  # workspace, profil release (LTO, codegen-units = 1, strip)
crates/
├── poe-data/               # données du jeu d'APT embarquées + index fnv1a-32 (build.rs)
│   ├── build.rs
│   ├── data/en/            # items.ndjson, stats.ndjson, client_strings (origine : APT, MIT)
│   └── src/lib.rs
├── poe-parser/             # portage de renderer/src/parser/ (pur, sans I/O)
│   ├── src/
│   └── benches/
├── poe-trade/              # filtres, presets, construction des requêtes, client HTTP,
│   └── src/                #   limiteur de débit, poe.ninja (logique pure + client ureq)
│       ├── filters/        #   ← web/price-check/filters/
│       ├── query/          #   ← trade/pathofexile-trade.ts, pathofexile-bulk.ts, common.ts
│       ├── rate_limit.rs   #   ← trade/RateLimiter.ts
│       └── client.rs
├── hypr/                   # sockets IPC Hyprland, global shortcuts, binds dynamiques,
│   └── src/                #   send_shortcut, curseur, presse-papiers
└── app/                    # binaire `rust-poe-trade` : config, état du price check, UI iced
    └── src/
        ├── config.rs       #   ← web/Config.ts (contracts/config.md)
        ├── session.rs      #   machine à états PriceCheckSession (data-model.md)
        └── ui/             #   ← PriceCheckWindow.vue, CheckedItem.vue, filters/*.vue, trade/*.vue
tests/
└── fixtures/
    ├── items/              # textes d'objets copiés en jeu
    └── expected/           # sorties de l'oracle APT (JSON)
tools/
├── apt-oracle/             # script Node qui exécute le parser et les filtres d'APT
└── measure.sh              # mesure RSS/CPU (principe VI)
```

**Structure Decision**: workspace Cargo à plusieurs crates pour séparer la logique pure
(`poe-parser`, `poe-trade`, testables sans Wayland ni réseau, principe V) des couches système
(`hypr`) et de l'interface (`app`). Les crates suivent le découpage d'APT pour garder une
correspondance directe fichier à fichier.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Node.js dans l'outillage de test (`tools/apt-oracle`) | Exécuter le code d'APT lui-même pour produire les résultats attendus (principe V) | Écrire les résultats attendus à la main : lent, et reproduirait nos propres erreurs d'interprétation. Node n'est jamais embarqué dans l'application (principe IV respecté). |
