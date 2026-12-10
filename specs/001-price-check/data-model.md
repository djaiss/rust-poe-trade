# Data Model: Price check

Les structures reprennent celles d'APT, avec les mêmes noms de champs (en `snake_case` côté
Rust) pour faciliter la comparaison avec l'oracle (research R11). La source exacte de chaque
champ fait foi dans APT ; ce document liste ce qui est porté dans cette fonctionnalité.

## ParsedItem (objet analysé)

Référence : `renderer/src/parser/ParsedItem.ts`, `Parser.ts`.

| Champ | Type | Notes |
|---|---|---|
| `rarity` | `Normal \| Magic \| Rare \| Unique \| Gem \| Currency \| DivinationCard \| …` | `ItemRarity` |
| `category` | `ItemCategory` | déduite de la base (`items.ndjson`) |
| `info` | référence vers l'entrée de base (`items.ndjson`) | nom, base, ref pour poe.ninja |
| `item_level` | `Option<u8>` | |
| `quality` | `Option<i16>` | |
| `sockets` | `Option<{ linked: Option<u8>, white: u8 }>` | |
| `stack_size` | `Option<{ value: u32, max: u32 }>` | US2 |
| `gem_level`, `vaal_gem`, `imbued_gem` | | gemmes |
| `map_tier`, `area_level`, `map_*` | | cartes |
| `armour_*`, `weapon_*`, `base_percentile` | | propriétés calculées (q20) |
| `is_unidentified`, `is_corrupted { twice }`, `is_mirrored`, `is_unmodifiable`, `is_split` | | |
| `influences` | `Vec<ItemInfluence>` | |
| `new_mods` / `stats_by_type` | `Vec<ParsedModifier>` / `Vec<StatCalculated>` | implicites, explicites, craftés, fracturés, enchantements |
| `raw_text` | `String` | affiché en cas d'erreur (FR-014) |

**Validation** : une erreur d'analyse donne `ParseError { name, message, raw_text }`, avec les
mêmes codes qu'APT (`item.unknown`, `item.parse_error`…). Les objets Sentinel non uniques sont
refusés (`PriceCheckWindow.vue`).

## ItemFilters (filtres d'objet)

Référence : `web/price-check/filters/interfaces.ts`, `create-item-filters.ts`.

Champs portés : `search_exact`, `search_relaxed`, `rarity`, `linked_sockets`, `white_sockets`,
`corrupted`, `fractured`, `mirrored`, `split`, `item_level`, `stack_size`, `gem_level`,
`quality`, `map_tier`, `area_level`, `influences`, `trade` (ligue, en ligne, devise,
`collapse_listings`). Chaque filtre numérique : `{ value, max?, disabled }`.

## StatFilter (filtre de stat)

Référence : `interfaces.ts`, `create-stat-filters.ts`, `pseudo/`.

| Champ | Type | Notes |
|---|---|---|
| `trade_id` | `Vec<String>` | id(s) de stat du site de trade |
| `stat_ref`, `text` | `String` | |
| `tag` | `FilterTag` | implicit, explicit, crafted, fractured, enchant, pseudo… |
| `roll` | `Option<{ value, min, max, default, bounds, dp, is_negated, trade_invert }>` | `min`/`max` modifiables ; valeurs par défaut = valeur ± `searchStatRange` % |
| `option` | `Option<{ value }>` | stats à option |
| `disabled` | `bool` | |
| `not` | `bool` | |

Regroupement : `FilterOrGroup` (stats seules ou groupes logiques), comme APT.

## FilterPreset

Référence : `create-presets.ts`. `{ id, filters: Vec<StatFilter> }` ; preset actif choisi selon
les règles d'APT (`filters.preset_pseudo`, `filters.preset_bulk`…).

## TradeMode

`Trade | Bulk`, déterminé par `apiToSatisfySearch` (`trade/common.ts`) ; recalculé à chaque
changement de filtre (FR-008).

## SearchResult

- **Trade** (`pathofexile-trade.ts`) : `{ query_id, total, listings: Vec<Listing> }`, `Listing =
  { price: { amount, currency }, listed_at, account?, item_level?, stats? }`, regroupées par prix
  et ancienneté selon `collapseListings`.
- **Bulk** (`pathofexile-bulk.ts`) : `{ query_id, total, offers: Vec<BulkOffer> }`, `BulkOffer =
  { exchange: { currency, amount }, item: { amount, stock }, listed_at }`.

État : `Idle → Searching → Done | Error(RateLimited { retry_after } | Network | Api(message))`.
Une recherche est marquée `Stale` quand un filtre change après coup (US3, scénario 2). Une
nouvelle recherche annule la précédente (edge case « deux price checks coup sur coup »).

## RateLimiterState

Référence : `trade/RateLimiter.ts`. Par point d'accès (`search`, `fetch`, `exchange`) : règles
`{ max_hits, period_s, restricted_s }` lues dans `X-Rate-Limit-*`, historique des requêtes, et
attente imposée (`Retry-After`). Exposé à l'UI pour afficher l'attente (FR-011).

## League

`{ id, realm }`. Liste issue de `/api/leagues` ; choix persisté dans `Config.league_id`
(FR-012).

## PriceReference (poe.ninja)

Référence : `web/background/Prices.ts`. `{ chaos_value, graph: Vec<f32>, details_id }` par objet,
plus le taux divine/chaos. Chargé en arrière-plan, rafraîchi comme dans APT (US4).

## PriceCheckSession (état de la fenêtre)

| Champ | Notes |
|---|---|
| `mode` | `Quick \| Locked` |
| `interactive` | `bool` : `false` en rapide jusqu'à l'entrée de la souris avec Ctrl ou un clic |
| `hold_released` | `bool` : Ctrl relâché depuis l'ouverture (research R2) |
| `origin` | position du curseur à l'appui, coordonnées globales |
| `side` | `Stash \| Inventory` : côté de l'objet, détermine l'ancrage |
| `area` | rectangle de la fenêtre, coordonnées globales |
| `item` | `Result<ParsedItem, ParseError>` |
| `filters`, `stats`, `presets`, `trade_mode`, `result` | voir plus haut |

Transitions :

```text
Closed --Ctrl+D--> Quick(non interactive)
Closed --Ctrl+Alt+D--> Locked(interactive)
Quick --curseur dans la zone && Ctrl tenu | clic dans la fenêtre--> Quick(interactive)
Quick(non interactive) --Ctrl relâché && distance > seuil--> Closed
Quick(interactive) --curseur hors de la zone--> Closed (focus rendu au jeu)
Locked | Quick(interactive) --Échap | Ctrl+W | clic sur le jeu--> Closed (focus rendu au jeu)
* --jeu perd le focus pour une autre application--> Closed
```

## Config

Voir `contracts/config.md`.
