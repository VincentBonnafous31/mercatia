# Vues témoins — deuxième essai de rendu

Utiliser les recettes archivées du [premier essai](../../specs/001-technical-feasibility/results/windows/qualified/README.md).
Les instants ci-dessous sont relatifs au début de la navigation.
La pose et le pixel sont ceux du geste prescrit dans la recette. Rejouer
ces vues hors des passages chronométrés.

| Profil | Instants (ms) | Identifiants dans le même ordre | Contrôle |
| --- | --- | --- | --- |
| B | 7 250, 29 250, 45 250, 58 250 | 54989, 54956, 54940, 54927 | Globe entier, première région, deuxième région et retour à la première. Vérifier la représentation du repère et relever la couverture du secteur. |
| A | 15 250, 45 250 | 54977, 54932 | Région dense sous deux angles. Vérifier la représentation du repère et la priorité des couches. |
| C | 1 250, 2 250, 44 250, 47 250 | 4999 à chaque instant | Observer le corridor de part et d’autre de l’antiméridien à l’aller et au retour. Vérifier la continuité et la même identité. |

Pour B, rejouer en plus la transition de 15 000 à 29 000 ms en tenant un
enfant en attente après disponibilité de son parent. Comparer les
captures avant et après publication à la même pose. Vérifier que le
quadrant conserve sa couverture et que l’enfant prêt remplace uniquement
sa portion du parent.

Pour chaque profil, fixer la pose stationnaire à 60 000 ms. La référence
est la scène complète à cette pose, préparée à son niveau local cible,
avec tous les secteurs requis résolus ou vides validés. Générer la
référence hors chronométrage sans demander de repli ni appliquer le budget
de navigation. La contrôler avec la scène source, les repères prescrits à
la fin du parcours et les tests US2 avant de la figer pour la campagne.
Conserver aussi les captures avant et après déplacement du témoin 5000.

Réutiliser les [repères US2](../../specs/001-technical-feasibility/results/us2.md)
pour la crête oblique, l’occultation, le trou, le pôle et l’ordre des
couches. Pour les captures de couverture, distinguer un repère vérifié
sur l’image, un repère masqué par le relief et un repère visuellement
indiscernable à cette échelle.
