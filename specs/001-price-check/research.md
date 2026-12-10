# Research: Price check

Phase 0 de `/speckit-plan`. Chaque décision résout une inconnue du contexte technique du plan.
Les points marqués **Spike** doivent être validés en jeu avant d'écrire le reste du code
(première phase de `tasks.md`), car ils conditionnent l'architecture.

## R1. Raccourcis globaux sous Hyprland

**Decision** : l'application s'enregistre comme fournisseur de raccourcis globaux via le protocole
Wayland `hyprland-global-shortcuts-v1` (ids `rust-poe-trade:price-check` et
`rust-poe-trade:price-check-locked`). Quand le jeu prend le focus, elle ajoute les binds Hyprland
correspondants à l'exécution (`hyprctl eval 'hl.bind("CTRL + D", hl.dsp.global(...))'`) ; quand
il le perd, elle les retire (`hl.unbind`). La touche est consommée par le bind, comme avec
`globalShortcut` d'Electron dans APT.

**Rationale** :
- Pas besoin d'être dans le groupe `input` (non membre aujourd'hui) ni de lire `/dev/input`, ce
  qui donnerait à l'application un accès complet au clavier.
- Ajouter et retirer les binds au gré du focus reproduit exactement APT, qui enregistre ses
  raccourcis seulement quand le jeu est actif (FR-016), et évite de voler `Ctrl + D` aux autres
  applications (marque-page du navigateur, etc.).
- Événementiel : aucun coût au repos.

**Alternatives considered** :
- `evdev` + groupe `input` (équivalent de `uiohook` d'APT) : fidèle mais demande des droits de
  keylogger à l'utilisateur ; rejeté pour la sécurité.
- Portail `org.freedesktop.portal.GlobalShortcuts` (D-Bus via xdg-desktop-portal-hyprland) : même
  mécanisme sous-jacent, avec une session D-Bus et une dépendance en plus. Gardé en secours si le
  protocole Wayland direct pose problème.
- Binds statiques dans la config Hyprland de l'utilisateur : simple, mais les touches seraient
  volées hors du jeu.

## R2. Suivi de Ctrl et de la souris en mode rapide

**Decision** :
- **Ctrl** : à l'ouverture d'un price check rapide, Ctrl est forcément enfoncé (il fait partie du
  raccourci). L'application ajoute alors un bind temporaire, non consommant, sur le relâchement de
  `Control_L`/`Control_R` (`{ release = true, non_consuming = true }`) vers un raccourci global
  `rust-poe-trade:hold-released`, et le retire à la fermeture.
- **Souris** : tant que la fenêtre rapide est ouverte et non interactive, l'application lit la
  position du curseur via le socket IPC Hyprland (`j/cursorpos`) toutes les 16 ms. Elle applique
  la règle d'APT (`WidgetAreaTracker.ts`) : Ctrl relâché et distance > 2,5 × taille de police →
  fermeture ; curseur dans la zone de la fenêtre avec Ctrl tenu → fenêtre interactive.
- **Clic dans la fenêtre** : reçu directement par la surface layer-shell (`wl_pointer`), qui
  passe alors en interactif.

**Rationale** : sans `evdev`, Wayland ne donne la position du curseur hors de nos surfaces que via
le compositeur. L'interrogation ne dure que pendant les quelques secondes d'ouverture de la
fenêtre rapide, ce que le principe VI autorise (« pas de polling quand rien n'est affiché »).

**Alternatives considered** : surface transparente plein écran pour capter la souris (volerait
les clics du jeu) ; `evdev` (rejeté en R1).

**Spike** : vérifier la latence de `cursorpos` (cible < 2 ms par appel) et que le bind de
relâchement de Ctrl ne perturbe pas le jeu.

## R3. Copie du texte de l'objet

**Decision** : envoyer `C` au jeu avec le dispatcher Hyprland `send_shortcut`
(`hl.dsp.send_shortcut`, modificateurs `CTRL` ou `CTRL ALT`, cible `class:steam_app_238960`)
pendant que le joueur tient encore Ctrl, comme `pressKeysToCopyItemText` d'APT. Depuis la 3.29,
toute copie donne la description avancée des mods. Secours : clavier virtuel `uinput`
(accessible sans droits supplémentaires : ACL `user:djaiss:rw` sur `/dev/uinput`).

**Rationale** : une seule action par appui de touche (règles de GGG), pas de dépendance externe.

**Alternatives considered** : `wtype` (protocole virtual-keyboard ; processus externe, plus lent,
et ne cible pas une fenêtre précise) ; `ydotool` (non installé, démon root).

**Spike** : vérifier que PoE sous Proton/XWayland reçoit bien `Ctrl + C` envoyé par
`send_shortcut` et que le texte arrive dans le presse-papiers Wayland.

## R4. Presse-papiers

**Decision** : lire le presse-papiers Wayland via le protocole `wlr-data-control` (crate
`wl-clipboard-rs`), en attendant un changement de contenu jusqu'à 500 ms après la copie, comme
`HostClipboard` d'APT. Pas de restauration de l'ancien contenu (option désactivée chez
l'utilisateur, FR et spec).

**Alternatives considered** : lancer `wl-paste` (processus externe à chaque price check,
quelques ms de plus).

## R5. Overlay et fenêtre de price check

**Decision** : une surface `wlr-layer-shell` sur la couche `overlay`, sur l'écran du jeu, ancrée
en haut, à gauche ou à droite selon la position de l'objet, décalée de la largeur du panneau du
jeu (`hauteur × 986 / 1600`, comme `OverlayWindow.vue`). `keyboard_interactivity` vaut `none` en
mode rapide, puis `on_demand` quand la fenêtre devient interactive ou en mode verrouillé. Retour au
jeu : `hl.dsp.focus` sur la fenêtre du jeu, puis la surface est détruite (`hide-on-blur` d'APT).
Échap et `Ctrl + W` ramènent au jeu, comme `OverlayWindow.ts`.

**Rationale** : la couche `overlay` passe au-dessus des fenêtres plein écran sous Hyprland ;
une surface layer-shell n'apparaît pas dans la liste des fenêtres et ne déclenche pas de
réorganisation du tiling.

**Spike** : vérifier l'affichage au-dessus de PoE en plein écran et en fenêtré sans bordure.

## R6. Framework d'interface

**Decision** : `iced` avec le moteur de rendu logiciel (feature `vello-cpu` dans iced 0.15 ; ou
`tiny-skia` selon la version retenue), sans `wgpu`, et l'intégration layer-shell
`iced_layershell`. Rendu uniquement sur événement (modèle Elm d'iced, aucune boucle quand rien ne
change). Styles reproduisant la palette Tailwind d'APT (`gray-800`, `gray-900`…) et sa police.

**Rationale** :
- Rendu logiciel : évite de charger les pilotes GPU (Mesa/Vulkan), qui coûtent à eux seuls
  plusieurs dizaines de Mo de RSS ; une fenêtre de 460 px de large se dessine sans difficulté sur
  le CPU.
- Widgets prêts (listes défilantes, champs numériques, cases, popovers) pour reproduire les
  filtres d'APT sans tout écrire à la main.

**Alternatives considered** :
- GTK4 + `gtk4-layer-shell` : mature, mais 60 à 90 Mo de RSS typiques ; rejeté (principe VI).
- `egui` : mode immédiat, redessine souvent, layer-shell peu mûr.
- Slint : rendu logiciel léger, mais pas de layer-shell sans backend maison.
- `smithay-client-toolkit` + `tiny-skia` + `cosmic-text` sans framework : empreinte minimale,
  mais tous les widgets à écrire. Gardé comme **plan B** si le spike mémoire échoue.

**Spike** : mesurer la RSS d'une fenêtre iced layer-shell affichant une liste de 20 annonces ;
budget < 50 Mo au repos et < 80 Mo fenêtre ouverte. Fixer les versions d'`iced` et
d'`iced_layershell` compatibles à ce moment-là.

## R7. Détection du jeu

**Decision** : écouter le socket d'événements Hyprland (`.socket2.sock`, événement
`activewindowv2`) ; le jeu est reconnu par sa classe `steam_app_238960` (configurable). La
géométrie (écran, taille) vient de `j/clients` et `j/monitors` au moment du price check.
Accès direct aux sockets Unix, sans lancer `hyprctl` (pas de processus externe).

**Alternatives considered** : crate `hyprland` (hyprland-rs) : pratique, mais tire `tokio` ;
le protocole IPC est simple (texte/JSON sur socket Unix), un petit module maison suffit.

## R8. Réseau et concurrence

**Decision** : `ureq` (client HTTP bloquant, `rustls`) appelé depuis les tâches d'iced, sur son
exécuteur `thread-pool` par défaut. Pas de `tokio`. Limiteur de débit porté de `RateLimiter.ts` :
lecture des en-têtes `X-Rate-Limit-*` et `Retry-After`, file d'attente des requêtes, état affiché
dans la fenêtre. `User-Agent` générique identifiant l'outil, sans données personnelles.

**Rationale** : quelques requêtes par price check ; un runtime async multi-threads n'apporte rien
(principe VI).

## R9. Données du jeu

**Decision** (révisée pendant l'implémentation) : reprendre `renderer/public/data/en/{items,stats}.ndjson`
et `client_strings.js` d'APT (avec mention d'origine et de licence MIT, `crates/poe-data/data/NOTICE.md`)
et reproduire exactement la méthode d'APT : le texte NDJSON est embarqué dans le binaire
(`include_str!`), et `build.rs` construit à la compilation les index fnv1a-32 (hash, position) de
`make-index-files.mjs`. Une recherche fait une recherche dichotomique dans l'index, puis analyse
une seule ligne JSON. `client_strings.js` est converti en structure Rust par `build.rs`.

**Rationale** : identique à APT (mêmes index, même détection de collision), sans dépendance de
plus ; les pages du binaire ne sont chargées en mémoire que quand elles sont lues, et seules les
lignes consultées sont analysées.

**Alternatives considered** : `rkyv` (prévu initialement : plus de code pour un gain nul, la
recherche par ligne étant déjà sans copie du texte) ; parser tout le NDJSON au démarrage
(15 à 25 Mo de tas) ; SQLite (dépendance lourde pour des lectures seules).

## R10. Configuration

**Decision** : configuration dans `~/.config/rust-poe-trade/config.json`, sous-ensemble du schéma
d'APT (mêmes noms de champs : `leagueId`, `realm`, `language`, `overlayKey`, `fontSize`, widget
`price-check` avec `hotkey`, `hotkeyHold`, `hotkeyLocked`, `smartInitialSearch`,
`lockedInitialSearch`, `searchStatRange`, `collapseListings`…). Au premier lancement, si le
fichier n'existe pas, import depuis `~/.config/awakened-poe-trade/apt-data/config.json`.
Les champs inconnus sont conservés tels quels pour rester compatible.

## R11. Tests contre APT (principe V)

**Decision** :
- Fixtures : textes d'objets réels copiés en jeu, stockés dans `tests/fixtures/items/*.txt`
  (au moins 100, toutes catégories, SC-002).
- Oracle : un script Node (`tools/apt-oracle/`) importe le parser, la création des filtres et la
  construction des requêtes d'APT depuis sa copie locale, et écrit le résultat attendu en JSON
  (`tests/fixtures/expected/*.json`). Les tests Rust comparent leur sortie à ces fichiers.
- Benchmarks `criterion` pour l'analyse et la création des filtres.
- Mesure de la RSS au repos et fenêtre ouverte par un script (`/proc/<pid>/status`).

**Rationale** : APT n'a pas de tests ; son code est l'oracle le plus fiable pour SC-002 et
SC-003.

## R12. Toolchain

**Decision** : Rust stable récent (≥ 1.93, exigé par iced 0.15), édition 2024, installé via
`mise` comme les autres outils de la machine (Rust n'est pas encore installé). Profil release :
`lto = "fat"`, `codegen-units = 1`, `opt-level = 3`, `panic = "abort"`, `strip = true`.

## Résultats des spikes (2026-12-10)

Le code des spikes (`spikes/shortcut-copy`, `spikes/ui-memory`) a été supprimé une fois ces
conclusions reportées ; il reste dans l'historique git. La copie en jeu et l'affichage au-dessus
de PoE ont été validés ensuite par l'application elle-même (US1).

Machine : Hyprland 0.56.2 (configuration Lua), écran DP-1 de 1440 px de haut, Rust 1.100.1.

### T007 — mémoire d'iced (R6) : ✅ validé

- `iced` 0.14 (`default-features = false`, features `tiny-skia`, `wayland`, `thread-pool`,
  `crisp`) + `iced_layershell` 0.19.1 (`default-features = false`).
- `iced_layershell` 0.19.1 ne compile pas avec `winit-core` 0.31.0-beta.5 (`iced_exdevtools` :
  match non exhaustif) : épingler `winit-common` et `winit-core` en `0.31.0-beta.2` dans
  `Cargo.lock` (`cargo update -p winit-common --precise 0.31.0-beta.2`, puis idem pour
  `winit-core`).
- Fenêtre 460 × 1440 sur la couche `overlay` avec 20 lignes, build release : **RSS 24,9 Mo**
  (anonyme 4,7 Mo, fichiers 7,3 Mo, mémoire partagée 12,9 Mo = tampon de la surface partagé avec
  le compositeur), **0 tick CPU** sur 5 s sans événement. Binaire de 4,3 Mo.
- Plan B (sans framework) inutile.

### T008 — raccourcis globaux (R1) : ✅ validé hors jeu, copie à valider en jeu

- La crate `wayland-protocols-hyprland` est sous LGPL-3.0 : on embarque plutôt le XML du
  protocole (`hyprland-global-shortcuts-v1.xml`, BSD-3, hyprland-protocols) et on génère les
  liaisons avec `wayland-scanner`.
- Enregistrement de `rust-poe-trade-spike:*` visible dans `hyprctl globalshortcuts` ; un
  `hl.dsp.global(...)` envoyé par IPC arrive comme événement `pressed`.
- Binds dynamiques par le socket IPC brut : `eval hl.bind("CTRL + ALT + SHIFT + F12",
  hl.dsp.global("…"))` apparaît dans `j/binds` (dispatcher `__lua`, modmask 13) ;
  `eval hl.unbind("…")` le retire. Le bind de relâchement `Control_L` avec
  `{ release = true, non_consuming = true }` est accepté avec les bons drapeaux.
- **À prendre en compte** : les binds ajoutés à l'exécution disparaissent au rechargement de la
  config Hyprland ; l'application doit les rajouter sur l'événement `configreloaded` de
  `.socket2.sock`.
- Dispatcher de copie : `hl.dsp.send_shortcut({ mods = "CTRL", key = "C", window =
  "class:steam_app_238960" })` (nom Lua `send_shortcut`, et non `sendshortcut`).
- Reste à valider en jeu : réception de `Ctrl + C` par PoE sous Proton et contenu du
  presse-papiers (`spikes/shortcut-copy`).

### T009 — curseur et overlay (R2, R5) : ✅ latence validée, plein écran à valider en jeu

- `j/cursorpos` sur le socket brut : **0,014 ms** par appel (500 appels). Une interrogation
  toutes les 16 ms pendant la fenêtre rapide est négligeable.
- La surface layer-shell est bien sur la couche `overlay` (niveau 3). Reste à vérifier son
  affichage au-dessus de PoE en plein écran (`spikes/ui-memory`).

### Squelette de l'application (T021) : mesure au repos

`iced_layershell` en mode `daemon` (`StartMode::Background`, aucune surface au repos), écoute des
événements Hyprland et des signaux sur deux threads : **RSS 7,0 Mo** (anonyme 1,5 Mo), **0 ms de
CPU** sur 5 s (`tools/measure.sh`). Binaire release de 5,1 Mo.

### Oracle APT (T012)

`tools/apt-oracle/generate.mjs` assemble avec esbuild le code d'APT (parser, `createPresets`,
`apiToSatisfySearch`, `createTradeRequest` des API trade et bulk) en remplaçant seulement
`IPC.ts`, `Config.ts` et `Leagues.ts` par des bouchons (`tools/apt-oracle/stubs/`). Les fichiers de
données sont lus dans la copie d'APT et ses index binaires sont recalculés en mémoire, sans rien
écrire dans la copie. Sortie déterministe (deux exécutions identiques). Constat : APT ignore les
sections de modificateurs qui ne sont pas au format avancé ; `Ctrl + C` produit ce format depuis
PoE 3.29, ce qui confirme le choix de `send_shortcut` `CTRL + C`.

### Copie en jeu (T008) : validée

PoE (Proton, `steam_app_238960`) en jeu, `spikes/shortcut-copy` : `Ctrl + D` arrive par
`hyprland_global_shortcuts_manager_v1` (événements `Pressed`/`Released`), `send_shortcut`
`CTRL + C` répond en 0,2 ms et le presse-papiers contient le texte de l'objet **13 à 25 ms** après
l'appui, au format avancé (`{ Prefix Modifier … }`). Testé sur cartes rares, cartes Blight
corrompues et joyaux. Le repli `uinput` n'est pas nécessaire. Le bind temporaire est bien retiré
par `hl.unbind`.

Constat annexe : un terminal hors session (tmux…) n'a pas `HYPRLAND_INSTANCE_SIGNATURE` ;
`Hyprland::from_env` cherche alors l'instance qui répond dans `$XDG_RUNTIME_DIR/hypr`.

### Overlay au-dessus de PoE en plein écran (T009) : validé

PoE en plein écran (`fullscreen: 2`) sur HDMI-A-1, terminal sur DP-1 : la surface layer-shell de
`spikes/ui-memory` (couche `overlay`, 460 px ancrée à droite) s'affiche par-dessus le jeu. Sans
écran précisé, elle s'ouvre sur l'écran actif (celui du terminal) : la fenêtre de price check doit
toujours viser l'écran du jeu (`StartMode::TargetScreen` / `OutputOption::OutputName` avec le nom
du moniteur de la fenêtre PoE). Latence de `j/cursorpos` : 0,014 ms ; bind de relâchement de
`Control_L` vérifié (voir plus haut).

### Price check rapide en jeu (US1) : validé (2026-12-10)

- Le bind de relâchement doit porter le modificateur : `hl.bind("CTRL + Control_L", …, { release
  = true, non_consuming = true })` (modmask 4). Sur `Control_L` seul, il ne se déclenche pas,
  car CTRL est encore actif au relâchement de sa touche.
- Ce bind existe tant que le jeu a le focus : l'ajouter à l'ouverture de la fenêtre manquait les
  relâchements rapides de Ctrl. Un relâchement arrivé avant l'ouverture compte.
- Comme APT, entrer dans la fenêtre avec Ctrl tenu la rend interactive sans arrêter le suivi :
  en sortir rend le focus au jeu. Un clic dans la fenêtre arrête le suivi.
- Le site de trade omet `lastCharacterName` pour certains comptes : le décodage des annonces
  accepte les champs manquants.
- `RPT_DEBUG_ITEM=<fichier>` ouvre la fenêtre avec ce texte d'objet, sans le jeu (capture avec
  `grim -o <écran>`).
