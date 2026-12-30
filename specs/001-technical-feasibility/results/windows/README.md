# Première campagne US3 sous Windows

La [campagne avec présentation qualifiée](qualified/README.md) fournit
les verdicts Windows de référence. Le présent dossier conserve les
diagnostics de la campagne applicative initiale et les essais ETW partiels.

Windows 11 build 26300, AMD Ryzen 7 7800X3D, 33 346 736 128 octets
de mémoire physique, RTX 5060 Ti, Vulkan, NVIDIA 610.88. Présentation
intégrée à 1 920 × 1 080 pixels physiques, binaire Rust optimisé.
Graine 1 et tuiles synthétiques `3-seed-1`. Le GPU et les limites
configurées sont consignés dans [le manifeste](manifest.json).
Windows rapporte 1 920 × 1 080 et 59 Hz pour l’entrée NVIDIA dans
`Win32_VideoController`, et 60 Hz pour l’entrée Radeon intégrée.
PresentMon fournit les intervalles réels lorsque la trame est corrélée.

Les neuf passages et les trois échauffements ont produit leurs journaux
applicatifs. Les pointages CPU des passages mesurés donnent les résultats
suivants. Les durées de détail concernent les premières soumissions
avec restauration complète pendant les cinq secondes à l’arrêt.

| Profil | Pointages conformes par passage | Soumissions candidates au retour visuel | Restauration du détail soumise |
| --- | --- | --- | --- |
| B | 90/90, 90/90, 90/90 | 29, 30, 26 entrées sur 90 | aucune en 5 s, aucune en 5 s, 3,194 s |
| A | 90/90, 90/90, 90/90 | 90, 90, 90 entrées sur 90 | 1,750 s, 1,571 s, 0,865 s |
| C | 90/90, 88/90, 90/90 | 68, 63, 67 entrées sur 90 | 2,503 s, 2,848 s, 2,773 s |

Les deux écarts de C-2 sont des survols à 36,250 s et 39,250 s.
Au premier, l’objet 132 remplace l’attendu 54951. Au second, l’objet 1581
remplace l’attendu 54946. Les délais observés entre l’instant prescrit et
l’injection sont de 3,3 et 3,6 ms. Les neuf vérifications de déplacement
conservent la sélection 5000 et retrouvent la zone 5000 à sa nouvelle
position. Le seuil des 80 % de chaque catégorie est respecté sur les
trames de navigation d’A.

| Passage B | 0–15 s | 15–30 s | 30–45 s | 45–60 s |
| --- | ---: | ---: | ---: | ---: |
| 1 | 7 762 | 4 849 | 5 724 | 5 544 |
| 2 | 7 681 | 4 832 | 5 907 | 5 747 |
| 3 | 7 688 | 4 918 | 5 827 | 5 180 |

Le tableau compte les soumissions applicatives par tranche. Les différences
de quelques unités avec les totaux de phase viennent de la délimitation
stricte des quatre fenêtres de 15 s. Les pics de ressources GPU suivies
pendant la navigation sont respectivement de 50 943 328, 59 018 816
et 61 135 952 octets pour B, A et C. Les pics résidents CPU échantillonnés
sont de 414 371 840, 425 107 456 et 426 500 096 octets. La résidence GPU
reste indisponible.

Le fichier ETW partiel de 25 s contient 6 494 lignes, dont 1 497 affichées
et 4 997 abandonnées selon PresentMon. L’export de contrôle par défaut
contient 2 751 lignes. Les deux exports omettent les valeurs de perte ETW.
La campagne applicative initiale ne contient pas les repères QPC ajoutés
ensuite. Ces captures ne qualifient donc ni SC-005 ni SC-006.
[Rapport JSON](report.json).

Le dossier conserve les journaux JSONL et les deux CSV bruts compressés
en gzip, les recettes de profil et le manifeste.
