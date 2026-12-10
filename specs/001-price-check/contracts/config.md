# Contract: fichier de configuration

**Chemin** : `$XDG_CONFIG_HOME/rust-poe-trade/config.json` (par défaut
`~/.config/rust-poe-trade/config.json`).

**Compatibilité** : même schéma JSON que `~/.config/awakened-poe-trade/apt-data/config.json`
(APT, `renderer/src/web/Config.ts`). Les champs inconnus de rust-poe-trade sont lus, conservés
et réécrits tels quels.

## Import

Au premier lancement, si le fichier n'existe pas et que celui d'APT existe, il est copié puis
complété avec les valeurs par défaut manquantes. Aucun import ensuite : les deux fichiers vivent
séparément.

## Champs utilisés par cette fonctionnalité

| Champ | Type | Défaut (APT) |
|---|---|---|
| `leagueId` | `string \| null` | `null` (choix à faire) |
| `realm` | `"pc-ggg"` | `"pc-ggg"` |
| `language` | `"en"` | `"en"` |
| `fontSize` | `number` | `16` |
| `overlayKey` | `string` | `"Shift + Space"` (réservé, non utilisé ici) |
| `widgets[wmType="price-check"].hotkey` | `string \| null` | `"D"` |
| `widgets[…].hotkeyHold` | `"Ctrl" \| "Alt"` | `"Ctrl"` |
| `widgets[…].hotkeyLocked` | `string \| null` | `"Ctrl + Alt + D"` |
| `widgets[…].smartInitialSearch` | `boolean` | `true` |
| `widgets[…].lockedInitialSearch` | `boolean` | `true` |
| `widgets[…].searchStatRange` | `number` | `10` |
| `widgets[…].collapseListings` | `"app" \| "api"` | `"api"` |
| `widgets[…].activateStockFilter` | `boolean` | `false` |
| `widgets[…].apiLatencySeconds` | `number` | `2` |
| `widgets[…].showCursor` | `boolean` | `true` |
| `widgets[…].defaultCurrency` | `string \| null` | `null` |

Champ propre à rust-poe-trade (ignoré par APT) :

| Champ | Type | Défaut |
|---|---|---|
| `rustPoeTrade.gameWindowClass` | `string` | `"steam_app_238960"` |

## Format des raccourcis

Chaîne APT : modificateurs dans l'ordre `Ctrl`, `Shift`, `Alt`, séparés par ` + `, puis la
touche (`"Ctrl + Alt + D"`). Le raccourci rapide est `hotkeyHold + " + " + hotkey`. Conversion
vers Hyprland : `Ctrl` → `CTRL`, `Shift` → `SHIFT`, `Alt` → `ALT`, touche en majuscule.
