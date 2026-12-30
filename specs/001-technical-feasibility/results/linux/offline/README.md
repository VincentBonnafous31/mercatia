# Traces de démarrage hors connexion

Les fichiers gzip conservent les traces réseau strace des deux présentations
avec caches vide et alimenté. Le test a utilisé le jeu `3-seed-1`, la vue à
l’antiméridien `180,10,80000,0,0` et une limite de 120 trames par fenêtre.
Les deux listes d’empreintes des sources ont été comparées avec `cmp`.

| Présentation et cache | Appels AF_INET et AF_INET6 | Fichiers présents dans le cache |
| --- | ---: | ---: |
| Autonome, vide | 0 | 164 |
| Autonome, alimenté | 0 | 229 |
| Intégrée, vide | 0 | 190 |
| Intégrée, alimenté | 0 | 229 |

Les commandes utilisent `strace -f -e trace=network`. La comparaison
couvre 3 607 fichiers préparés. Le cache est extérieur au jeu préparé.
