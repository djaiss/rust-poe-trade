# Feature Specification: Price check

**Feature Branch**: `feat/price-check`

**Created**: 2026-12-10

**Status**: Draft

**Input**: User description: "Porter la fonctionnalité de price check d'Awakened PoE Trade
(https://github.com/SnosMe/awakened-poe-trade) : en jeu, survoler un objet et appuyer sur Ctrl + D
(ou Ctrl + Alt + D pour le mode verrouillé) copie le texte de l'objet, l'analyse, et affiche une
fenêtre de price check avec les filtres et les résultats de l'API de trade officielle, comme dans
APT."

**Référence APT** (comportement qui fait foi, principe II de la constitution) :

- `renderer/src/web/price-check/PriceCheckWindow.vue` : fenêtre, raccourcis, réglages par défaut
- `renderer/src/web/price-check/CheckedItem.vue` : contenu de la fenêtre et choix du type de recherche
- `renderer/src/web/price-check/filters/` : filtres d'objet, filtres de stats, presets
- `renderer/src/web/price-check/trade/` : recherche classique, échange en gros, limites de débit
- `renderer/src/web/price-check/trends/`, `renderer/src/web/background/Prices.ts` : prix poe.ninja
- `renderer/src/parser/` : analyse du texte d'objet
- `main/src/windowing/WidgetAreaTracker.ts` : fermeture et prise de focus de la fenêtre

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Price check rapide d'un objet (Priority: P1)

En jeu, le joueur survole un objet (inventaire ou coffre), maintient Ctrl et appuie sur D. Une
fenêtre de price check apparaît à côté du panneau du jeu, du côté opposé à l'objet survolé, sans
prendre le focus du jeu. Elle affiche le nom et le type de l'objet reconnu, les filtres préremplis
et, sans autre action, les annonces les moins chères trouvées sur le site de trade officiel pour
la ligue choisie. Si le joueur déplace la souris sans tenir Ctrl, la fenêtre se ferme ; s'il garde
Ctrl et amène la souris sur la fenêtre, il peut interagir avec elle.

**Why this priority**: c'est l'usage principal d'APT : connaître le prix d'un objet en une
seconde sans quitter le jeu. Sans lui, l'outil n'a pas de raison d'exister.

**Independent Test**: lancer le jeu, survoler un objet unique dans l'inventaire, appuyer sur
Ctrl + D ; vérifier que la fenêtre apparaît, que l'objet est correctement identifié et que des
annonces avec leur prix s'affichent.

**Acceptance Scenarios**:

1. **Given** le jeu au premier plan et un objet unique survolé, **When** le joueur appuie sur
   Ctrl + D, **Then** la fenêtre de price check apparaît avec le nom de l'objet, et le jeu garde
   le focus clavier.
2. **Given** la fenêtre ouverte par Ctrl + D, **When** la recherche initiale se termine, **Then**
   la fenêtre affiche les annonces les moins chères (prix, devise, ancienneté de l'annonce) et le
   nombre total de résultats.
3. **Given** la fenêtre ouverte par Ctrl + D, **When** le joueur relâche Ctrl et éloigne la
   souris de plus d'environ 2,5 hauteurs de ligne du point d'appui, **Then** la fenêtre se ferme.
4. **Given** la fenêtre ouverte par Ctrl + D, **When** le joueur garde Ctrl et amène la souris
   sur la fenêtre, ou clique dans la fenêtre, **Then** la fenêtre devient interactive (filtres
   modifiables, défilement) ; quand la souris quitte la fenêtre, le jeu reprend le focus et la
   fenêtre se ferme.
5. **Given** l'objet survolé est dans la partie droite de l'écran (inventaire), **When** le price
   check s'ouvre, **Then** la fenêtre s'affiche du côté opposé, à côté du panneau du jeu, comme
   dans APT ; et inversement pour un objet à gauche (coffre).
6. **Given** un texte d'objet que l'outil ne sait pas analyser, **When** le joueur lance un price
   check, **Then** la fenêtre affiche un message d'erreur explicite et le texte brut copié.

---

### User Story 2 - Monnaies et objets empilables (Priority: P1)

Le joueur lance un price check sur une monnaie, un fragment, une carte divinatoire ou tout autre
objet échangé en gros. L'outil utilise l'échange en gros du site officiel et affiche les offres
avec leur taux (par exemple « 1 divine = 180 chaos »), le stock disponible du vendeur et la
valeur de la pile survolée.

**Why this priority**: les monnaies et objets empilables sont parmi les objets les plus souvent
vérifiés ; la recherche classique ne donne pas de résultat utile pour eux.

**Independent Test**: survoler une pile d'orbes dans l'inventaire, Ctrl + D, vérifier que des
offres d'échange en gros s'affichent avec un taux et que la valeur de la pile est calculée.

**Acceptance Scenarios**:

1. **Given** une pile de monnaie survolée, **When** le joueur lance un price check, **Then**
   l'outil interroge l'échange en gros et affiche les offres triées par taux, avec le stock de
   chaque vendeur.
2. **Given** une pile de N objets survolée, **When** les offres sont affichées, **Then** la
   valeur estimée de la pile entière est indiquée.
3. **Given** un objet échangeable à la fois en gros et par recherche classique, **When** les
   filtres choisis ne peuvent être satisfaits que par l'un des deux modes, **Then** l'outil
   choisit le mode adapté, comme APT.

---

### User Story 3 - Mode verrouillé et ajustement des filtres (Priority: P2)

Le joueur appuie sur Ctrl + Alt + D sur un objet. La fenêtre s'ouvre directement interactive et
reste ouverte tant qu'il ne la ferme pas ou ne revient pas au jeu. Il peut activer, désactiver et
modifier les filtres (stats et leurs valeurs minimales/maximales, niveau d'objet, liens, qualité,
corruption, etc.), changer de preset, relancer la recherche et ouvrir la même recherche sur le
site de trade officiel dans son navigateur habituel.

**Why this priority**: indispensable pour les objets rares, dont le prix dépend des stats
choisies, mais le price check rapide apporte déjà de la valeur sans lui.

**Independent Test**: Ctrl + Alt + D sur un objet rare, désactiver une stat, modifier la valeur
minimale d'une autre, relancer la recherche et vérifier que les résultats changent ; ouvrir le
lien vers le site officiel et vérifier que la recherche y est identique.

**Acceptance Scenarios**:

1. **Given** le jeu au premier plan, **When** le joueur appuie sur Ctrl + Alt + D sur un objet,
   **Then** la fenêtre s'ouvre interactive et ne se ferme pas quand la souris bouge.
2. **Given** la fenêtre verrouillée, **When** le joueur modifie un filtre, **Then** les résultats
   affichés sont marqués comme périmés jusqu'à ce qu'il relance la recherche.
3. **Given** un objet rare, **When** la fenêtre s'ouvre, **Then** les stats sont préremplies
   selon les mêmes règles qu'APT (presets, pseudo-stats, plage de ±10 % autour des valeurs
   de l'objet).
4. **Given** une recherche affichée, **When** le joueur clique sur le lien vers le site officiel,
   **Then** la recherche s'ouvre dans son navigateur par défaut, avec les mêmes filtres.
5. **Given** la fenêtre verrouillée, **When** le joueur clique sur le jeu, ou appuie sur Échap ou Ctrl + W,
   **Then** la fenêtre se ferme et le jeu reprend le focus.

---

### User Story 4 - Contexte de prix et choix de la ligue (Priority: P3)

La barre de titre de la fenêtre affiche le taux actuel divine/chaos ; un clic sur le titre
permet de choisir la ligue. Pour les objets suivis par poe.ninja, la fenêtre affiche aussi le
prix de référence et sa tendance récente.

**Why this priority**: confort et contexte ; le prix des annonces suffit à décider dans la
plupart des cas.

**Independent Test**: ouvrir un price check sur un objet unique courant et vérifier que le prix
poe.ninja et le taux divine/chaos s'affichent ; changer de ligue et vérifier que la recherche
suivante utilise la nouvelle ligue.

**Acceptance Scenarios**:

1. **Given** la fenêtre ouverte, **When** les prix de référence sont disponibles, **Then** le
   taux divine/chaos s'affiche dans la barre de titre.
2. **Given** la liste des ligues chargée, **When** le joueur choisit une autre ligue, **Then** ce
   choix est conservé entre deux lancements et utilisé pour toutes les recherches.
3. **Given** un objet suivi par poe.ninja, **When** la fenêtre s'ouvre, **Then** son prix de
   référence et sa tendance sont affichés au-dessus des filtres.

---

### Edge Cases

- Le joueur appuie sur Ctrl + D sans survoler d'objet : rien ne s'affiche, ou un message
  indique qu'aucun objet n'a été copié.
- Objet non identifié, objet corrompu, objet miroir (non échangeable), objet de quête : la
  fenêtre l'indique au lieu de lancer une recherche inutile, comme APT.
- Le site de trade impose une limite de débit : l'outil attend le délai indiqué avant la requête
  suivante, l'affiche au joueur, et n'envoie jamais de requête au-delà de la limite.
- Le site de trade est indisponible ou en maintenance, ou la ligue n'existe plus : un message
  d'erreur explicite s'affiche ; aucun plantage.
- Aucune annonce ne correspond : la fenêtre l'indique et propose d'ouvrir la recherche sur le
  site officiel pour l'élargir.
- Deux price checks lancés coup sur coup : seule la dernière recherche est affichée, la
  précédente est abandonnée.
- Le contenu du presse-papiers d'avant le price check : il est remplacé par le texte de l'objet
  (comportement par défaut d'APT, option de restauration désactivée).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Le système MUST déclencher un price check rapide quand le joueur maintient Ctrl et
  appuie sur D pendant que le jeu est au premier plan, et un price check verrouillé sur
  Ctrl + Alt + D.
- **FR-002**: Le système MUST obtenir le texte de l'objet survolé en simulant la copie du jeu
  (une seule action par appui de touche), sans lire la mémoire du jeu.
- **FR-003**: Le système MUST analyser le texte d'objet du client anglais et en extraire au
  minimum : rareté, nom, type de base, catégorie, niveau d'objet, qualité, châsses et liens,
  stats (implicites, explicites, enchantements, craftées, fracturées), influences, corruption,
  état d'identification et taille de pile, avec les mêmes résultats qu'APT pour un même texte.
- **FR-004**: Le système MUST afficher la fenêtre de price check à côté du panneau du jeu, du côté
  opposé à l'objet, avec la largeur et la disposition de la fenêtre d'APT.
- **FR-005**: En mode rapide, la fenêtre MUST s'ouvrir sans prendre le focus du jeu, se fermer
  quand la souris s'éloigne du point d'appui sans Ctrl, et devenir interactive quand la souris y
  entre avec Ctrl ou quand le joueur y clique.
- **FR-006**: En mode verrouillé, la fenêtre MUST s'ouvrir interactive et rester ouverte jusqu'à
  sa fermeture explicite ou au retour au jeu.
- **FR-007**: Le système MUST créer les filtres d'objet et de stats initiaux, ainsi que les
  presets, selon les mêmes règles qu'APT, avec une plage de ±10 % autour des valeurs de l'objet.
- **FR-008**: Le système MUST choisir entre recherche classique et échange en gros selon les
  mêmes règles qu'APT.
- **FR-009**: Le système MUST lancer automatiquement la recherche initiale à l'ouverture, dans les
  deux modes (réglages par défaut d'APT), et afficher les annonces les moins chères avec prix,
  devise et ancienneté, regroupées comme dans APT.
- **FR-010**: Le joueur MUST pouvoir modifier les filtres, changer de preset, relancer la recherche
  et ouvrir la recherche courante sur le site officiel dans son navigateur par défaut.
- **FR-011**: Le système MUST respecter les limites de débit communiquées par le site de trade,
  afficher l'attente au joueur, et ne jamais dépasser ces limites.
- **FR-012**: Le système MUST permettre de choisir la ligue parmi celles proposées par le site
  officiel, et conserver ce choix entre deux lancements.
- **FR-013**: Le système MUST afficher le taux divine/chaos et, pour les objets suivis, le prix de
  référence poe.ninja et sa tendance.
- **FR-014**: Le système MUST afficher une erreur explicite, avec le texte brut de l'objet, quand
  l'analyse échoue, et un message clair pour chaque erreur réseau ou de service.
- **FR-015**: Les raccourcis et réglages du price check MUST être configurables, avec les mêmes
  valeurs par défaut qu'APT, et pouvoir être importés depuis le fichier de configuration d'APT.
- **FR-016**: Le système MUST ignorer les raccourcis quand le jeu n'est pas au premier plan.

### Hors périmètre de cette fonctionnalité

- Navigateur intégré à l'overlay (constitution, principe VI : pas de moteur web) ; le lien vers
  le site officiel s'ouvre dans le navigateur par défaut.
- Prédiction de prix poeprices.info (désactivée dans la configuration actuelle du joueur).
- Objets liés (« related items »), résolution des uniques non identifiés, valeur en poussière
  (dust), affichage du vendeur : fonctionnalités secondaires d'APT, portées plus tard.
- Clients du jeu dans une autre langue que l'anglais, royaume Garena, Path of Exile 2.

### Key Entities

- **Objet analysé** : résultat de l'analyse du texte copié (rareté, nom, base, catégorie, stats,
  propriétés, pile) ; source de tous les filtres.
- **Filtre d'objet** : critère sur une propriété de l'objet (niveau, liens, qualité, corruption…),
  activable et modifiable.
- **Filtre de stat** : critère sur une stat ou une pseudo-stat, avec valeurs min/max, activable.
- **Preset** : ensemble prédéfini de filtres (par exemple « pseudo », « bulk »), comme dans APT.
- **Résultat de recherche** : annonces ou offres d'échange avec prix, devise, stock, ancienneté.
- **Ligue** : ligue de trade sélectionnée, persistée.
- **Configuration** : raccourcis et réglages du price check, compatible avec celle d'APT.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: La fenêtre de price check apparaît en moins de 100 ms après l'appui sur le
  raccourci, avant même la réponse du site de trade (constitution, principe VI).
- **SC-002**: Pour un jeu d'au moins 100 textes d'objets variés (uniques, rares, gemmes,
  monnaies, cartes, cartes divinatoires), l'analyse donne le même résultat qu'APT dans 100 % des
  cas.
- **SC-003**: Pour ces mêmes objets, les filtres initiaux et la requête envoyée au site de trade
  sont identiques à ceux d'APT.
- **SC-004**: Pendant une session de jeu d'une heure avec des price checks réguliers, aucune
  requête n'est refusée par le site de trade pour dépassement de limite, et l'application ne
  plante pas.
- **SC-005**: Au repos, l'application occupe moins de 50 Mo de mémoire et 0 % de processeur
  (constitution, principe VI).
- **SC-006**: Un joueur habitué à APT peut faire un price check rapide, puis un price check
  verrouillé avec modification d'un filtre, sans explication et sans changer ses habitudes.

## Assumptions

- Le jeu tourne en anglais sur le royaume officiel (pc-ggg), dans la ligue choisie par le joueur ;
  c'est la configuration actuelle de son APT.
- La configuration actuelle du joueur utilise les réglages par défaut d'APT pour le price check
  (recherche automatique dans les deux modes, plage de ±10 %, pas de prédiction de prix,
  pas de navigateur intégré, restauration du presse-papiers désactivée).
- Le site de trade officiel de Path of Exile et poe.ninja restent accessibles publiquement, sans
  compte, comme APT les utilise aujourd'hui.
- Les données du jeu (stats, objets, traductions) peuvent être reprises d'APT.
- La machine cible est celle de la constitution : Linux, Hyprland sous Wayland, jeu lancé via
  Steam/Proton.
- L'interface de l'outil est en anglais, comme APT avec cette configuration.
