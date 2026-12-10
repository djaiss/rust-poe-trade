# Contract: intégration Hyprland

Ce que l'application attend du compositeur et ce qu'elle y modifie. Voir research R1 à R5 et R7.

## Sockets utilisés

| Socket | Usage |
|---|---|
| `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket.sock` | requêtes : `j/clients`, `j/monitors`, `j/cursorpos`, `eval …`, `dispatch …` |
| `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket2.sock` | événements : `activewindowv2`, `closewindow` |

Si `HYPRLAND_INSTANCE_SIGNATURE` est absent, l'application s'arrête avec un message clair.

## Protocoles Wayland requis

- `zwlr_layer_shell_v1` : fenêtre de price check (couche `overlay`).
- `hyprland_global_shortcuts_manager_v1` : réception des raccourcis.
- `zwlr_data_control_manager_v1` : lecture du presse-papiers.

## Raccourcis globaux enregistrés

| App id : shortcut id | Déclencheur | Bind Hyprland ajouté |
|---|---|---|
| `rust-poe-trade:price-check` | price check rapide | `hl.bind("CTRL + D", hl.dsp.global("rust-poe-trade:price-check"))` |
| `rust-poe-trade:price-check-locked` | price check verrouillé | `hl.bind("CTRL + ALT + D", hl.dsp.global("rust-poe-trade:price-check-locked"))` |
| `rust-poe-trade:hold-released` | Ctrl relâché | `hl.bind("CTRL + Control_L", hl.dsp.global("rust-poe-trade:hold-released"), { release = true, non_consuming = true })` (et `Control_R`) : le modificateur est encore actif au relâchement de sa touche |

Touches dérivées de la configuration (`contracts/config.md`).

## Cycle de vie des binds

- `activewindowv2` vers la fenêtre du jeu → ajout des binds de price check.
- `activewindowv2` vers une autre fenêtre que le jeu ou l'overlay → retrait des binds
  (`hl.unbind`).
- Bind `hold-released` : présent tant que le jeu a le focus, comme les binds de price check
  (non consommant : le jeu reçoit toujours la touche). L'ajouter à l'ouverture de la fenêtre
  manquait les relâchements rapides de Ctrl ; un relâchement arrivé avant l'ouverture compte.
- À l'arrêt de l'application (y compris sur `SIGINT`/`SIGTERM`), tous les binds ajoutés sont
  retirés. Les binds de l'utilisateur ne sont jamais modifiés ; en cas de conflit avec un bind
  existant, l'application l'affiche et n'ajoute pas le sien.

## Actions envoyées au jeu

| Action | Commande |
|---|---|
| copie de l'objet | `hl.dsp.send_shortcut` modificateurs `CTRL` (ou `CTRL ALT` en mode verrouillé), touche `C`, cible `class:<gameWindowClass>` |
| retour au jeu | `hl.dsp.focus` sur la fenêtre du jeu |

Une seule action envoyée au jeu par appui de touche (constitution, règles de GGG).
