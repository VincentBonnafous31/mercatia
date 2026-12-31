# Rejeu Windows à 165 Hz

Le 31 décembre 2026, Windows signale 165 Hz sur l’écran principal
à 1 920 × 1 080. Le rejeu utilise la RTX 5060 Ti et la même version
optimisée de Mercatia, le même jeu local et les mêmes recettes B, A et C
que [la campagne de référence](../qualified/README.md).
[Configuration enregistrée](comparison.json).

La qualification courte associe 5 262 trames à la capture, dont
1 485 affichées. Les compteurs ETW indiquent zéro perte et l’incertitude
de la corrélation des horloges atteint 115 µs.
[Preuves de qualification](calibration).

Pour le témoin S5, les neuf passages satisfont le critère de cadence.
Le débit varie entre 163,42 et 164,97 images/s et le P95 des intervalles
reste sous 7,5 ms. B et C échouent aux seuils de retour visible des
gestes. A réussit les gestes et dépasse une fois le seuil d’une seconde
pour le détail après l’arrêt. [Rapport S5](s5/report.json).

La géométrie optimisée satisfait le critère de cadence sur les trois
profils. B atteint 126,80 à 130,65 images/s, avec un P95 de 12,13 ms,
90 retours visibles en 100 ms à chaque passage et un retour au détail
en 408 à 426 ms. Les trois passages de C dépassent deux secondes pour
le détail et comportent chacun un écart de pointage.
[Rapport géométrie](geometry/report.json).

Les textures satisfont les seuils de cadence et de réactivité sur les
neuf passages. B atteint 162,52 à 163,02 images/s et retrouve le détail
en 15 à 18 ms. Un survol échoue dans C-2. Le geste prévu à 32,250 s
est traité 3,152 ms plus tard et renvoie la zone 774, alors que la
recette attend la maille 54 957. Les mêmes identifiants apparaissent
pour ce geste dans un passage S5 et un passage géométrique.
[Rapport textures](textures/report.json).

L’hybride satisfait également les seuils de cadence et de réactivité
sur les neuf passages. B atteint 163,28 à 164,30 images/s et retrouve le
détail en 20 à 24 ms. C présente deux écarts de pointage. Le P95 atteint
12,31 ms sur un passage A, contre 6,10 ms au maximum pour les textures
sur ce profil. Les allocations GPU suivies sur B culminent à 213 Mo
pour les deux modes. [Rapport hybride](hybrid/report.json).

Les quatre modes satisfont le critère de cadence à 165 Hz. Les textures
et l’hybride passent les seuils de réactivité sur les trois profils. Le
pointage sur C reste à expliquer pour les quatre modes. Le rejeu utilise
la pose de caméra au moment du traitement et un pixel calculé pour la
pose à l’instant planifié. Les écarts répétés aux mêmes survols avec
plusieurs modes rendent ce décalage temporel plausible.
Le [bilan de clôture](../../summary.md) rapporte les contrôles ciblés
effectués après ces mesures de présentation.

Les 36 passages ont été corrélés avec zéro perte ETW. Pour le premier
passage A de l’hybride, la marge d’incertitude admettait deux lignes dans
certaines fenêtres de trames voisines. Le convertisseur a retrouvé une
seule correspondance sur la suite continue de trames en conservant toutes
les lignes à l’intérieur de la période mesurée. La corrélation a été
rejouée sur la capture d’origine. [Comparatif](comparison-results.json) ·
[Empreintes des preuves brutes](raw-artifacts-sha256.json).
