# Contract: services externes

Les requêtes reproduisent celles d'APT octet pour octet quand c'est possible (SC-003). Le corps
exact des requêtes est défini par le code d'APT cité ; les tests comparent la requête générée à
celle de l'oracle (research R11).

| Usage | Méthode et URL | Référence APT |
|---|---|---|
| Ligues | `GET https://www.pathofexile.com/api/leagues?type=main&realm=pc` | `web/background/Leagues.ts` |
| Recherche classique | `POST https://www.pathofexile.com/api/trade/search/{league}` | `trade/pathofexile-trade.ts` (`requestTradeResultList`) |
| Détail des annonces | `GET https://www.pathofexile.com/api/trade/fetch/{ids}?query={queryId}` (10 ids max par appel) | `trade/pathofexile-trade.ts` (`requestResults`) |
| Échange en gros | `POST https://www.pathofexile.com/api/trade/exchange/{league}` | `trade/pathofexile-bulk.ts` |
| Lien vers le site | `https://www.pathofexile.com/trade/search/{league}/{queryId}` (ou `/trade/exchange/…`) | `trade/TradeLinks.vue` |
| Prix de référence | `GET https://poe.ninja/poe1/api/economy/current/dense/overviews?league={league}&language=en` | `web/background/Prices.ts` |

## Règles

- `User-Agent` : identifie l'outil et sa version, sans donnée personnelle.
- Limites de débit : en-têtes `X-Rate-Limit-Policy`, `X-Rate-Limit-Rules`,
  `X-Rate-Limit-{rule}`, `X-Rate-Limit-{rule}-State`, et `Retry-After` sur `429` ; aucune
  requête n'est envoyée si elle dépasserait une règle connue (`trade/RateLimiter.ts`).
- Délai supplémentaire `apiLatencySeconds` appliqué comme dans APT
  (`trade/artificial-slowdown.ts`).
- Réponses mises en cache comme dans `trade/Cache.ts` (même requête pendant la même session).
- Les liens vers le site officiel s'ouvrent avec `xdg-open` dans le navigateur par défaut
  (pas de navigateur intégré, constitution principe VI).
