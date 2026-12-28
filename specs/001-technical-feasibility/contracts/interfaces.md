# Contrats proposés — bibliothèque, données et essai

Le nom des types publics sera fixé pendant l’implémentation. Les comportements
ci-dessous constituent le contrat à tester.

## Bibliothèque et adaptateurs

- Le cœur accepte des objets identifiés, des couches ordonnées, des sources locales
  et des commandes de caméra. Il produit une scène préparée CPU et des résultats
  de pointage avec leurs générations. Aucune opération n’ouvre de fenêtre.
- Le moteur reçoit device, queue, formats et dimensions de cible, puis une scène.
  Il conserve les ressources entre trames et expose une texture de sortie
  associée au même device. Une incompatibilité de device ou de format est une erreur.
- L’adaptateur traduit pointeur et clavier en commandes. Il remet à l’hôte les
  événements de survol, de sélection et de couverture manquante. Les coordonnées
  de pointage sont converties des points logiques aux pixels physiques.
- Les erreurs récupérables signalent la ressource et le motif. Aucun panic pour
  fichier absent, taille invalide, coordonnées invalides ou données tronquées.

## Sources locales S5

Schéma de manifeste versionné 1. Champs requis — id, version, tile_scheme,
bounds, levels, tile_size, layers, license, attribution.
Le schéma de tuilage est géographique, niveau zéro de deux colonnes sur une ligne,
puis doublement de chaque dimension par niveau. x croît vers l’est depuis −180°,
y vers le sud depuis +90°. Documenter cette convention dans chaque manifeste.
Ne pas présenter cette arborescence comme compatible avec un standard XYZ existant.

Une entrée de manifeste associe la clé à un chemin relatif dans la racine préparée.
Rejeter tout chemin sortant de cette racine et toute incohérence d’emprise.

Imagerie PNG RGBA. Relief — largeur/hauteur définies dans l’entrée, puis échantillons
f32 little-endian en mètres au-dessus de l’ellipsoïde, rangés du nord au sud,
chaque ligne d’ouest en est, avec nœuds de bord partagés. Une valeur NaN indique
une lacune, jamais zéro. Versionner le format et contrôler exactement la taille.
Les poids d’interpolation bilinéaire des hauteurs font partie du terrain de calcul.

Le jeu de base global peut être synthétique. Les régions de référence possèdent
plusieurs niveaux et des reliefs analytiques. Préparer séparément les références
de position et de projection pour éviter de tester un résultat par sa propre formule.
Les jeux de données permanents restent en lecture seule, le cache dérivé dans
un autre chemin. La purge ne reçoit que la racine du cache.

## Démonstration S5 — interface de commande prévue

Exécutable mercatia-demo avec les sous-commandes suivantes, à implémenter après
validation du plan.

- generate — --output PATH, --seed INTEGER. Produit le jeu synthétique local,
  les profils A/B/C et les références avec leur manifeste.
- run — --data PATH, --cache PATH, --scenario A|B|C, --output PATH.
  Après échauffement, joue trois répétitions avec la scène réinitialisée.
- report — --input PATH. Vérifie la complétude, conserve les erreurs et rend
  le bilan par critère. Une absence de trace d’affichage ne vaut pas réussite.

Le démonstrateur autonome mercatia-standalone accepte --data et --cache.
Les chemins absents produisent une erreur explicite. Aucun téléchargement implicite.

## Formats des résultats

Un manifeste JSON identifie le poste, le profil, les versions et les paramètres.
Un journal JSONL stocke les événements horodatés. Les traces de présentation
système sont conservées dans leur format original avec métadonnées de corrélation.
Le bilan JSON et son rendu lisible distinguent chaque passage et chaque critère.
L’outil retourne un échec si un critère requis est manqué ou non mesuré.
