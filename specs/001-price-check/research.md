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

**Decision** : envoyer `C` au jeu avec le dispatcher Hyprland `sendshortcut`
(`hl.dsp.sendshortcut`, modificateurs `CTRL` ou `CTRL ALT`, cible `class:steam_app_238960`)
pendant que le joueur tient encore Ctrl, comme `pressKeysToCopyItemText` d'APT. Depuis la 3.29,
toute copie donne la description avancée des mods. Secours : clavier virtuel `uinput`
(accessible sans droits supplémentaires : ACL `user:djaiss:rw` sur `/dev/uinput`).

**Rationale** : une seule action par appui de touche (règles de GGG), pas de dépendance externe.

**Alternatives considered** : `wtype` (protocole virtual-keyboard ; processus externe, plus lent,
et ne cible pas une fenêtre précise) ; `ydotool` (non installé, démon root).

**Spike** : vérifier que PoE sous Proton/XWayland reçoit bien `Ctrl + C` envoyé par
`sendshortcut` et que le texte arrive dans le presse-papiers Wayland.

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

**Decision** : reprendre `renderer/public/data/en/{items,stats}.ndjson` et `client_strings.js`
d'APT (avec mention d'origine et de licence MIT). Un `build.rs` les convertit à la compilation en
index binaires compacts (`rkyv`, accès sans copie) embarqués dans l'exécutable. Les pages ne sont
chargées en mémoire que quand elles sont lues.

**Rationale** : charger les 4 Mo de NDJSON dans des `HashMap` coûterait 15 à 25 Mo de tas et du
temps au démarrage ; l'accès sans copie garde le démarrage < 500 ms et la RSS basse.

**Alternatives considered** : parser le NDJSON au démarrage (simple, mais RAM et temps) ;
SQLite (dépendance lourde pour des lectures seules).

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
