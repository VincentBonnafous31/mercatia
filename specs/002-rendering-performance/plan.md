# Plan d’implémentation — Deuxième essai de faisabilité du rendu

**Branche** `002-rendering-performance` · **Date** 2026-12-30  
**Spécification** [validée par le Product Owner](spec.md)  
**Statut** Validé par le Product Owner.

## Résumé

Comparer sur les parcours B, A et C trois modes sélectionnables dans le même
exécutable. Partager le moteur, le terrain, la sélection CPU, les entrées
scriptées et les mesures de présentation. Utiliser le commit S5 `edd1558`
comme référence historique et rejouer sa stratégie géométrique dans le
nouveau dispositif pour mesurer les écarts à protocole identique.

## Contexte technique

| Sujet | Choix |
| --- | --- |
| Chaîne et dépendances | Rust 1.99.1, wgpu 30.0.2, egui/eframe 0.37.0. Réutiliser les bibliothèques de découpage et de triangulation présentes. |
| Données | Jeux locaux S5, scènes synthétiques, journaux versionnés et captures horodatées. Caches des objets dérivés en mémoire pour l’essai. |
| Plateformes | Référence Windows/Vulkan sur RTX 5060 Ti, 1 920 × 1 080 physiques. Compilation, tests et rendu local sous Linux. Consigner séparément WSL2 et Linux natif. |
| Charge et seuils | 55 000 objets et un million de sommets sources. Appliquer les seuils de la spécification à chaque passage. |
| Résilience | Caches CPU/GPU, transferts et travaux simultanés bornés et configurables. Conserver les limites d’imagerie et de relief. Signaler les données invalides ou indisponibles à l’hôte. |

## Vérification de la constitution

| Principe | Vérification avant et après conception |
| --- | --- |
| I et II | Découpage, sélection des niveaux et données préparées dans le cœur. Images dérivées et composition dans wgpu. L’adaptateur et les deux démonstrations passent par les API publiques. Vérifier compilation indépendante et graphe transitif avec le test d’architecture. |
| III | Géométrie source et pointage WGS84 en double précision pour tous les modes. Valider séparément calcul, projection raster et pointage avec les témoins US2, dont les trous, couches, pôles et occultations. |
| IV | Héritage des lints et `unsafe_code = "deny"`. Tester les erreurs récupérables, les limites et les résultats périmés. Lancer formatage, Clippy strict et tests du workspace. |
| V | Dissocier réponse CPU, image soumise et image présentée. Mesurer aussi couverture, stabilité, délais de reconstruction, transferts et mémoire. Vérifier le repli et les budgets sous charge. |
| VI | Partager terrain, géométrie source, instrumentation et pilotage. Garder les modes expérimentaux réversibles jusqu’au verdict. Documenter ensuite le choix durable dans un ADR. |
| Compatibilité | Utiliser le même wgpu dans le moteur et l’hôte egui. Vérifier l’exemple autonome et le démarrage hors connexion sur les deux plateformes, à cache vide puis alimenté. Rapporter les preuves indisponibles et suivre T019/T038 dans S5. |

La conception ci-dessous respecte ces frontières. Aucune dérogation n’est
proposée. Ce contrôle porte sur le plan, les preuves restent à établir.

## Organisation du projet

| Emplacement | Responsabilité |
| --- | --- |
| `crates/mercatia-core` | Index exact, secteur géographique, contenu préparé des tuiles, modifications et politiques de sélection et de budget. |
| `crates/mercatia-wgpu` | Rendu dans les textures, composition sur le terrain, transferts, cache GPU et mise en évidence locale. |
| `crates/mercatia-egui` | Commandes de l’hôte et passage de l’état du rendu par l’API du moteur. |
| `examples/integrated`, `examples/standalone` | Comparaison instrumentée et validation hors connexion dans les deux présentations. |
| `fixtures/s5` | Conserver parcours, gestes et contrôles déjà approuvés. Ajouter des vues témoins figées et leurs références avant la campagne. |

## Phases de réalisation proposées

### 1. Rejouer la référence et instrumenter

Conserver la stratégie S5 pour une campagne témoin. Mesurer le temps en
attente, l’indexation des candidats, le découpage, le drapage, la
triangulation, la rasterisation des tuiles, les chargements et les
transferts applicables à chaque mode. Compter les travaux annulés,
remplacés ou bloqués. Qualifier la capture de présentation sur un parcours
court puis figer le protocole et les vues témoins.

### 2. Comparer les modes

1. **Géométrique optimisé.** Mesurer le coût du plafond d’arêtes fixé à
   1 024 m. Expérimenter une subdivision fonction de l’erreur projetée
   avec contrôle de l’écart au terrain. Réutiliser les fragments inchangés
   et interrompre les travaux périmés entre unités bornées. Garder le
   réglage S5 comme contrôle des défauts de drapage connus.
2. **Tuiles géographiques.** Découper et trianguler les formes en coordonnées
   de tuile dans le cœur, puis dessiner des textures transparentes avec
   wgpu. Composer le résultat sur le maillage du terrain avec la même
   occultation que l’imagerie. Retenir la tuile parente tant que l’enfant
   correspondant est en attente. Publier chaque couverture de façon
   cohérente, y compris les secteurs vides. Préparer en priorité les
   secteurs visibles et invalider les zones touchées avant et après une
   édition, y compris les marges et les parents concernés. Dessiner le
   retour d’interaction dans le chemin tuilé pour cette variante.
3. **Hybride.** Partager les tuiles de fond. Afficher l’objet survolé ou
   sélectionné dans une passe dynamique prioritaire, qui respecte la
   profondeur du terrain et la sémantique des couches. Borner cette passe
   et privilégier une représentation grossière immédiate de l’objet
   avant son raffinement. Tester la forme et l’identité quand le fond est
   en retard ou périmé.

### 3. Valider et décider

Rejouer les tests US2 et les campagnes complètes pour les trois variantes,
avec mêmes données, même vue et mêmes preuves. Le verdict principal
porte sur B. Rapporter A et C séparément, ainsi que le coût et la complexité
de chaque voie. Recommander l’approche la plus simple qui satisfait les
critères. Si aucune ne les satisfait, documenter les écarts et les mesures
nécessaires à la décision suivante.

Voir les [arbitrages](research.md), le [modèle de données](data-model.md),
le [contrat des mesures](contracts/campaign.md) et le
[guide de validation](quickstart.md).
