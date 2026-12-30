# Diagnostics US3 sous Ubuntu WSL2

Ubuntu 26.04.1 LTS, noyau WSL2 6.18.58.1. Le binaire optimisé utilise
Mesa 26.0.8 via OpenGL et l’adaptateur `D3D12 (NVIDIA GeForce RTX 5060 Ti)`.
Le cache est sur le système de fichiers Linux. Les avertissements d’accès
à `/dev/dri` ont été relevés. Les valeurs de résidence GPU restent indisponibles.

Le parcours a été lancé avec les deux transports de fenêtre disponibles.

| Transport | B | A | C |
| --- | --- | --- | --- |
| Wayland | 0 passage valide | 0 passage valide | 0 passage valide |
| XWayland | 0 passage valide | 2 passages valides, 180/180 pointages | 3 passages valides, 250/270 pointages |

Sous Wayland la surface disponible était de 800 × 600 au lancement,
donc chaque passage a été déclaré invalide avant navigation. Sous XWayland,
la même limite a interrompu B et le premier passage mesuré d’A. La surface
a ensuite atteint 1 920 × 1 080. Les passages A-2 et A-3 ont chacun rendu
les 90 identifiants attendus. C-1, C-2 et C-3 en ont rendu 85, 85 et 80.
Les incidents et les allocations suivies figurent dans les rapports
[Wayland](wayland/report.json) et [XWayland](xwayland/report.json).

Les relances de B et A attendent la négociation du viewport avant le
premier passage. Elles ont toutes deux obtenu les 1 920 × 1 080 requis
avec trois répétitions valides. B donne 88/90, 90/90 et 90/90 pointages
conformes. A donne 90/90 sur chaque répétition. Les journaux, les
paramètres et les rapports sont archivés avec [la relance B](xwayland-b/report.json)
et [la relance A](xwayland-a/report.json).

L’examen de WSLg confirme que `wp_presentation` version 1 est annoncé
par Weston et que le modèle de sortie est `rdp`. La mesure qualifiée du
compositeur n’est pas raccordée aux trames de l’exemple intégré. La cadence
et les latences effectives restent non mesurées. Linux natif reste à
vérifier sur une session avec une sortie physique.
[Protocole Wayland presentation-time](https://wayland.app/protocols/presentation-time)
[Architecture WSLg](https://devblogs.microsoft.com/commandline/wslg-architecture/)
