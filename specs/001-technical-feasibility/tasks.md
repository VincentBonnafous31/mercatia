# Tâches — Faisabilité du globe interactif Mercatia S5

**Documents** [Spécification](spec.md), [plan validé](plan.md),
[modèle de données](data-model.md), [contrats](contracts/interfaces.md) et
[guide d’essai](quickstart.md).

**Date** 2026-12-28. Spécification et plan validés par le Product Owner.

Chaque tâche doit produire un résultat vérifiable avant de passer à ses dépendants.
Les tests déterministes sont écrits et observés en échec avant le code qui les satisfait.
Les tâches regroupant tests et implémentation suivent cette même séquence.
Les captures et mesures de performance relèvent des essais, sans succès présumé.

[P] indique des fichiers distincts permettant un travail simultané une fois les
prérequis du groupe terminés. Ce marquage n’autorise pas à déléguer des travaux.

## Phase 1 — Préparation

Travaux communs aux parcours S5.

- [X] T001 Consigner les décisions de précision, de rendu hors écran et de stockage S5 dans docs/adr/0002-s5-design.md avec le statut accepté et la date de validation du plan.
- [X] T002 Créer Cargo.toml, rust-toolchain.toml et les cinq paquets définis dans plan.md, avec héritage des lints et unsafe_code deny. Résoudre et vérifier les licences des dépendances candidates, enregistrer Cargo.lock.
- [X] T003 Ajouter dans crates/mercatia-core/tests/architecture.rs ou un contrôle de métadonnées équivalent les vérifications des dépendances du cœur et du rendu sans egui. Documenter les commandes dans quickstart.md.
- [X] T004 Définir les schémas de résultats dans examples/integrated/src/measurement/schema.rs et les références d’essai dans fixtures/s5/README.md avant les contrôles du rendu. Couvrir les préconditions de trace d’affichage de SC-005 et SC-006.

## Phase 2 — Fondations

Travaux communs aux parcours S5.

- [X] T005 [P] Écrire d’abord les tests de coordonnées WGS84, pôles, coordonnées invalides et origines locales dans crates/mercatia-core/tests/geodesy.rs avec des valeurs indépendantes et leurs tolérances justifiées.
- [X] T006 Implémenter crates/mercatia-core/src/geodesy.rs selon [data-model.md](data-model.md), Géométrie.point, Géométrie.ligne, Géométrie.anneau extérieur avec trous et Caméra.position ECEF, y compris les invariants géographiques de fin de document.
- [X] T007 [P] Écrire les tests des champs finis, volumes de vue, rayons et conversions points/pixels dans crates/mercatia-core/tests/camera.rs et crates/mercatia-egui/tests/coordinates.rs.
- [X] T008 Implémenter crates/mercatia-core/src/camera.rs selon [data-model.md](data-model.md), Caméra.cible, Caméra.orientation, Caméra.projection, Caméra.taille physique, Caméra.génération.
- [X] T009 Écrire les tests puis implémenter crates/mercatia-core/src/scene.rs selon [data-model.md](data-model.md), Scène.objets, Scène.couches ordonnées, Scène.sources, Scène.révision, Objet.ObjectId u64, Objet.LayerId, Objet.géométrie, Objet.révision. Vérifier les révisions cohérentes et l’identité stable.
- [X] T010 Écrire les tests de génération périmée puis implémenter les commandes et erreurs récupérables dans crates/mercatia-core/src/commands.rs et crates/mercatia-core/src/error.rs.

## Phase 3 — US1 Explorer hors connexion

Objectif — naviguer dans les deux présentations avec imagerie et relief locaux.
Validation indépendante — US1, cache vide puis alimenté, réseau observé, sources intactes.

- [X] T011 [P] [US1] Écrire crates/mercatia-core/tests/local_tiles.rs avec clés invalides, fichier tronqué, échantillon manquant, cache vide puis alimenté, repli et absence de couverture, selon contracts/interfaces.md.
- [X] T012 [US1] Implémenter crates/mercatia-core/src/tiles.rs selon [data-model.md](data-model.md), Source locale.identifiant, Source locale.version, Source locale.chemin préparé, Source locale.emprise, Source locale.attribution, Source locale.manifeste, Clé de tuile.source/version, Clé de tuile.nature imagerie ou hauteur, Clé de tuile.niveau, Clé de tuile.x, Clé de tuile.y, Tuile.clé, Tuile.emprise, Tuile.données, Tuile.précision, Tuile.état de couverture. Appliquer le contrat de lecture locale sans accès réseau.
- [X] T013 [US1] Implémenter les budgets CPU/disque, états de chargement, annulation et cache dérivé dans crates/mercatia-core/src/cache.rs et crates/mercatia-core/src/loader.rs. Tester que la purge laisse intact le jeu préparé en lecture seule et que le cache peut seul fournir une tuile après redémarrage.
- [X] T014 [P] [US1] Générer le terrain synthétique analytique, les PNG, les lacunes et le manifeste versionné dans examples/integrated/src/generate.rs et fixtures/s5/ ; documenter graine, attribution et références indépendantes de position.
- [X] T015 [US1] Implémenter la préparation des tuiles terrain et l’interpolation testée dans crates/mercatia-core/src/terrain.rs avec bords partagés, repli et lacunes explicites.
- [X] T016 [US1] Implémenter les ressources persistantes, la texture couleur, la profondeur, les jupes et le rendu terrain dans crates/mercatia-wgpu/src/renderer.rs et crates/mercatia-wgpu/src/terrain.wgsl. Vérifier les erreurs de cible, de format et de redimensionnement.
- [X] T017 [US1] Implémenter la fenêtre et les commandes de navigation dans examples/standalone/src/main.rs avec device/queue fournis au moteur. Vérifier rotation, zoom, inclinaison et retour initial.
- [X] T018 [US1] Implémenter le widget et le passage du device/queue eframe dans crates/mercatia-egui/src/widget.rs et examples/integrated/src/main.rs avec conversions physiques et logique de redimensionnement.
- [ ] T019 [US1] Exécuter US1 dans les deux présentations sous Windows et Linux avec observation réseau système et empreintes des fichiers. Consigner cache vide/alimenté, repli et absence de couverture dans specs/001-technical-feasibility/results/us1.md.

## Phase 4 — US2 Drapage et sélection

Objectif — draper et pointer correctement la scène de contrôle.
Validation indépendante — US2 avec résultats de pointage et captures connus, sans charge massive.

- [X] T020 [P] [US2] Écrire crates/mercatia-core/tests/geographic_shapes.rs pour les lignes, polygones troués et cercles, dans les deux sens à l’antiméridien et près des pôles ; inclure frontières, segments sur la limite et sommets exacts à ±180°.
- [X] T021 [US2] Implémenter la découpe géographique et la triangulation locale dans crates/mercatia-core/src/geometry.rs avec des erreurs pour anneaux invalides, contrôle de surface et conservation des identifiants.
- [X] T022 [US2] Écrire les tests de drapage sur crête et vallée et de projection indépendante dans crates/mercatia-core/tests/draping.rs, puis implémenter crates/mercatia-core/src/draping.rs avec subdivision adaptée au terrain.
- [X] T023 [US2] Implémenter les fragments et les lots dans crates/mercatia-core/src/prepared.rs selon [data-model.md](data-model.md), Fragment de rendu.tuile, Fragment de rendu.objet source, Fragment de rendu.origine f64, Fragment de rendu.détail, Fragment de rendu.révision. Ajouter le rendu drapé dans crates/mercatia-wgpu/src/objects.rs et crates/mercatia-wgpu/src/objects.wgsl.
- [X] T024 [US2] Écrire crates/mercatia-core/tests/picking.rs avec survol, sélection séparée, trou, occultation, face cachée, priorités et désélection, puis créer l’index spatial et l’intersection terrain dans crates/mercatia-core/src/picking.rs.
- [X] T025 [US2] Implémenter les résultats et le rejet des retours périmés dans crates/mercatia-core/src/pick_result.rs selon [data-model.md](data-model.md), Résultat de pointage.objet éventuel, Résultat de pointage.position géodésique, Résultat de pointage.scène/vue, Résultat de pointage.couverture. Exposer ces événements dans crates/mercatia-egui/src/widget.rs.
- [X] T026 [US2] Écrire le test de déplacement de zone puis implémenter les mises à jour et l’invalidation locale de l’index et des lots dans crates/mercatia-core/src/scene.rs et crates/mercatia-wgpu/src/objects.rs. Conserver identifiant et sélection, libérer l’ancien emplacement et préserver les voisines.
- [X] T027 [US2] Préparer le jeu de US2 et les dix repères minimum de précision locale dans examples/integrated/src/control_scene.rs et fixtures/s5/precision.json. Tester calcul et sélection séparément à 5 cm/pixel ou plus fin selon SC-004.
- [X] T028 [US2] Exécuter US2 et SC-002 à SC-004 dans les deux présentations, conserver les captures annotées et résultats des pointages dans specs/001-technical-feasibility/results/us2.md.

## Phase 5 — US3 Charge mondiale B puis A et C

Objectif — mesurer B en priorité et caractériser A et C séparément.
Validation indépendante — lancement direct de chaque profil et bilan par passage.

- [X] T029 [P] [US3] Écrire les tests des profils et comptages dans examples/integrated/tests/profiles.rs puis implémenter examples/integrated/src/profiles.rs selon [data-model.md](data-model.md), Profil d’essai.A/B/C, Profil d’essai.graine, Profil d’essai.charge, Profil d’essai.chemin de caméra, Profil d’essai.clics et attentes. Générer séparément les trois jeux d’un million de sommets source.
- [X] T030 [P] [US3] Écrire les tests de niveaux de détail et budgets, puis implémenter crates/mercatia-core/src/lod.rs avec hystérésis, raffinement local pour sélection, restauration après arrêt et compteurs source/dans le champ/affichés.
- [X] T031 [US3] Implémenter les limites GPU, regroupements de lots et transferts bornés dans crates/mercatia-wgpu/src/resources.rs, vérifier les mises à jour localisées et le maintien de la sélection pendant les changements de détail.
- [X] T032 [US3] Implémenter la sous-commande run et les neuf passages dans examples/integrated/src/runner.rs avec réinitialisation avant chaque passage, échauffement, arrêt, modification témoin et contrôle des 80 % réservé à A.
- [X] T033 [US3] Implémenter les journaux JSONL dans examples/integrated/src/measurement/events.rs selon [data-model.md](data-model.md), Relevé.horodatage monotone, Relevé.phase, Relevé.trame, Relevé.objets source/visibles/affichés. Associer l’entrée à la première trame contenant son retour visuel.
- [X] T034 [US3] Valider puis documenter la capture de présentation et sa corrélation sous Windows dans examples/integrated/src/measurement/presentation.rs et specs/001-technical-feasibility/results/presentation.md ; tester les traces perdues, les trames abandonnées et les horloges non corrélées avant toute déclaration de SC-005/006.
- [X] T035 [US3] Implémenter les relevés mémoire centrale/graphique et leurs limites dans examples/integrated/src/measurement/memory.rs, en distinguant allocations suivies, résidence et mesures indisponibles.
- [X] T036 [US3] Écrire les tests du verdict puis implémenter report dans examples/integrated/src/report.rs selon [data-model.md](data-model.md), Rapport.système, Rapport.versions, Rapport.passages, Rapport.critères, Rapport.mémoire, Rapport.incidents. Refuser toute réussite pour une mesure absente ou un passage invalide.
- [X] T037 [US3] Exécuter la campagne B, A et C sur Windows RTX 5060 Ti en intégration 1 920 × 1 080, conserver traces, rapports et manifeste dans specs/001-technical-feasibility/results/windows/ et relever B par tranches de 15 s.
- [ ] T038 [US3] Choisir et vérifier l’instrument de présentation Linux puis exécuter la campagne B/A/C sous Linux dans specs/001-technical-feasibility/results/linux/ ; distinguer WSL, natif et rendu logiciel et déclarer les contrôles non réalisables non mesurés.

## Phase 6 — Revue finale

Travaux communs aux parcours S5.

- [X] T039 Mettre à jour README.md et specs/001-technical-feasibility/quickstart.md avec les commandes réellement exécutées, la configuration, les jeux et limites constatées.
- [X] T040 Vérifier formatage, Clippy, tests, compilation des bibliothèques séparées et lints hérités ; consigner les commandes et résultats dans specs/001-technical-feasibility/results/quality.md.
- [X] T041 Relire les critères SC-001 à SC-007 et produire specs/001-technical-feasibility/results/summary.md avec verdict B, A et C séparés, incidents, couverture par plateforme et limites de validité.
- [X] T042 Rédiger specs/001-technical-feasibility/retrospective.md selon docs/retrospectives-sdd.md et présenter le bilan final au Product Owner avant publication ou fusion.

## Dépendances

- T001 à T004 précèdent les fondations T005 à T010.
- T005 précède T006. T007 précède T008. T009 puis T010 stabilisent la scène et les commandes.
- US1, T011 à T019, nécessite les fondations. T011 précède T012 puis T013.
  Le générateur T014 s’appuie sur le contrat figé. T015 précède T016, puis
  T017 et T018 intègrent le même moteur avant l’essai T019.
- US2, T020 à T028, utilise le globe de US1. T020 précède T021 puis T022/T023.
  T024 suit T021 et prépare les tests de sélection sur le terrain de US1 avant les résultats
  de pointage T025. T026 et T027 précèdent la validation T028.
- US3, T029 à T038, réutilise US2. T029 et T030 précèdent le parcours T032.
  T031 contrôle les ressources, T033 à T035 les preuves, T036 le verdict.
  T037/T038 interviennent lorsque le parcours et les instruments sont vérifiés.
- La revue finale T039 à T042 requiert les résultats des trois parcours.
  Un critère non mesurable est consigné comme tel. Aucun essai Linux natif ne
  peut être déclaré réussi à partir d’un seul passage sous WSL.

## Possibilités d’exécution simultanée

- Fondations — T005 et T007 préparent deux ensembles de tests distincts après T004.
- US1 — T011 prépare les erreurs de lecture tandis que T014 prépare les jeux contractuels.
- US2 — après stabilisation de T021, les contrôles de sélection et les travaux de drapage peuvent être étudiés séparément ; intégrer séquentiellement les changements partagés.
- US3 — T029 prépare les profils pendant que T030 éprouve et construit le choix du détail.
- Les travaux touchant le même Cargo.toml, la scène ou le widget restent séquentiels.

## Stratégie d’implémentation

Premier incrément utilisable — US1, les deux fenêtres avec données locales et relief.
Deuxième incrément — US2 et ses preuves de précision avant d’augmenter la charge.
Troisième incrément — US3, B puis A et C, trois répétitions chacun.
Terminer par les contrôles de qualité, le bilan et la rétrospective.

Aucun nouvel accord par tâche n’est nécessaire dans le périmètre validé.
Revenir au Product Owner pour modifier le périmètre ou un choix structurant.

## Couverture des exigences

| Exigence | Tâches de réalisation et de preuve |
| --- | --- |
| FR-001 | T002, T016 à T019, T028 |
| FR-002 | T007, T008, T011 à T019 |
| FR-003 | T011 à T015, T019 |
| FR-004 | T020 à T023, T027, T028 |
| FR-005 | T024 à T028, T030, T032 à T034 |
| FR-006 | T009, T010, T026, T031, T032 |
| FR-007 | T029 à T038 |
| FR-008 | T004, T033 à T038, T041 |
| SC-001 | T011 à T019 |
| SC-002 | T015, T016, T020 à T023, T028 |
| SC-003 | T024 à T028, T030, T032, T036 à T038 |
| SC-004 | T005 à T008, T024, T027, T028 |
| SC-005 | T029 à T034, T036 à T038 |
| SC-006 | T025, T030, T032 à T034, T036 à T038 |
| SC-007 | T004, T029, T032 à T038, T041, T042 |
