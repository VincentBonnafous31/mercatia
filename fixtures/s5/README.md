# Références des essais S5

Les jeux synthétiques sont générés localement, sans téléchargement. Ils sont
distribués sous MIT OR Apache-2.0, attribution « Mercatia contributors ».
Le manifeste doit conserver la graine, les dimensions et la version du générateur.
Les sources préparées ne sont jamais la racine du cache dérivé.

Références géodésiques : WGS84 a = 6378137 m, 1/f = 298.257223563.
Les points sur les axes ont des coordonnées cartésiennes exactes ; un point
oblique sera vérifié contre une référence calculée indépendamment.
Tolérance des transformations : 1 mm sur références ; 10 cm maximum pour SC-004.
Les conversions écran sont en pixels physiques ; origine en haut à gauche.

Avant tout essai de rendu, conserver : dimensions physiques, caméra, empreintes
des sources, capture attendue et points de contrôle. Tester séparément les
lacunes de hauteur, le repli, les pôles, les trous et les deux sens de
franchissement de l’antiméridien.

SC-005 et SC-006 nécessitent une trace système des présentations effectives,
un identifiant de trame et une corrélation d’horloge documentée. Une soumission
GPU ou un appel present seul n’est pas une preuve d’affichage.
Chaque entrée doit référencer la première trame contenant son effet.
Tracer pertes, trames abandonnées, résidus de corrélation et couverture temporelle.
Toute absence invalide le verdict correspondant. Les valeurs synthétiques
des tests du rapport ne sont jamais des résultats de performance.

Les trois profils ont chacun 5 000 zones de 160 sommets et 50 000 quadrilatères,
soit 1 000 000 sommets source, sans compter deux fois la fermeture.
B est prioritaire et comporte quatre phases de 15 secondes. Trois répétitions
par profil, échauffement séparé, puis 5 secondes de retour au détail.
Les critères complets et le protocole font autorité dans spec.md.

La commande `generate-profile --scenario B --seed 1 --output PATH` de
`mercatia-demo` écrit la recette versionnée avec les positions de caméra et les
attentes de pointage. Exécuter aussi la commande pour A et C avec des fichiers
distincts. Le dossier parent doit exister. Chaque scène complète est reconstruite
en mémoire à partir du profil. Le jeu de tuiles synthétiques reste commun.

Les témoins prennent la place d’objets dans les effectifs prescrits. Les
interactions sont espacées sur les 60 secondes et pointent le centre de la zone
de rendu pendant que la caméra parcourt les témoins. B retrouve le même témoin
au retour sur l’Europe. C pointe un même polygone des deux côtés de
l’antiméridien à l’aller et au retour. Le dernier clic sélectionne la zone
déplacée après l’arrêt.

# Repères de précision US2

`precision.json` fixe dix centres de pixels physiques à 1280 × 720, avec
une caméra verticale à 30 m au-dessus de (0°, 0°) et un champ vertical de 45°.
La surface est l’ellipsoïde WGS84 à hauteur nulle, indépendant du terrain
régional. L’échelle au centre est d’environ 3,45 cm/pixel.

Les valeurs ont été calculées hors Mercatia. Pour chaque pixel `(u, v)`, le
rayon part de `(a + 30, 0, 0)` et suit la direction non normalisée
`(-1, (u - 640) / f, (360 - v) / f)`, avec `f = 360 / tan(22,5°)`.
L’intersection est la plus petite racine positive obtenue en substituant le
rayon dans `(X² + Y²)/a² + Z²/b² = 1`. Les axes valent
`a = 6 378 137 m` et `b = a × (1 − 1/298,257223563)`.
La longitude vient de `atan2(Y, X)`, la latitude de la normale ellipsoïdale
`atan2(Z × a², hypot(X, Y) × b²)`.

Le test `precision.rs` compare le calcul et la position de sélection
séparément aux coordonnées ECEF, sur les axes est et nord du site (Y/Z).
La projection CPU est contrôlée dans l’image, avec une tolérance d’un pixel.
