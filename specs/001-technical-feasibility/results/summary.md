# Bilan de faisabilité S5

## Verdict

La campagne Windows qualifiée retrouve les 810 identifiants attendus.
Le débit présenté atteint de 59,92 à 59,95 images/s, sous le seuil de 60,
et les trois profils échouent au critère de réactivité. **S5 ne passe
pas sur la configuration de référence.** Les mesures Linux natives et
la validation hors connexion complète restent ouvertes.

| Critère | État observé |
| --- | --- |
| SC-001 | Non concluant. Démarrage et cache testés, sources préservées. L’observation réseau Windows et le parcours complet sur Linux natif restent ouverts. |
| SC-002 | Atteint sur les scènes de contrôle. Écart maximal de 0,471 pixel sur la crête et vérifications des raccords, trous et occultations. |
| SC-003 | US2 passe dans les deux fenêtres Windows. Les trois profils passent sur les neuf répétitions de référence Windows. Le premier essai Windows de C avait deux écarts et les essais C sous WSL2 en montrent encore. |
| SC-004 | Atteint sur les repères indépendants US2. Maximum horizontal de 2,442 cm pour le pointage des fenêtres Windows et 8 nm pour le calcul ECEF. |
| SC-005 | Manqué sur les neuf passages Windows. Le débit présenté est de 59,92 à 59,95 images/s. Le P95 des intervalles de B est inférieur à 20 ms sur les trois passages complets. |
| SC-006 | Manqué sur chacun des trois profils Windows. B et C n’atteignent pas 95 % de retours visibles. A atteint les seuils de latence des gestes mais dépasse 1 s de restauration sur deux des trois passages. |
| SC-007 | Les neuf passages Windows, la trace de présentation qualifiée par passage, les tranches de B, les allocations et les incidents sont conservés. La résidence GPU indisponible est explicitée. |

Les limites de la preuve hors connexion et des contrôles US2 sont décrites
dans [US1](us1.md) et [US2](us2.md). Les captures de présentation brutes et
les conditions de qualification sont décrites dans
[le bilan de présentation](presentation.md).

## Verdict en charge par profil

| Profil Windows | Identités et modification | Présentation |
| --- | --- | --- |
| B, mondial | 270 pointages conformes sur 270. Zone 5000 déplacée et sélection conservée sur les trois passages. | 59,92–59,95 images/s, jusqu’à 30 retours candidats sur 90 et aucun détail complet affiché dans les 5 s d’arrêt. |
| A, régional | 270 sur 270. Seuil des 80 % de chaque catégorie en champ respecté sur les trames observées. | 59,92–59,93 images/s. Retour au détail entre 0,806 et 1,570 s, avec un seul passage sous 1 s. |
| C, corridors | 270 sur 270. La modification et la conservation de la sélection passent sur les trois passages. | 59,93–59,95 images/s. Retour au détail entre 3,513 et 4,306 s, et 58 à 67 retours candidats sur 90. |

Les journaux, les allocations suivies, les mesures résidentes disponibles
et les limites sont archivés dans [les résultats Windows qualifiés](windows/qualified/README.md).
Ubuntu WSL2 fournit une deuxième validation de compilation et des diagnostics
graphiques. Les passages XWayland à 1 920 × 1 080 aboutissent à 268/270
pointages pour B, 270/270 pour A et 250/270 pour C. Les essais Wayland
ont été bloqués par la résolution. Une session Linux native reste nécessaire
pour qualifier la présentation sur cette plateforme.
[Diagnostics WSL2](linux/README.md), [contrôles de qualité](quality.md).
