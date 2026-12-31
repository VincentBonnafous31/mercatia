# Bilan du deuxième essai de rendu

Les trois modes sont disponibles dans les démonstrations autonome et intégrée.
Ils partagent la sélection CPU en WGS84. Le mode géométrique adapte la
subdivision à l’échelle de la vue et écarte les préparations devenues
obsolètes. Les deux modes texturés mettent en cache le rendu par secteur avec
un repli vers une tuile parente. L’hybride ajoute un lot géométrique borné
pour les interactions, sous la couche texturée lorsque celle-ci est disponible.

## Témoin S5 avec capture de présentation

Le [rejeu S5](windows/qualified/s5/report.json) contient neuf passages au
protocole valide et une capture à zéro perte ETW. La cadence est de
59,90 à 59,92 images/s, avec un P95 de 16,70 à 16,71 ms entre images.
Le seuil de 60 images/s reste manqué sur les trois profils. La carte
NVIDIA signale 59 Hz dans la [configuration Windows](windows/qualified/comparison.json).

| Profil | Pointages corrects | Survols sur 60 et clics sur 30 affichés en 100 ms | Délai du détail affiché après l’arrêt |
| --- | ---: | --- | --- |
| B | 270/270 | 14 à 19 et 7 à 9 | 0,870 s sur un passage, détail complet non observé sur deux passages |
| A | 270/270 | 60 et 30 | 0,554 à 0,651 s |
| C | 269/270 | 37 à 42 et 14 à 17 | 1,841 à 2,289 s |

La réactivité passe sur A. Elle échoue sur B et C. En C-2, le survol
planifié à 39,250 s a retourné l’identité 1 581 au lieu de 54 946.

## Géométrie optimisée avec capture de présentation

Le [rapport](windows/qualified/geometry/report.json) couvre les neuf
passages avec zéro perte ETW. Les trois profils manquent le seuil de
cadence de 60 images/s. Le P95 des intervalles reste sous 16,72 ms.

| Profil | Pointages corrects | Images/s | Survols sur 60 et clics sur 30 affichés en 100 ms | Délai du détail affiché après l’arrêt |
| --- | ---: | ---: | --- | --- |
| B | 270/270 | 59,62 à 59,78 | 60 et 30 | 0,340 à 0,361 s |
| A | 270/270 | 59,90 | 60 et 30 | 0,353 à 0,383 s |
| C | 269/270 | 59,92 à 59,93 | 57 à 58 et 28 | 1,553 à 1,715 s |

Le rejeu à 165 Hz sur le même écran confirme que les quatre modes
satisfont le critère de cadence à fréquence supérieure. Les textures
affichent 162,52 à 163,02 images/s sur B et rétablissent le détail en
15 à 18 ms. Un survol échoue sur C. [Bilan à 165 Hz](windows/refresh-165hz/README.md).

## Textures avec capture de présentation

Le [rapport](windows/qualified/textures/report.json) valide 810 pointages
sur 810 et la réactivité des neuf passages. Tous les survols et clics
obtiennent un retour visible en 100 ms. La cadence demeure sous 60
images/s. Le premier passage B dépasse aussi le seuil de 20 ms au P95
sur chacune des quatre tranches de 15 s.

| Profil | Images/s | Délai du détail affiché après l’arrêt | Pic des allocations GPU suivies en navigation |
| --- | ---: | ---: | ---: |
| B | 59,87 à 59,90 | 19,7 à 38,2 ms | 213,05 Mo |
| A | 59,90 à 59,93 | 20,9 à 42,2 ms | 117,44 Mo |
| C | 59,92 | 25,4 à 29,8 ms | 211,16 Mo |

Les textures utilisent 4,16 fois les allocations GPU suivies du mode
géométrique pendant la navigation de B. Ce compteur mesure les
allocations du moteur. La résidence GPU du processus reste indisponible.

## Hybride avec capture de présentation

Le [rapport](windows/qualified/hybrid/report.json) valide aussi 810
pointages sur 810. Tous les gestes reçoivent un retour visible en 100 ms.
Le P95 des intervalles reste sous 16,72 ms sur les neuf passages. La
cadence de 59,90 à 59,92 images/s reste sous le seuil spécifié.

| Profil | Délai du détail affiché après l’arrêt | Pic des allocations GPU suivies en navigation |
| --- | ---: | ---: |
| B | 33,2 à 38,7 ms | 213,02 Mo |
| A | 18,8 à 34,8 ms | 117,46 Mo |
| C | 26,1 à 31,5 ms | 211,23 Mo |

La passe dynamique donne un P95 plus régulier sur les répétitions de B de
ce rejeu. Les mesures de gestes, de retour au détail et d’allocations
GPU restent du même ordre que pour les textures. Les textures assurent
ces résultats avec le cache géographique et la texture d’identifiants.
L’hybride ajoute la préparation et la composition d’un lot géométrique
borné pour les objets interactifs.

## Campagne Windows sans capture de présentation

RTX 5060 Ti, Vulkan, NVIDIA 610.88 et surface physique de 1 920 × 1 080.
Le même exécutable optimisé et les mêmes recettes ont servi à 36 passages
mesurés, avec un échauffement par profil et par mode. Les 3 240 pointages
sont corrects. La modification et la conservation de la sélection sont
validées côté application. Cette campagne utilise une révision du prototype
antérieure aux derniers ajustements visuels des tuiles et du drapage.
[Configuration](windows/application-configuration.json) · [Détail des passages](windows/application-comparison.json).

| Mode | B, délai de soumission du détail | A | C | Pic des allocations GPU suivies durant B |
| --- | ---: | ---: | ---: | ---: |
| S5 | 0,361 à 3,018 s | 0,558 à 0,979 s | 2,612 à 3,092 s | 51,0 Mo |
| Géométrie | 0,310 à 0,334 s | 0,322 à 0,348 s | 1,748 à 1,846 s | 51,2 Mo |
| Textures | 2,66 à 4,27 ms | 2,80 à 2,86 ms | 2,62 à 2,70 ms | 157,6 Mo |
| Hybride | 2,67 à 3,18 ms | 2,87 à 3,11 ms | 2,66 à 2,79 ms | 157,6 Mo |

Le délai du tableau correspond au premier candidat soumis après l’arrêt,
selon la condition de complétude du mode. Le comptage sur B atteint 66 objets
dans les lots géométriques soumis pour S5 et 7 195 pour la géométrie optimisée.
Les textures soumises peuvent comptabiliser 55 000 contributeurs car une
tuile parente couvre une zone plus large que la vue. Certaines contributions
peuvent aussi être masquées ou trop petites pour devenir perceptibles.
La résidence GPU et les temps de présentation ne sont pas mesurés ici.

## Comparaison visuelle hors chronométrage

Sur la vue mondiale de B à 7,25 s, les captures de 1 920 × 1 080 donnent
0 pixel dans la palette témoin pour [S5](windows/witnesses/B-7250-s5.png),
13 142 pour la [géométrie optimisée](windows/witnesses/B-7250-geometry.png)
et 12 265 pour les [textures](windows/witnesses/B-7250-textures.png).
À 29,25 s, on relève 94 870 pixels pour [S5](windows/witnesses/B-29250-s5.png)
et 98 679 pour les [textures](windows/witnesses/B-29250-textures.png).
Le comptage retient les couleurs de la palette à deux unités RVB près.
Il mesure la surface colorée sur l’image et peut compter plusieurs pixels
pour un même objet. Les PNG textures et hybride sont identiques dans
ces deux poses fixes, où aucun geste n’est injecté.

Sur la pose fixe à 58,25 s, la version de campagne laissait huit lots
d’objets en attente après 60 s avec un terrain stabilisé. Le budget des
textures peut maintenant utiliser la mémoire disponible après la fin des
chargements du terrain. Le mode hybride réserve de la place à sa passe
géométrique. Les deux modes ont ensuite atteint le détail complet sur
cette pose avec des caches initialement vides. Les allocations GPU
suivies atteignent 266,55 Mo pour les textures et 262,29 Mo pour l’hybride
sur ce contrôle. [Capture corrigée](windows/closeout/B-58250.png) ·
[Mesures et empreintes](windows/closeout/B-58250-detail.json).
Le [manifeste](windows/witnesses/manifest.json) répertorie les 52 captures et
les deux vues à détail incomplet. Les PNG non classés dans le dépôt
restent disponibles sous `target/002-witnesses`.

## Verdict sur la configuration de référence

Les quatre modes manquent le seuil de cadence. Le tableau indique les
verdicts de réactivité visible et de pointage par profil. Les 36 passages
mesurés sont corrélés et les quatre sessions ETW signalent zéro perte.

| Mode | B, réactivité / pointage | A, réactivité / pointage | C, réactivité / pointage |
| --- | --- | --- | --- |
| S5 | Échec / réussi | Réussi / réussi | Échec / échec |
| Géométrie | Réussi / réussi | Réussi / réussi | Échec / échec |
| Textures | Réussi / réussi | Réussi / réussi | Réussi / réussi |
| Hybride | Réussi / réussi | Réussi / réussi | Réussi / réussi |

Le Product Owner a retenu les textures géographiques comme voie principale
et confirmé le maintien du mode hybride sélectionnable. Le choix et ses
conséquences figurent dans [l’ADR 0003](../../../docs/adr/0003-rendu-geographique.md).

La [liste des tâches](../tasks.md) garde les validations ouvertes. Les
[contrôles](quality.md) détaillent les vérifications GPU et hors connexion.
Le [guide](../quickstart.md) décrit le lancement de la capture qualifiée.

## Vérification finale du pointage sur C

Le rejeu applique la pose planifiée de la caméra durant la trame du geste
pour conserver la correspondance avec le pixel de la recette. Le test
analytique reproduit le mauvais résultat 774 avec la pose tardive de 4 ms
et retrouve la maille 54 957 avec la pose planifiée. Les trois passages
mesurés de chacun des deux modes retenus totalisent 540 pointages corrects
sur 540. Ce rejeu ciblé mesure le pointage côté application. Les chiffres
de présentation du bilan proviennent des campagnes précédentes.
[Textures](windows/closeout/C-textures-report.json) ·
[Hybride](windows/closeout/C-hybrid-report.json).
