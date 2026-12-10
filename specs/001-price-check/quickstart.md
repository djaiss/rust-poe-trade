# Quickstart: valider le price check

Guide de validation de bout en bout. Les détails sont dans `contracts/` et `data-model.md`.

## Prérequis

- Session Hyprland (Wayland), Path of Exile lancé via Steam/Proton, client en anglais.
- Toolchain Rust ≥ 1.93 (`mise use -g rust@latest`).
- Node.js (pour régénérer l'oracle APT) et une copie d'APT dans `../awakened-poe-trade`.

## 1. Vérifications automatiques

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

Attendu : les tests de `poe-parser` et `poe-trade` comparent leurs résultats aux fichiers de
`tests/fixtures/expected/` et passent à 100 % (SC-002, SC-003).

Régénérer l'oracle après ajout de fixtures (Node 20 ou plus) :

```sh
npm ci --prefix tools/apt-oracle
node tools/apt-oracle/generate.mjs ../awakened-poe-trade tests/fixtures
```

Les fixtures sont des copies `Ctrl + C` faites en jeu : depuis PoE 3.29, elles sont toujours au
format avancé (lignes `{ Prefix Modifier … }`), sans lequel APT ignore les modificateurs.

Benchmarks (le parser ne doit pas régresser) :

```sh
cargo bench -p poe-parser
```

## 2. Lancement

```sh
cargo build --release
./target/release/rust-poe-trade
```

Attendu : démarrage en moins de 500 ms ; si `~/.config/rust-poe-trade/config.json` n'existe pas,
il est créé à partir de la configuration d'APT. `hyprctl globalshortcuts` liste les raccourcis
`rust-poe-trade:*`.

## 3. Scénarios en jeu

| # | Action | Attendu |
|---|---|---|
| 1 | Focus sur PoE, `hyprctl binds` | les binds `CTRL + D` et `CTRL + ALT + D` sont présents ; ils disparaissent quand une autre fenêtre a le focus |
| 2 | Survoler un unique de l'inventaire, `Ctrl + D` | fenêtre à gauche du panneau d'inventaire en moins de 100 ms, jeu toujours focus, annonces affichées après la réponse du site (US1) |
| 3 | Relâcher Ctrl, bouger la souris | la fenêtre se ferme |
| 4 | `Ctrl + D`, garder Ctrl, aller sur la fenêtre | la fenêtre devient interactive ; en sortir rend le focus au jeu et la ferme |
| 5 | Pile d'orbes, `Ctrl + D` | échange en gros : taux, stock, valeur de la pile (US2) |
| 6 | Rare, `Ctrl + Alt + D` | fenêtre interactive, stats préremplies à ±10 % ; modifier un filtre marque les résultats comme périmés ; relancer ; ouvrir le lien dans le navigateur (US3) |
| 7 | Échap dans la fenêtre verrouillée | fermeture, focus rendu au jeu |
| 8 | Titre de la fenêtre | taux divine/chaos ; clic → choix de la ligue, conservé au redémarrage (US4) |
| 9 | `Ctrl + D` sur un emplacement vide | rien, ou message « aucun objet copié » |
| 10 | Price checks répétés pendant une heure | aucun refus pour dépassement de limite, aucun plantage (SC-004) |

Comparer visuellement la fenêtre avec celle d'APT sur le même objet (disposition, largeur,
couleurs, informations affichées).

## 4. Budgets de performance (constitution, principe VI)

```sh
./tools/measure.sh   # RSS et CPU au repos pendant 60 s, puis fenêtre ouverte
```

Attendu : RSS au repos < 50 Mo, CPU au repos 0 %, fenêtre affichée < 100 ms après le raccourci
(horodatage dans les logs avec `RUST_LOG=rust_poe_trade=debug`).

### Mesures (2026-12-10, build release, Hyprland 0.56, écran 3840 × 2160 à l'échelle 1,5)

| Budget | Mesure | Résultat |
|--------|--------|----------|
| RSS au repos < 50 Mo | 28,8 Mo (anonyme 17,8 Mo), prix poe.ninja de la ligue chargés | ✅ |
| CPU au repos 0 % | 0 ms de temps CPU sur 60 s (`tools/measure.sh 60`) | ✅ |
| Démarrage < 500 ms | 3 ms du lancement au log `startup` (raccourcis enregistrés) | ✅ |
| Fenêtre < 100 ms | 2,4 à 2,7 ms entre le texte de l'objet et la fenêtre ouverte (`RPT_DEBUG_ITEM`, sans l'attente du presse-papiers) | ✅ |

Chargement en arrière-plan au démarrage : ligues en 0,2 s, prix poe.ninja (4,4 Mo de JSON) en
0,3 à 0,45 s.
