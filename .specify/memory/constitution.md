# rust-poe-trade Constitution

## Core Principles

### I. Linux d'abord, une seule machine cible

Le projet MUST fonctionner sur la machine du mainteneur : Linux (Arch / Omarchy), compositeur
Hyprland sous Wayland. Windows, macOS et les autres environnements de bureau sont hors périmètre.

- Aucune abstraction multiplateforme n'est ajoutée « au cas où » ; le code peut appeler
  directement Hyprland (IPC, `hyprctl`), Wayland (layer-shell, presse-papiers) et le noyau
  Linux (`uinput`, `evdev`).
- Une fonctionnalité est considérée terminée seulement quand elle marche sur cette machine,
  en jeu, avec Path of Exile lancé via Steam/Proton.

**Rationale** : la valeur du projet est de combler l'absence de support Linux/Wayland correct ;
viser plusieurs plateformes diluerait l'effort sans bénéfice pour l'utilisateur.

### II. Parité avec Awakened PoE Trade

Awakened PoE Trade (APT), dont le code source est sur
[github.com/SnosMe/awakened-poe-trade](https://github.com/SnosMe/awakened-poe-trade), est la
référence fonctionnelle.

- Chaque fonctionnalité MUST reproduire le comportement d'APT : analyse du texte d'objet,
  construction des requêtes vers l'API de trade officielle, filtres, statistiques, widgets.
- Toute divergence volontaire (fonction retirée, comportement modifié) MUST être documentée
  dans la spec de la fonctionnalité, avec sa justification.
- En cas de doute sur un comportement, le code d'APT fait foi, pas la mémoire ni la
  documentation tierce.
- Les fonctionnalités sont portées par ordre de valeur : le price check passe en premier.

**Rationale** : l'objectif est un remplaçant, pas un nouvel outil ; l'utilisateur ne doit rien
réapprendre.

### III. Interface et raccourcis identiques

- Les raccourcis clavier par défaut MUST être ceux d'APT (par exemple `Ctrl + D` pour le price
  check, `Shift + Space` pour l'overlay) et rester configurables de la même manière.
- L'interface (overlay, fenêtre de price check, widgets, réglages) SHOULD reproduire la
  disposition, les informations affichées et le flux d'interaction d'APT. Un écart n'est
  acceptable que lorsque Wayland/Hyprland l'impose ; il MUST alors être documenté.
- Le format de configuration SHOULD rester compatible avec celui d'APT, pour pouvoir importer
  une configuration existante.

**Rationale** : la mémoire musculaire de l'utilisateur est la vraie exigence ; « si possible »
s'applique aux limites techniques, pas aux préférences d'implémentation.

### IV. Rust natif

- L'application MUST être écrite en Rust et livrée comme un binaire natif. Aucun runtime
  Electron ni Node.js n'est embarqué.
- Le choix des crates (UI, HTTP, Wayland) est fait dans le plan de chaque fonctionnalité ;
  une dépendance lourde ou non maintenue MUST être justifiée au regard du principe VI.
- Le code MUST passer `cargo fmt --check`, `cargo clippy -- -D warnings` et `cargo test`.

**Rationale** : un binaire natif démarre vite, consomme peu pendant que le jeu tourne et
s'intègre directement aux API Linux nécessaires.

### V. L'original comme oracle de test

- La logique pure (analyse des objets, calcul des stats, génération des requêtes de trade)
  MUST être isolée des couches UI et système, et couverte par des tests unitaires.
- Les tests SHOULD réutiliser les exemples de texte d'objet et les données (RePoE, traductions)
  d'APT, et vérifier qu'à entrée égale le résultat est le même que dans APT.
- Les parties système (raccourcis globaux, overlay, presse-papiers) sont validées manuellement
  en jeu ; la procédure de vérification MUST figurer dans les tâches.

**Rationale** : APT a des années de cas limites encodés dans son parser ; les retrouver par les
tests évite de les redécouvrir en jeu.

### VI. Performance maximale, empreinte mémoire minimale

L'outil tourne en permanence à côté du jeu : il MUST lui prendre le moins de ressources possible.

- **Mémoire** : la mémoire résidente (RSS) au repos, overlay masqué, MUST rester sous 50 Mo.
- **CPU au repos** : 0 % hors événements. Pas de boucle de rendu ni de polling quand rien
  n'est affiché ; l'application réagit aux événements (touches, IPC, réseau).
- **Réactivité** : entre l'appui sur le raccourci et l'affichage de la fenêtre de price check
  (objet analysé, requête partie), moins de 100 ms, hors temps de réponse du réseau.
- **Démarrage** : moins de 500 ms jusqu'à l'état prêt.
- **Pas de moteur web** : l'interface MUST être rendue nativement. Aucun webview (Tauri,
  WebKitGTK, CEF) : la fidélité à l'interface d'APT (principe III) porte sur l'apparence et le
  comportement, pas sur la réutilisation de son code Vue.
- **Sobriété** : données du jeu chargées dans des structures compactes (chargement paresseux ou
  embarqué dans le binaire quand c'est plus léger), pas de copies inutiles, pas de runtime
  async multi-threads si un seul thread suffit. Build release avec LTO et `opt-level = 3`.
- **Mesure** : chaque fonctionnalité qui touche au chemin chaud ou à la mémoire MUST vérifier
  ces budgets (RSS mesurée, benchmarks `criterion` pour le parser) ; un dépassement bloque la
  fusion ou demande un amendement de cette constitution.

**Rationale** : Path of Exile est gourmand ; un outil d'aide qui lui vole de la RAM ou des
images par seconde rate son objectif, et Electron (APT) en est le contre-exemple.

## Contraintes techniques et règles du jeu

- **Règles de Grinding Gear Games** : comme APT, l'outil MUST respecter les conditions
  d'utilisation de PoE : une seule action côté serveur par appui de touche, aucune automatisation
  de gameplay, aucune lecture de la mémoire du jeu. Les seules interactions avec le jeu sont la
  simulation des copier/coller et de la recherche que fait APT.
- **API de trade** : les limites de débit renvoyées par pathofexile.com MUST être respectées, à
  partir des en-têtes de réponse, comme le fait APT.
- **Wayland/Hyprland** : les raccourcis globaux, la simulation de touches et l'overlay au-dessus
  du jeu passent par des mécanismes propres à Hyprland/Wayland (bindings Hyprland ou `evdev`,
  `uinput`, layer-shell). Chaque mécanisme retenu, ainsi que les permissions système qu'il
  demande, est documenté dans le plan de la fonctionnalité concernée.
- **Données** : les fichiers de données du jeu (stats, objets, traductions) MAY être repris
  d'APT ; leur origine et leur licence MUST être indiquées.

## Workflow de développement

- Chaque fonctionnalité suit le cycle Spec Kit : `/speckit-specify` → (`/speckit-clarify`) →
  `/speckit-plan` → `/speckit-tasks` → `/speckit-implement`.
- Chaque spec MUST citer les fichiers d'APT qui servent de référence au comportement porté.
- Chaque fonctionnalité est développée sur sa propre branche git. Un commit n'est fait que si
  `cargo fmt`, `cargo clippy` et `cargo test` passent.
- Une fonctionnalité n'est fusionnée qu'après une vérification en jeu sur la machine cible et
  le respect des budgets de performance du principe VI.

## Governance

- Cette constitution prime sur toute autre pratique du projet. Les plans (`/speckit-plan`) et
  les analyses (`/speckit-analyze`) MUST vérifier leur conformité à chaque principe.
- Toute complexité ou divergence par rapport à APT MUST être justifiée dans le plan concerné.
- Amendement : modification de ce fichier via `/speckit-constitution`, avec mise à jour de la
  version et de la date, et commit dédié.
- Versionnement sémantique : MAJOR pour la suppression ou la redéfinition d'un principe, MINOR
  pour l'ajout d'un principe ou d'une section, PATCH pour une clarification.

**Version**: 1.1.0 | **Ratified**: 2026-12-10 | **Last Amended**: 2026-12-10
