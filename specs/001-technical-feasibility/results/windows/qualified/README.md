# Campagne Windows avec présentation qualifiée

Les neuf passages mesurés ont été exécutés à 1 920 × 1 080 sur RTX 5060 Ti,
Vulkan, NVIDIA 610.88. L’application est optimisée. La scène est réinitialisée
à chaque passage après un échauffement pour chaque profil. Le moniteur de
référence est déclaré à 59 Hz pour l’entrée NVIDIA dans
`Win32_VideoController`. PresentMon 2.6.1 a associé les présentations
à chaque journal applicatif. La session ETW a donné zéro événement et zéro
tampon perdus. L’incertitude maximale des neuf corrélations est de
0,276 ms. [Manifeste](manifest.json), [rapport](report.json).

| Profil | Pointages conformes par passage | Images présentées en 60 s | Images/s moyennes | P95 des intervalles |
| --- | --- | --- | --- | --- |
| B | 90/90, 90/90, 90/90 | 3 597, 3 595, 3 597 | 59,950 · 59,917 · 59,950 | 19,442 · 19,786 · 19,940 ms |
| A | 90/90, 90/90, 90/90 | 3 596, 3 596, 3 595 | 59,933 · 59,933 · 59,917 | 21,056 · 20,360 · 18,473 ms |
| C | 90/90, 90/90, 90/90 | 3 596, 3 597, 3 597 | 59,933 · 59,950 · 59,950 | 20,138 · 20,447 · 20,014 ms |

La cadence moyenne manque le seuil de 60 images/s sur les neuf passages.
Les trois passages de B respectent le seuil de 20 ms pour leur P95 global.
A le respecte au troisième passage. Les trois P95 de C dépassent 20 ms.

| Passage B | 0–15 s | 15–30 s | 30–45 s | 45–60 s |
| --- | ---: | ---: | ---: | ---: |
| 1 | 899 / 20,163 ms | 899 / 19,442 ms | 899 / 19,033 ms | 900 / 19,121 ms |
| 2 | 898 / 18,802 ms | 899 / 20,137 ms | 899 / 20,219 ms | 899 / 19,852 ms |
| 3 | 900 / 20,211 ms | 899 / 20,297 ms | 899 / 19,681 ms | 899 / 19,657 ms |

Chaque cellule donne les images effectivement présentées et le P95 des
intervalles dans la tranche.

| Profil | Entrées associées à des soumissions candidates, sur 90 | Présentation du meilleur détail local à l’arrêt |
| --- | --- | --- |
| B | 30 · 29 · 30 | Aucune observée en 5 s sur les trois passages |
| A | 90 · 90 · 90 | 1,570 s · 0,806 s · 1,154 s |
| C | 58 · 61 · 67 | 3,614 s · 4,306 s · 3,513 s |

Pour A, les P95 mesurés des survols et clics vont de 39,434 à 44,149 ms,
sous le seuil de 100 ms. Le retour au détail respecte 1 s au deuxième
passage seulement. B et C ont trop d’entrées sans retour visible associé
pour atteindre 95 %. Le déplacement de la zone témoin et sa sélection
restent corrects sur les neuf passages. Le contrôle des centres en champ
est respecté sur les trois passages d’A.

Les pics d’allocations GPU suivies durant la navigation sont de
50 943 328 octets pour B, 59 018 816 pour A et 61 135 952 pour C.
Les pics du jeu de travail CPU échantillonné sont respectivement de
407 089 152, 423 366 656 et 423 518 208 octets. La résidence GPU reste
indisponible. Les journaux, les correspondances et le CSV sont conservés
en gzip, avec les recettes, le manifeste et les compteurs ETW.
