---

description: "Task list for the price check feature"
---

# Tasks: Price check

**Input**: Design documents from `/specs/001-price-check/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: inclus. La constitution (principe V) et la spec (SC-002, SC-003) exigent que la logique
pure soit testée contre l'oracle APT. Les tests d'une étape sont écrits avant son implémentation
et doivent d'abord échouer.

**Organization**: tâches groupées par user story ; chaque story est testable seule.

**Référence APT** : les chemins `APT:…` désignent des fichiers de
`../awakened-poe-trade/` (https://github.com/SnosMe/awakened-poe-trade). Chaque module porté
reproduit le comportement du fichier cité (constitution, principe II).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: peut être fait en parallèle (fichiers différents, pas de dépendance en cours)
- **[Story]**: user story concernée (US1 à US4)

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: workspace Cargo, outillage et qualité

- [X] T001 Installer la toolchain Rust ≥ 1.93 via `mise` et la fixer pour le projet dans `mise.toml` (research R12)
- [X] T002 Créer le workspace Cargo (édition 2024) avec les crates `poe-data`, `poe-parser`, `poe-trade`, `hypr`, `app` et le profil release `lto = "fat"`, `codegen-units = 1`, `opt-level = 3`, `panic = "abort"`, `strip = true` dans `Cargo.toml` et `crates/*/Cargo.toml` (plan, Project Structure)
- [X] T003 [P] Ajouter `rustfmt.toml`, `clippy.toml` et les lints du workspace (`[workspace.lints]`, `clippy::pedantic` en avertissement) dans `Cargo.toml`
- [X] T004 [P] Ajouter le workflow CI `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` dans `.github/workflows/rust.yml` (job nommé `Rust`)
- [X] T005 [P] Compléter `.gitignore` avec `target/` et `tools/apt-oracle/node_modules/`
- [X] T006 [P] Copier `APT:renderer/public/data/en/{items.ndjson,stats.ndjson,client_strings.js}` (les index `*.index.bin` d'APT sont générés à son build et absents du dépôt ; `build.rs` construit les nôtres) dans `crates/poe-data/data/en/`, avec la licence MIT d'APT et l'origine dans `crates/poe-data/data/NOTICE.md` (research R9)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: valider les choix risqués (spikes), puis poser les briques communes à toutes les
stories.

**⚠️ CRITICAL**: aucune user story ne commence avant la fin de cette phase. Si un spike échoue,
appliquer l'alternative de `research.md` et mettre à jour `plan.md` avant de continuer.

### Spikes (validation en jeu, research.md)

- [X] T007 Spike R6 : binaire jetable `spikes/ui-memory/` affichant une surface `iced_layershell` (rendu logiciel, sans `wgpu`) avec une liste de 20 lignes ; mesurer la RSS au repos et fenêtre ouverte ; consigner versions et mesures dans `specs/001-price-check/research.md` (budget < 50 Mo au repos, sinon plan B)
- [X] T008 [P] Spike R1/R3 : binaire jetable `spikes/shortcut-copy/` qui enregistre `rust-poe-trade:price-check` via `hyprland_global_shortcuts_manager_v1`, ajoute le bind `CTRL + D` par `hyprctl eval`, puis envoie `Ctrl + C` à PoE par `send_shortcut` et lit le presse-papiers ; consigner le résultat (et le passage éventuel à `uinput`) dans `specs/001-price-check/research.md`
- [X] T009 [P] Spike R2/R5 : dans `spikes/shortcut-copy/`, mesurer la latence de `j/cursorpos` sur le socket IPC, vérifier le bind de relâchement de `Control_L` et l'affichage d'une surface layer-shell `overlay` au-dessus de PoE en plein écran ; consigner dans `specs/001-price-check/research.md`

### Données du jeu

- [X] T010 Écrire `crates/poe-data/build.rs` qui construit les index fnv1a-32 de `items.ndjson` et `stats.ndjson` (par nom, par `refName`, par `ref` de stat et par matcher) et convertit `client_strings.js`, d'après `APT:renderer/src/assets/make-index-files.mjs` (research R9)
- [X] T011 Exposer l'API de recherche (`item_by_translated`, `item_by_ref`, `items_iter`, `stat_by_ref`, `stat_by_match_str`, `stats_iter`, `pseudo_stat_by_ref`, `CLIENT_STRINGS`), port de `APT:renderer/src/assets/data/index.ts`, dans `crates/poe-data/src/lib.rs`, avec tests unitaires dans `crates/poe-data/src/lib.rs`

### Oracle APT (principe V)

- [X] T012 Écrire `tools/apt-oracle/generate.mjs` (avec `tools/apt-oracle/package.json`) qui charge le parser, `create-item-filters.ts`, `create-stat-filters.ts`, `create-presets.ts` et la construction des requêtes d'APT depuis un chemin donné, en remplaçant le `fetch` de `APT:renderer/src/assets/data/index.ts` par des lectures disque, et écrit un JSON par fixture dans `tests/fixtures/expected/` (research R11)
- [X] T013 [P] Rassembler au moins 100 textes d'objets copiés en jeu (uniques, rares, magiques, gemmes, monnaies, fragments, cartes, cartes divinatoires, objets corrompus, non identifiés, miroirs) dans `tests/fixtures/items/*.txt` (SC-002)
- [X] T014 Générer les résultats attendus avec `node tools/apt-oracle/generate.mjs ../awakened-poe-trade tests/fixtures` et les committer dans `tests/fixtures/expected/`

### Intégration Hyprland (contracts/hyprland.md)

- [X] T015 [P] Implémenter le client des sockets IPC (`.socket.sock` : requête texte/JSON, `j/clients`, `j/monitors`, `j/cursorpos`, `eval`, `dispatch`) avec erreur claire si `HYPRLAND_INSTANCE_SIGNATURE` manque, dans `crates/hypr/src/ipc.rs`
- [X] T016 [P] Implémenter l'écoute de `.socket2.sock` (événements `activewindowv2`, `closewindow`) sur un thread dédié, publiée sur un canal, dans `crates/hypr/src/events.rs`
- [X] T017 Implémenter la détection du jeu (classe `rustPoeTrade.gameWindowClass`, géométrie de la fenêtre et de l'écran, largeur du panneau `hauteur × 986 / 1600` d'après `APT:renderer/src/web/overlay/OverlayWindow.vue`) dans `crates/hypr/src/game.rs`

### Configuration (contracts/config.md)

- [X] T018 Écrire les tests de lecture, d'import depuis `~/.config/awakened-poe-trade/apt-data/config.json`, de valeurs par défaut et de conservation des champs inconnus dans `crates/app/tests/config.rs` (data-model.md `Config`, contracts/config.md)
- [X] T019 Implémenter `Config` (champs du contrat, défauts d'APT tirés de `APT:renderer/src/web/Config.ts` et `PriceCheckWindow.vue`, champs inconnus conservés via `serde_json::Value`, chemin XDG, import au premier lancement) dans `crates/app/src/config.rs`
- [X] T020 [P] Implémenter la conversion des raccourcis au format APT (`"Ctrl + Alt + D"`) vers la syntaxe Hyprland (`"CTRL + ALT + D"`), avec tests, dans `crates/hypr/src/shortcut_format.rs` (contracts/config.md, « Format des raccourcis »)

### Application

- [X] T021 Créer le squelette de l'application : point d'entrée, journalisation `tracing` (`RUST_LOG`), arrêt propre sur `SIGINT`/`SIGTERM`, boucle iced sans fenêtre visible au repos, dans `crates/app/src/main.rs`
- [X] T022 [P] Définir le thème reprenant la palette et la police d'APT (`APT:renderer/tailwind.config.js`, classes `gray-800`/`gray-900`, `fontSize`) dans `crates/app/src/ui/theme.rs`
- [X] T023 [P] Écrire `tools/measure.sh` qui relève la RSS (`/proc/<pid>/status`) et le CPU au repos pendant 60 s puis fenêtre ouverte (quickstart §4)

**Checkpoint**: spikes validés, données, oracle, IPC Hyprland, configuration et squelette prêts.

---

## Phase 3: User Story 1 - Price check rapide d'un objet (Priority: P1) 🎯 MVP

**Goal**: `Ctrl + D` sur un objet ouvre une fenêtre non focalisée qui affiche l'objet reconnu,
les filtres préremplis et les annonces les moins chères ; elle se ferme ou devient interactive
comme dans APT.

**Independent Test**: survoler un unique de l'inventaire, `Ctrl + D` : fenêtre à côté du panneau
en < 100 ms, jeu toujours focalisé, annonces affichées ; relâcher Ctrl et bouger : fermeture
(quickstart §3, scénarios 1 à 4 et 9).

### Tests for User Story 1 ⚠️

- [X] T024 [P] [US1] Test golden : analyse de chaque fixture comparée à `tests/fixtures/expected/*.json` (champ `parsed`) dans `crates/poe-parser/tests/oracle.rs` (SC-002)
- [X] T025 [P] [US1] Test golden : filtres d'objet, filtres de stats, presets et requête de recherche classique comparés à l'oracle (champs `presets` — filtres et stats de chaque preset, preset actif —, `tradeMode` et `tradeQuery` des fixtures en mode `trade` ; le mode `bulk` relève de US2) dans `crates/poe-trade/tests/oracle.rs` (SC-003)
- [X] T026 [P] [US1] Tests du limiteur de débit (règles lues dans `X-Rate-Limit-*`, attente imposée par `Retry-After`, aucune requête au-delà d'une règle) dans `crates/poe-trade/tests/rate_limit.rs`
- [X] T027 [P] [US1] Tests de la machine à états de la fenêtre rapide (transitions de data-model.md `PriceCheckSession`, seuil de 2,5 × `fontSize`) dans `crates/app/tests/session.rs`

### Implementation for User Story 1 — analyse des objets (poe-parser)

- [X] T028 [P] [US1] Porter les types de `APT:renderer/src/parser/ParsedItem.ts` et `meta.ts` (`ItemRarity`, `ItemCategory`, `ItemInfluence`) dans `crates/poe-parser/src/item.rs` (data-model.md `ParsedItem.rarity`, `ParsedItem.category`, `ParsedItem.influences`)
- [X] T029 [P] [US1] Porter `APT:renderer/src/parser/stat-translations.ts` (correspondance des lignes de stats, valeurs, moyennes de rolls) dans `crates/poe-parser/src/stat_translations.rs`
- [X] T030 [P] [US1] Porter `APT:renderer/src/parser/advanced-mod-desc.ts` et `modifiers.ts` (en-têtes de mods avancés, types, tiers, `sumStatsByModType`) dans `crates/poe-parser/src/modifiers.rs` (data-model.md `ParsedItem.stats_by_type`)
- [X] T031 [P] [US1] Porter `APT:renderer/src/parser/magic-name.ts` et `calc-q20.ts` dans `crates/poe-parser/src/magic_name.rs` et `crates/poe-parser/src/calc_q20.rs` (data-model.md `ParsedItem.armour_*`, `ParsedItem.weapon_*`, `ParsedItem.base_percentile`)
- [X] T032a [US1] Porter la structure de `APT:renderer/src/parser/Parser.ts` : `parseClipboard`, découpage en sections, rareté, nom, type de base et catégorie (résolution via `poe-data`, variantes `infoVariants`), `ParseError` et ses codes d'erreur, dans `crates/poe-parser/src/parser.rs` (data-model.md `ParsedItem.raw_text`) ; le test golden T024 doit passer sur ces champs
- [X] T032b [US1] Porter les analyseurs de section restants de `Parser.ts` (propriétés d'armure et d'arme, cartes, Heist, gemmes, prérequis, niveau d'objet, qualité, châsses, piles, influences, corrompu/miroir/non identifié/fracturé/synthétisé, sections de modificateurs, refus des Sentinel non uniques) dans `crates/poe-parser/src/parser/sections.rs` (data-model.md `ParsedItem.item_level`, `ParsedItem.quality`, `ParsedItem.sockets`, `ParsedItem.stack_size`, `ParsedItem.is_unidentified`, `ParsedItem.is_corrupted`, `ParsedItem.is_mirrored`) ; T024 passe en entier
- [X] T033 [US1] Ajouter le benchmark `criterion` de l'analyse sur toutes les fixtures (< 1 ms par objet) dans `crates/poe-parser/benches/parse.rs`

### Implementation for User Story 1 — filtres et recherche (poe-trade)

- [X] T034 [P] [US1] Porter `APT:renderer/src/web/price-check/filters/interfaces.ts` dans `crates/poe-trade/src/filters/types.rs` (data-model.md `ItemFilters`, `StatFilter.trade_id`, `StatFilter.tag`, `StatFilter.roll`, `StatFilter.option`, `StatFilter.disabled`, `StatFilter.not`)
- [X] T035 [US1] Porter `APT:…/filters/create-item-filters.ts` dans `crates/poe-trade/src/filters/item_filters.rs` (data-model.md `ItemFilters`)
- [X] T036 [US1] Porter `APT:…/filters/create-stat-filters.ts` et `util.ts`, avec la plage `searchStatRange` (défaut 10 %) dans `crates/poe-trade/src/filters/stat_filters.rs` (data-model.md `StatFilter.roll`)
- [X] T037 [US1] Porter `APT:…/filters/pseudo/*.ts` dans `crates/poe-trade/src/filters/pseudo/` (un module par fichier APT)
- [X] T038 [US1] Porter `APT:…/filters/create-presets.ts` et le choix du preset initial dans `crates/poe-trade/src/filters/presets.rs` (data-model.md `FilterPreset`)
- [X] T039 [US1] Porter la construction de la requête de recherche classique et de la réponse (`createTradeRequest`, `requestTradeResultList`, `requestResults`, regroupement `collapseListings`) de `APT:…/trade/pathofexile-trade.ts` dans `crates/poe-trade/src/query/trade.rs` (data-model.md `SearchResult`, contracts/external-apis.md)
- [X] T040 [US1] Porter `APT:…/trade/RateLimiter.ts` dans `crates/poe-trade/src/rate_limit.rs` (data-model.md `RateLimiterState`)
- [X] T041 [US1] Implémenter le client HTTP `ureq`/`rustls` (User-Agent générique, cache de session d'après `APT:…/trade/Cache.ts`, délai `apiLatencySeconds` d'après `artificial-slowdown.ts`, passage par le limiteur) dans `crates/poe-trade/src/client.rs` (contracts/external-apis.md)

### Implementation for User Story 1 — intégration système (hypr)

- [X] T042 [US1] Implémenter l'enregistrement des raccourcis globaux `rust-poe-trade:*` via le protocole `hyprland_global_shortcuts_manager_v1` (validé au spike T008) dans `crates/hypr/src/global_shortcuts.rs`
- [X] T043 [US1] Implémenter le cycle de vie des binds dynamiques (ajout quand le jeu a le focus, retrait sinon, retrait de tous à l'arrêt, détection d'un conflit avec un bind existant) dans `crates/hypr/src/binds.rs` (contracts/hyprland.md, « Cycle de vie des binds »)
- [X] T044 [P] [US1] Implémenter la copie de l'objet (`send_shortcut` `CTRL` + `C` vers la fenêtre du jeu ; pas de secours `uinput`, inutile d'après le spike T008) dans `crates/hypr/src/input.rs` (contracts/hyprland.md, « Actions envoyées au jeu »)
- [X] T045 [P] [US1] Implémenter la lecture du presse-papiers `wlr-data-control` avec attente d'un changement jusqu'à 500 ms dans `crates/hypr/src/clipboard.rs` (research R4)
- [X] T046 [US1] Implémenter le suivi du curseur (interrogation `j/cursorpos` toutes les 16 ms, active seulement pendant une session rapide non interactive) et le bind temporaire `hold-released` dans `crates/hypr/src/tracker.rs` (research R2)

### Implementation for User Story 1 — fenêtre (app)

- [X] T047 [US1] Implémenter la machine à états `PriceCheckSession` (mode rapide, interactif, fermeture, annulation de la recherche précédente) dans `crates/app/src/session.rs` (data-model.md `PriceCheckSession.mode`, `PriceCheckSession.interactive`, `PriceCheckSession.hold_released`, `PriceCheckSession.origin`, `PriceCheckSession.side`, `PriceCheckSession.area`)
- [X] T048 [US1] Implémenter la surface layer-shell du price check (couche `overlay`, sur l'écran de la fenêtre du jeu et non l'écran actif (spike T009), ancrage selon `side`, décalage du panneau, largeur 28,75 × `fontSize`, `keyboard_interactivity` `none` puis `on_demand`, retour du focus au jeu) dans `crates/app/src/ui/window.rs` (research R5)
- [X] T049 [P] [US1] Porter la barre de titre et la vue d'erreur (`APT:renderer/src/web/ui/AppTitlebar.vue`, `UiErrorBox.vue`, texte brut) dans `crates/app/src/ui/titlebar.rs` et `crates/app/src/ui/error.rs` (FR-014)
- [X] T050 [P] [US1] Porter l'affichage du nom de l'objet et des filtres en lecture (`APT:…/filters/FilterName.vue`, `FiltersBlock.vue`, `FilterModifier.vue`) dans `crates/app/src/ui/filters.rs`
- [X] T051 [P] [US1] Porter la liste des annonces (`APT:…/trade/TradeListing.vue` : prix, devise, ancienneté, total, regroupement) et l'état du limiteur (`RateLimiterState.vue`) dans `crates/app/src/ui/listing.rs`
- [X] T052 [US1] Assembler `CheckedItem` (ordre des blocs de `APT:…/CheckedItem.vue`, recherche initiale automatique selon `smartInitialSearch`) dans `crates/app/src/ui/checked_item.rs`
- [X] T053 [US1] Relier raccourci → copie → presse-papiers → analyse → fenêtre → recherche dans `crates/app/src/main.rs`, avec horodatage du délai raccourci → fenêtre dans les logs (SC-001)
- [X] T054 [US1] Gérer les cas limites de la spec (aucun objet copié, objet non échangeable, site indisponible, aucune annonce) dans `crates/app/src/ui/checked_item.rs` et `crates/app/src/session.rs`

**Checkpoint**: le price check rapide fonctionne seul en jeu (quickstart §3, scénarios 1 à 4 et 9).

---

## Phase 4: User Story 2 - Monnaies et objets empilables (Priority: P1)

**Goal**: les objets échangés en gros passent par l'échange en gros, avec taux, stock et valeur
de la pile.

**Independent Test**: pile d'orbes, `Ctrl + D` : offres triées par taux, stock des vendeurs,
valeur de la pile (quickstart §3, scénario 5).

### Tests for User Story 2 ⚠️

- [X] T055 [P] [US2] Test golden : choix du mode (`tradeMode`) et requête d'échange en gros comparés à l'oracle pour les fixtures empilables dans `crates/poe-trade/tests/oracle_bulk.rs` (fait dans `tests/oracle.rs`, avec la requête de trade : 29 fixtures bulk)

### Implementation for User Story 2

- [X] T056 [US2] Porter `apiToSatisfySearch` et `tradeTag` de `APT:…/trade/common.ts` dans `crates/poe-trade/src/query/mode.rs` (fait dans `query/mod.rs` avec l'US1) (data-model.md `TradeMode`)
- [X] T057 [US2] Porter la requête et la réponse d'échange en gros de `APT:…/trade/pathofexile-bulk.ts` dans `crates/poe-trade/src/query/bulk.rs` (data-model.md `SearchResult`, `BulkOffer`)
- [X] T058 [P] [US2] Porter l'affichage des offres (`APT:…/trade/TradeBulk.vue`) dans `crates/app/src/ui/bulk.rs` (la ligne « market ratio » attend les prix poe.ninja de l'US4)
- [X] T059 [P] [US2] Porter la valeur de la pile (`APT:…/expected-value/StackValue.vue`) dans `crates/app/src/ui/stack_value.rs` (fait dans `ui/price_trend.rs`, au-dessus des résultats qui prennent la hauteur restante ; la ligne « market ratio » est dans `ui/bulk.rs`) (data-model.md `ParsedItem.stack_size`)
- [X] T060 [US2] Brancher le choix Trade/Bulk et les vues correspondantes dans `crates/app/src/ui/checked_item.rs`

**Checkpoint**: US1 et US2 fonctionnent indépendamment.

---

## Phase 5: User Story 3 - Mode verrouillé et ajustement des filtres (Priority: P2)

**Goal**: `Ctrl + Alt + D` ouvre une fenêtre interactive où l'on modifie filtres et presets,
relance la recherche et ouvre la recherche sur le site officiel.

**Independent Test**: rare, `Ctrl + Alt + D`, désactiver une stat, changer un minimum, relancer,
ouvrir le lien (quickstart §3, scénarios 6 et 7).

### Tests for User Story 3 ⚠️

- [X] T061 [P] [US3] Tests : modifier un filtre passe la recherche à l'état `Stale` ; la requête régénérée reflète les filtres modifiés ; le lien vers le site correspond à la requête, dans `crates/poe-trade/tests/edit_filters.rs` (fait dans `crates/app/tests/edit_filters.rs` : l'édition vit dans `crates/app/src/edit.rs`)

### Implementation for User Story 3

- [X] T062 [US3] Ajouter le mode verrouillé (raccourci `hotkeyLocked`, copie `CTRL ALT` + `C`, ouverture interactive, `lockedInitialSearch`) dans `crates/app/src/session.rs` et `crates/hypr/src/binds.rs` (data-model.md `PriceCheckSession.mode`)
- [X] T063 [P] [US3] Porter les contrôles de filtres modifiables (`APT:…/filters/FilterBtnNumeric.vue`, `FilterBtnLogical.vue`, `FilterModifier.vue`, `FilterModifierOptions.vue`, `FilterModifierTiers.vue`, `FilterModifierLinks.vue`, `FilterGroup.vue`, `UnknownModifier.vue`) dans `crates/app/src/ui/filters_edit.rs` (data-model.md `StatFilter.roll`, `StatFilter.option`, `StatFilter.disabled`, `StatFilter.not`) — fait : cases, min/max, boutons d'objet, groupes, stats cachées ; puis options (`FilterModifierOptions`), tiers et `UnknownModifier` ; non portés : le slider de `FilterModifier.vue` et `FilterModifierLinks` (gemmes de mercenaire, affichage seulement)
- [X] T064 [P] [US3] Porter le sélecteur de presets et le filtre en ligne (`APT:…/filters/FiltersBlock.vue`, `trade/OnlineFilter.vue`) dans `crates/app/src/ui/presets.rs`
- [X] T065 [US3] Gérer l'état `Stale` et la relance de la recherche dans `crates/app/src/session.rs` (fait dans `price_check.rs` et `app.rs`, comme `doSearch` d'APT : résultats masqués, bouton Search) (data-model.md `SearchResult`, état `Stale`)
- [X] T066 [P] [US3] Porter les liens vers le site officiel (`APT:…/trade/TradeLinks.vue`), ouverts avec `xdg-open`, dans `crates/app/src/ui/trade_links.rs` (bouton « Trade ↗ » de `checked_item.rs`, liens dans `poe-trade/src/client.rs`) (contracts/external-apis.md)
- [X] T067 [US3] Gérer Échap, `Ctrl + W` et le clic sur le jeu (retour du focus et fermeture) dans `crates/app/src/ui/window.rs` (APT `main/src/windowing/OverlayWindow.ts`)

**Checkpoint**: US1, US2 et US3 fonctionnent indépendamment.

---

## Phase 6: User Story 4 - Contexte de prix et choix de la ligue (Priority: P3)

**Goal**: taux divine/chaos dans le titre, prix et tendance poe.ninja, choix de la ligue persistant.

**Independent Test**: unique courant : prix poe.ninja et taux affichés ; changer de ligue,
redémarrer, la ligue est conservée (quickstart §3, scénario 8).

### Tests for User Story 4 ⚠️

- [X] T068 [P] [US4] Tests de décodage des réponses `/api/leagues` et poe.ninja (fixtures JSON enregistrées) et du calcul du taux divine/chaos dans `crates/poe-trade/tests/prices.rs` (`getDetailsId` comparé à l'oracle dans `tests/oracle.rs`)

### Implementation for User Story 4

- [X] T069 [P] [US4] Porter le chargement des ligues de `APT:renderer/src/web/background/Leagues.ts` dans `crates/poe-trade/src/leagues.rs` (data-model.md `League`)
- [X] T070 [P] [US4] Porter le chargement des prix poe.ninja et `getDetailsId` de `APT:renderer/src/web/background/Prices.ts` et `APT:…/trends/getDetailsId.ts` dans `crates/poe-trade/src/prices.rs` (data-model.md `PriceReference`)
- [X] T071 [US4] Ajouter le taux divine/chaos et son popover (`APT:…/PriceCheckWindow.vue`, `web/ui/ItemQuickPrice.vue`) dans `crates/app/src/ui/titlebar.rs`
- [X] T072 [US4] Porter la vue de tendance (`APT:…/trends/PriceTrend.vue`) dans `crates/app/src/ui/price_trend.rs` (flèche et variation ; la petite courbe n'est pas dessinée)
- [X] T073 [US4] Ajouter la sélection de la ligue au clic sur le titre et sa sauvegarde dans `Config.leagueId` dans `crates/app/src/ui/league_select.rs` et `crates/app/src/config.rs` (liste sous la barre de titre dans `ui/titlebar.rs` ; APT ouvre ses réglages) (data-model.md `League`, contracts/config.md `leagueId`)

**Checkpoint**: toutes les user stories fonctionnent indépendamment.

---

## Phase 7: Polish & Cross-Cutting Concerns

- [X] T074 Vérifier les budgets du principe VI avec `tools/measure.sh` (RSS < 50 Mo et CPU 0 % au repos, fenêtre < 100 ms, démarrage < 500 ms) et consigner les mesures dans `specs/001-price-check/quickstart.md`
- [X] T075 [P] Écrire `README.md` (installation, lancement automatique avec Hyprland via `exec-once`, raccourcis, différences avec APT)
- [X] T076 [P] Supprimer le dossier `spikes/` une fois ses conclusions reportées dans `research.md`
- [ ] T077 Comparer visuellement la fenêtre avec celle d'APT sur les mêmes objets et corriger les écarts dans `crates/app/src/ui/`
- [ ] T078 Dérouler entièrement `specs/001-price-check/quickstart.md` en jeu, y compris une session d'une heure (SC-004)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)** : aucune dépendance.
- **Foundational (Phase 2)** : après Setup ; bloque toutes les stories. Les spikes T007 à T009
  passent en premier : leurs conclusions peuvent changer T042, T044 à T048. (Fait : T008 et T009 ont validé l'approche ; T042, T044 et T048 sont mis à jour en conséquence.)
- **User Stories (Phase 3 à 6)** : après Foundational, dans l'ordre de priorité.
- **Polish (Phase 7)** : après les stories voulues.

### User Story Dependencies

- **US1 (P1)** : dépend seulement de Foundational. MVP.
- **US2 (P1)** : réutilise la fenêtre et la chaîne raccourci → recherche de US1 (T047 à T053),
  mais se teste seule sur des objets empilables.
- **US3 (P2)** : réutilise la fenêtre de US1 ; indépendante de US2.
- **US4 (P3)** : réutilise la barre de titre (T049) et la config (T019) ; indépendante de US2 et US3.

### Within Each User Story

- Tests d'abord, qui doivent échouer.
- `poe-parser` → `poe-trade` → `hypr` → `app`.
- Story terminée et vérifiée en jeu avant la suivante (constitution, workflow).

### Parallel Opportunities

- Setup : T003 à T006.
- Foundational : T008/T009 en parallèle de T007 ; T013, T015, T016, T020, T022, T023.
- US1 : tests T024 à T027 ; portage du parser T028 à T031 ; T044 et T045 ; vues T049 à T051.
- US2 : T058 et T059. US3 : T063, T064, T066. US4 : T069 et T070.

---

## Parallel Example: User Story 1

```bash
# Tests d'abord :
Task: "Test golden de l'analyse dans crates/poe-parser/tests/oracle.rs"
Task: "Test golden des filtres et requêtes dans crates/poe-trade/tests/oracle.rs"
Task: "Tests du limiteur de débit dans crates/poe-trade/tests/rate_limit.rs"
Task: "Tests de la machine à états dans crates/app/tests/session.rs"

# Portage du parser en parallèle :
Task: "Types ParsedItem dans crates/poe-parser/src/item.rs"
Task: "stat-translations dans crates/poe-parser/src/stat_translations.rs"
Task: "modifiers dans crates/poe-parser/src/modifiers.rs"
Task: "magic-name et calc-q20 dans crates/poe-parser/src/"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1 : Setup.
2. Phase 2 : spikes d'abord, puis le reste des fondations.
3. Phase 3 : US1.
4. **STOP and VALIDATE** : quickstart §3, scénarios 1 à 4 et 9, et budgets du principe VI.
5. PR fusionnée après vérification en jeu.

### Incremental Delivery

1. Setup + Foundational → fondations prêtes.
2. US1 → vérification en jeu → MVP.
3. US2 (monnaies) → vérification en jeu.
4. US3 (mode verrouillé) → vérification en jeu.
5. US4 (contexte de prix) → vérification en jeu.

Chaque incrément est une PR séparée au titre Conventional Commits (`feat(price-check): …`).

---

## Notes

- [P] = fichiers différents, pas de dépendance en cours.
- Chaque module porté cite son fichier APT ; toute divergence est notée dans `plan.md`.
- Commit après chaque tâche ou groupe logique, au format Conventional Commits.
- `cargo fmt`, `cargo clippy` et `cargo test` doivent passer avant chaque commit.
