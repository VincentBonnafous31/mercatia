# Constitution de Mercatia

**Ratifiée par le Product Owner le 2026-12-28**

## Principes fondamentaux

### I. Une bibliothèque autonome

Mercatia est une bibliothèque Rust réutilisable. Elle ne doit dépendre d’aucune
application hôte. Le modèle métier, la synchronisation entre vues et la configuration
de l’application relèvent de l’hôte.

- Le cœur doit pouvoir être compilé et utilisé sans interface graphique ni GPU.
- Le moteur de rendu wgpu doit pouvoir être compilé et utilisé sans egui ni eframe.
  Un exemple autonome doit démontrer ce mode en affichant une scène.
- L’intégration egui est facultative. Elle doit utiliser l’API publique de Mercatia
  afin qu’une autre intégration puisse accéder aux mêmes capacités de rendu.
- Toute API publique doit répondre à un cas d’usage documenté, préciser ses unités,
  conventions et erreurs éventuelles et limiter l’exposition des détails internes.

### II. Un cœur commun à la carte et au globe

La carte 2D et le globe 3D doivent partager le même cœur et le même moteur de rendu.
Leurs projections et leurs modes d’interaction peuvent différer.

- Le cœur gère la géodésie, la caméra, les couches, le choix des tuiles et des niveaux
  de détail, les caches CPU, la sélection géographique et la préparation de scène.
  Ces fonctions doivent être testables sans fenêtre, GPU, wgpu ni egui.
- Le moteur wgpu dépend du cœur. Il dessine les scènes préparées par le cœur et gère
  les ressources GPU, notamment les tampons, les textures et les shaders.
- L’adaptateur egui peut dépendre du cœur et du moteur. Il gère le widget, traduit
  les événements de l’interface en commandes et intègre le rendu dans la fenêtre.

Les dépendances inverses sont interdites. Le plan technique doit justifier le
découpage en crates et préciser comment vérifier ces frontières à la compilation.

### III. Exactitude géographique et maîtrise de la précision numérique

Mercatia représente les objets terrestres et spatiaux et fournit les opérations
géométriques génériques, notamment les transformations de coordonnées, les projections
au sol et les intersections avec la surface terrestre. La propagation orbitale et
les règles métier qui définissent les corridors et les zones de visibilité relèvent
de l’application hôte ou d’une bibliothèque spécialisée.

- Pour les usages terrestres qui exigent une précision décimétrique, les spécifications
  doivent définir les tolérances, le domaine de validité et les tests associés.
  Quantifier séparément les erreurs de calcul, de rendu et de sélection en distinguant
  ces erreurs des incertitudes des données sources.
- Utiliser la double précision par défaut pour les calculs géographiques du cœur.
  Justifier toute réduction de précision par des mesures au regard des tolérances.
- Documenter les référentiels, les unités et, selon l’opération, la référence des
  altitudes et les conventions temporelles. Vérifier les transformations à partir
  de valeurs de référence indépendantes. Un aller-retour seul peut masquer deux erreurs.
- Les calculs géographiques doivent être indépendants du niveau de détail affiché.
- Tester les cas limites pertinents, notamment les pôles et l’antiméridien. Vérifier
  qu’une ligne ou un polygone franchissant l’antiméridien reste continu sur le globe.
  Sur la carte, le découpage à la limite de la projection doit préserver le tracé,
  les surfaces et leurs trous. Le survol et la sélection de chaque fragment doivent
  désigner le même objet source.

### IV. Sûreté, robustesse et maintenabilité du code Rust

Mercatia doit permettre à l’application hôte de poursuivre son exécution lorsqu’une
ressource externe est invalide ou indisponible.

- Le workspace doit définir `unsafe_code = "deny"` dans `[workspace.lints.rust]`.
  Chaque paquet Mercatia doit hériter de ces règles avec `workspace = true` dans
  `[lints]`. Vérifier cet héritage lors de la revue de chaque nouveau paquet.
- Toute exception doit se limiter au plus petit périmètre nécessaire. Justifier
  l’absence de solution sûre adaptée, documenter les invariants de sécurité au
  point d’utilisation, ajouter des tests ciblés et consigner la validation humaine
  avant intégration.
- Signaler explicitement les erreurs récupérables à l’hôte. Tester les entrées
  externes invalides et les ressources indisponibles. Ces situations ne doivent
  déclencher ni `panic` ni arrêt du processus.
- Justifier les opérations susceptibles de provoquer un `panic` dans le code de
  la bibliothèque et documenter les conditions de déclenchement dans l’API publique.
- Justifier par des mesures toute optimisation qui augmente la complexité du code.
- Avant intégration, les contrôles de formatage, Clippy et les tests automatisés
  définis dans la section « Développement et revue » doivent réussir, sauf dérogation
  accordée selon les règles de gouvernance.

### V. Performances, réactivité et maîtrise des ressources

Les spécifications doivent définir des objectifs mesurables pour des scénarios
représentatifs et une configuration de référence.

- Pendant la navigation, le moteur doit pouvoir réduire temporairement le niveau
  de détail graphique pour tenir la fréquence cible. Dès que la caméra s’immobilise,
  il doit rétablir la meilleure qualité disponible dans les limites configurées.
- Cette adaptation doit préserver les données métier, l’identité des objets et
  la précision requise pour le survol et la sélection. Vérifier ces propriétés
  pendant les changements de niveau de détail et après retour à pleine qualité.
- Les chargements et traitements longs doivent préserver la réactivité de l’interface.
  L’hôte doit pouvoir limiter les caches CPU, GPU et disque, le nombre de chargements
  simultanés et les niveaux de détail.
- Documenter la scène, le matériel, le logiciel, le backend graphique, la résolution,
  le profil de compilation et le protocole. Distinguer chargement, navigation,
  retour à pleine qualité et modification des données.
- Mesurer la fréquence de rendu, la distribution des temps de trame et la mémoire
  consommée. Mesurer séparément la latence des interactions et le délai de retour
  à pleine qualité. Signaler les mesures indisponibles.
- Éviter les recalculs et transferts de données inutiles. Comparer les mesures avant
  et après optimisation à charge équivalente et documenter les régressions
  significatives selon les seuils du scénario.

### VI. Simplicité et évolutivité maîtrisée

Retenir la solution la plus simple qui satisfait les exigences identifiées.
Préserver la possibilité de faire évoluer et de tester séparément chaque composant.

- Relier chaque abstraction à un besoin fonctionnel ou technique explicite.
  Un besoin confirmé peut justifier une interface avant sa deuxième utilisation.
  Reporter les fonctionnalités dont aucun usage n’est établi.
- Lors de la revue du plan, justifier toute complexité supplémentaire par rapport
  à une solution plus simple. Pour chaque nouvelle dépendance externe, documenter
  son apport, son état de maintenance et sa compatibilité avec le projet.
- Consigner les décisions structurantes, les options examinées, les motifs du choix
  et ses conséquences dans un document du projet.
- L’agent de développement doit signaler les simplifications possibles et les
  contradictions architecturales, y compris dans les demandes du Product Owner.
  Il explique les conséquences et propose une solution lorsqu’il en identifie une.
  Le Product Owner conserve la décision finale sur les arbitrages structurants.

## Compatibilité et distribution

Windows et Linux sont les plateformes prioritaires. Le plan de validation doit couvrir
sur chacune la compilation, les tests du cœur et un essai du rendu hors connexion.

Mercatia doit fonctionner hors connexion dès le premier lancement avec des données
locales. Seule l’application hôte peut activer explicitement les accès réseau.
En mode hors connexion, Mercatia ne doit tenter aucune communication réseau,
y compris pour vérifier la fraîcheur des données ou envoyer de la télémétrie.

- L’hôte doit pouvoir configurer un cache local persistant de tuiles d’imagerie
  et de relief, réutilisable après redémarrage par la carte 2D et le globe 3D.
- L’hôte doit pouvoir fournir des jeux de tuiles préparés à l’avance pour une zone
  et plusieurs niveaux de détail, sans navigation préalable. La purge automatique
  du cache ne doit jamais supprimer ces jeux de données.
- Si une tuile manque ou est illisible, utiliser un niveau de détail local moins
  fin lorsqu’il existe. Signaler à l’hôte toute absence de couverture et préserver
  la navigation sans inventer de données.
- Vérifier sur chaque plateforme un premier démarrage avec un jeu local et un cache
  vide, puis un redémarrage avec un cache déjà alimenté. Tester le zoom, le passage
  hors couverture et l’absence de tentative réseau dans les deux cas.

Pour l’intégration egui, le plan initial doit vérifier la compatibilité des versions
visées de wgpu (30) et egui (0.37) avec eframe. Le plan de validation identifie
les applications hôtes de référence et les versions à tester. À chaque évolution
de ces dépendances, vérifier que le moteur et l’hôte utilisent la même version
de wgpu pour les ressources partagées et que le widget s’intègre dans l’hôte.
Consigner les résultats et documenter les migrations nécessaires. Les versions
retenues figurent dans les manifestes Cargo.

Mercatia est distribuée au choix sous MIT ou Apache-2.0. Vérifier les droits
sur les dépendances, les données et les ressources avant redistribution.
Réimplémenter les concepts de World Wind sans reprendre son code.

## Développement et revue

**Langues de travail**

- Rédiger en français la constitution, les spécifications, les plans techniques,
  les listes de tâches et les comptes rendus de décisions architecturales (ADR).
  Les échanges avec Codex se déroulent en français.
- Rédiger en anglais le code Rust, les identifiants, les commentaires, la documentation
  d’API (rustdoc), le README public et les messages de commit.

**Cycle d’une fonctionnalité Spec Kit**

1. Créer une branche Git dédiée à chaque fonctionnalité. Utiliser le même identifiant
   pour la branche et le dossier de spécification, par exemple `001-technical-feasibility`.
2. Rédiger ensemble la spécification et ses critères d’acceptation. Clarifier les
   ambiguïtés qui changent le comportement attendu. Le Product Owner valide la
   spécification avant la planification.
3. Codex propose un plan technique et vérifie sa conformité aux principes.
   Le Product Owner valide le plan et les décisions structurantes avant le
   découpage en tâches.
4. Après validation du plan, Codex décompose le travail en tâches, vérifie la
   cohérence entre spécification, plan et tâches, puis réalise l’implémentation,
   les tests et les corrections. Il peut créer des commits locaux sur la branche
   dédiée sans validation individuelle, dans le périmètre approuvé. Toute remise
   en cause de ce périmètre ou d’un choix structurant revient au Product Owner.
5. Présenter les changements, les résultats des contrôles et les écarts éventuels
   au Product Owner pour la revue finale. Toute publication sur GitHub, y compris
   l’envoi d’une branche ou l’ouverture d’une pull request, exige son accord
   préalable. Le Product Owner garde la responsabilité de la fusion dans `main`.

**Tests et contrôles**

Pour une règle déterministe ou une correction reproductible, commencer par un test
en échec. Pour un rendu exploratoire, définir le protocole avant l’essai.
Avant intégration d’un changement Rust, exécuter `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets -- -D warnings` et `cargo test --workspace`.
Consigner les résultats et tout contrôle bloqué dans la revue.

## Gouvernance

La constitution prévaut sur les spécifications, les plans et les tâches. Chaque
revue vérifie les principes applicables et signale les écarts. Toute dérogation
doit préciser son périmètre, son motif et son échéance et recevoir l’accord
du Product Owner.

Le Product Owner fixe la vision et les priorités, valide les spécifications,
les critères d’acceptation et les plans, et tranche les choix structurants,
notamment les ruptures d’API et les changements de frontières architecturales.
Codex examine les hypothèses, propose des solutions, documente les arbitrages,
réalise les travaux approuvés et présente les résultats des contrôles.

Toute décision architecturale durable fait l’objet d’un ADR numéroté dans
`docs/adr/`. Il indique la date, le statut, le contexte, le problème, les options
examinées, la décision, ses motifs et ses conséquences. Lorsqu’une décision
est remplacée, conserver l’ADR précédent et le relier à son successeur.

Pour amender la constitution, soumettre au Product Owner le changement proposé,
sa justification, ses conséquences et les migrations nécessaires. Après son accord,
mettre à jour le texte, la date de modification et la version, en conservant
la date de ratification initiale. La constitution suit son propre versionnement,
indépendant des versions de Mercatia.

- Majeure pour une suppression ou une redéfinition incompatible d’un principe.
- Mineure pour un ajout ou une extension substantielle compatible.
- Corrective pour une clarification sans changement de règle.

**Version** 1.0.0 | **Ratification** 2026-12-28 | **Dernière modification** 2026-12-28
