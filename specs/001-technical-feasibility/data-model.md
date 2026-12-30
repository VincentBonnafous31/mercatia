# Modèle de données S5

Proposition de conception liée au [plan](plan.md).

| Entité | Champs essentiels | Règles |
| --- | --- | --- |
| Source locale | identifiant, version, chemin préparé, emprise, attribution, manifeste | Lecture seule, aucune URL résolue à l’exécution. |
| Clé de tuile | source/version, nature imagerie ou hauteur, niveau, x, y | Coordonnées bornées, clé de cache sans collision entre sources. |
| Tuile | clé, emprise, données, précision, état de couverture | Dimensions, taille et valeurs validées avant utilisation. |
| Objet | ObjectId u64, LayerId, géométrie, révision | Identifiant stable malgré découpage, rechargement et modification. |
| Géométrie | point, ligne, anneau extérieur avec trous | f64, unités explicites, contour fermé sans sommet source compté deux fois. |
| Caméra | cible, position ECEF, orientation, projection, taille physique, génération | Paramètres finis et volumes de vue valides. |
| Scène | objets, couches ordonnées, sources, révision | Pas de handle GPU. Révision atomiquement visible au rendu et à la sélection. |
| Fragment de rendu | tuile, objet source, origine f64, détail, révision | Peut être remplacé sans changer l’identité métier. |
| Résultat de pointage | objet éventuel, position géodésique, scène/vue, couverture | Résultat périmé ignoré, absence de terrain explicite. |
| Profil d’essai | A/B/C, graine, charge, chemin de caméra, clics et attentes | Même manifeste pour les trois répétitions, contrôle des effectifs. |
| Relevé | horodatage monotone, phase, trame, objets source/visibles/affichés | Horloges corrélées avec la présentation. |
| Rapport | système, versions, passages, critères, mémoire, incidents | Statut par critère atteint, manqué ou non mesuré. |

## États et transitions

Tuile absente → chargement → prête ou erreur. Une erreur peut déclencher une recherche
de parent disponible. Un changement de vue annule l’intérêt du chargement, sans
supprimer les sources. Une tuile prête devient évincée selon son budget de cache.

Pointage demandé → candidats → intersection/absence → publication si scène et vue
correspondent toujours. Survol et sélection sont deux états indépendants.
Un objet sélectionné conserve son identifiant après modification.

## Invariants géographiques

Longitude en degrés normalisée pour stockage, mais conserver le sens du trajet
lors du découpage à l’antiméridien. Latitude dans ±90°, hauteur en mètres WGS84.
Refuser les coordonnées non finies et les anneaux invalides avec une erreur.
Le traitement des pôles et des trous appartient aux tests de référence.
Les données cartésiennes globales sont en f64. L’origine d’une tuile accompagne
tout fragment en f32.
