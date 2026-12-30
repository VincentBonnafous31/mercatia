# US2 — Drapage et sélection

Scène synthétique `3-seed-1`. Les résultats ci-dessous concernent cette scène
de contrôle et les dix repères analytiques, sans charge massive.

## Contrôles CPU

- Géométrie. Franchissements successifs dans les deux sens, sommets à ±180°,
  segment sur la limite, polygone troué et cercles aux deux pôles testés.
- Pointage. La ligne 7 et le polygone 6 répondent des deux côtés de
  l’antiméridien. Le survol de la ligne laisse le polygone sélectionné.
  Le clic dans le trou désélectionne. Le déplacement d’une zone libère
  l’ancien emplacement et conserve l’identifiant, la sélection et la voisine.
  Le rejeu par `Globe::point` sur les tuiles synthétiques chargées vérifie
  aussi les positions de la capture à l’antiméridien.

| Pixel physique | Geste | Objet pointé | Sélection après le geste |
| --- | --- | ---: | ---: |
| (560, 360) | Clic | 6 | 6 |
| (720, 360) | Survol | 6 | 6 |
| (540, 264) | Survol | 7 | 6 |
| (640, 360) | Clic dans le trou | Aucun | Aucune |

- Précision. Dix positions indépendantes de `fixtures/s5/precision.json`
  à 0,03452 m/pixel. Erreurs maximales horizontales de 0,000000008 m
  pour le calcul ECEF et de 0,000017113 m pour le pointage au sol.
  Écart de projection CPU maximal de 0,000000229 pixel. Le test utilise
  une surface analytique à hauteur nulle. Ces résultats ne mesurent pas
  l’erreur de rasterisation ni l’effet d’un terrain échantillonné.

## Captures GPU hors écran

Profil debug, wgpu 30.0.2, 1280 × 720, NVIDIA GeForce RTX 5060 Ti.
Windows utilise Vulkan avec le pilote 610.88. Ubuntu WSL2 utilise
Mesa 26.0.8 via OpenGL sur D3D12, avec le cache sur le disque Linux et le
contournement documenté dans [implementation.md](implementation.md).

| Vue | Tuiles visibles, deux plateformes | Contrôles GPU réussis |
| --- | ---: | --- |
| Région | 428 | Cinq couleurs d’objet, dont 36 pixels pour le point sur chaque plateforme |
| Antiméridien | 446 | Ligne et polygone dans les deux moitiés, centre du trou vide |
| Pôle Nord | 299 | Objet 8 présent, aucun trou dans le rectangle intérieur vérifié |

Avant le changement de condition d’arrêt, la vue régionale pouvait produire
une image de terrain seule. Les trois vues témoins attendent désormais les
lots des objets attendus. La suite GPU vérifie ensuite leurs pixels.

Au pôle, une sonde CPU temporaire a comparé les deux maillages sur les
rayons des pixels manquants. Sur les huit pixels sondés, l’objet polygonal
passait de 9,5 à 18,9 cm derrière le terrain. Les longs triangles du drapage
suivaient des cordes qui descendaient sous les triangles du terrain à
certains endroits. Le plafond des arêtes drapées est ramené à 1 024 m.
Le test de profondeur et les données de sélection conservent leurs réglages.

Sur Windows, le test de régression a compté 147 trous avant correction,
deux avec un plafond intermédiaire de 2 048 m et zéro avec le plafond
retenu. WSL2 donne aussi zéro trou. Le rectangle contrôlé va de (510, 211)
inclus à (770, 472) exclu. La mémoire GPU suivie dans cette vue passe de
31 932 304 à 46 690 896 octets. Les vues régionale et antiméridien gardent
les mêmes compteurs et les mêmes pixels témoins sur chaque plateforme.
Ce coût doit être réévalué en charge. La correction est vérifiée sur la
vue polaire de contrôle.

Captures locales sous `target/us2/` pour Windows et sous
`target/dateline-regression/` pour WSL2. Nom de base `capture.png` pour
l’antiméridien, `capture-region.png` pour la région et `capture-pole.png`
pour le pôle dans le dossier du test.

```text
cargo test --locked --offline -p mercatia-core --test precision -- --nocapture
cargo test --locked --offline -p mercatia-demo --test snapshot -- --ignored --nocapture
```

Le test GPU accepte `MERCATIA_SNAPSHOT_CACHE`. Sous WSL2, pointer cette
variable vers un dossier du système de fichiers Linux, en plus des réglages
graphiques décrits dans le journal.

## Crête oblique et précision raster

Le test `oblique.rs` utilise une crête nord-sud de 700 m, formée par deux
rampes linéaires dont les changements de pente coïncident avec les nœuds
de la grille. La caméra regarde vers l’est, inclinée de 60° depuis la
verticale. La ligne et le polygone franchissent la crête. Les pixels
attendus sont calculés indépendamment, à partir de l’ellipsoïde WGS84
et d’une projection perspective à 45°.

Avant correction, le terrain traversait par endroits l’intérieur du
polygone visible à cause du recouvrement presque coplanaire des deux
maillages. Le rendu des objets utilise désormais un dégagement radial
de 1 cm pour absorber ces petits écarts. La géométrie source et
l’intersection de sélection au sol conservent leurs coordonnées.

Sous Windows et WSL2, le plus grand écart horizontal mesuré est de 0,471 pixel
sur 18 contrôles répartis entre les deux bords du polygone et l’axe
de la ligne. Le rectangle intérieur contrôlé est plein. Deux témoins à
l’arrière de la crête sont visibles quand le terrain est désactivé,
masqués quand il est rétabli, et non sélectionnables.

Le test `precision_render.rs` place des quadrilatères centrés sur les
dix repères indépendants de `precision.json`. À 3,45 cm/pixel, le
barycentre des pixels de chaque repère tombe sur le pixel attendu sous
Windows et WSL2. L’écart mesuré de 0,000 pixel est limité par la grille de
rasterisation. Les erreurs de géodésie et de sélection sont mesurées
séparément dans la section CPU.

Les trois captures de non-régression, le formatage, Clippy strict et les
tests du workspace sont passés sur Windows et WSL2. Les preuves GPU sont
`target/us2/oblique-ridge.png` et `target/us2/precision-nadir.png`.

```text
cargo test --locked --offline -p mercatia-demo --test oblique --test precision_render --test snapshot -- --ignored --nocapture
```

## Présentations et verdict

La fenêtre autonome dessine les lots du même moteur et affiche les identifiants
de survol et de sélection dans son titre. Le clic est distingué d’un glissement.
Les raccourcis 1, 2 et 3 ouvrent les mêmes vues que les boutons intégrés.
L’option `--focus region|dateline|pole` permet aussi de démarrer sur une vue
de contrôle. Les deux présentations ont démarré et rendu 360 trames sous Windows.
Le rejeu Windows dans la fenêtre autonome au premier plan a reproduit la
séquence du tableau après chargement du terrain. Le titre a confirmé le
survol du polygone des deux côtés, la sélection 6 conservée pendant le
survol du trou et de la ligne 7, puis la désélection au clic dans le trou.
Le même parcours a été rejoué dans la fenêtre intégrée avec les coordonnées
adaptées à la zone de globe, en dessous des commandes. La capture
`target/us2/integrated-hover-line.png` montre le survol 7 et la sélection 6
simultanés. La capture `target/us2/integrated-cleared.png` montre les deux
champs vides après le clic dans le trou. Le rejeu par fenêtre a été effectué
sous Windows.

## Priorité des couches superposées

La scène `fixtures/s5/overlap.json` réutilise le terrain synthétique de
l’antiméridien. Le polygone 6 sert de fond. Les polygones 7 et 8 dans la
couche supérieure le recouvrent chacun sur une partie. Un quatrième
polygone est placé sur la face opposée du globe.

Le test hors écran a reproduit 399 pixels du fond à la place du
polygone 7, sur les 1 800 pixels contrôlés à l’intérieur de ce dernier
sous Windows/Vulkan. Les deux maillages drapés, triangulés séparément,
étaient presque à la même profondeur et le fond pouvait masquer
localement la couche supérieure.

La passe des objets teste désormais la profondeur du terrain sans
écrire dans ce tampon. L’ordre de dessin des couches donne la priorité
à la couche supérieure et la crête continue de masquer les fragments
situés derrière elle. Le test vérifie les intérieurs des trois
polygones visibles, sans erreur après correction sous Windows et WSL2.
Le test de crête, les dix contrôles de précision et les trois captures
de non-régression passent sur ces deux plateformes. Le formatage,
Clippy strict et les tests du workspace passent également.
Les captures comparatives sont conservées sous
`target/us2/overlap-before.png` et `target/us2/overlap-after-windows.png`.

```text
cargo test --locked --offline -p mercatia-demo --test overlap -- --ignored --nocapture
```

Le test crée une copie indépendante du jeu synthétique dans
`target/overlap-regression/data` et y installe la scène de superposition.
Cette copie est utilisable avec les deux fenêtres sans modifier le jeu
des autres essais.

Le parcours Windows a donné les mêmes états dans les deux fenêtres.
Les coordonnées de la fenêtre intégrée incluent son bandeau de commandes.

| Action | Autonome (1280 × 720) | Intégrée (1280 × 800) | Survol | Sélection |
| --- | --- | --- | ---: | ---: |
| Survol du fond visible | (560, 360) | (560, 432) | 6 | Aucune |
| Clic dans la superposition | (640, 360) | (640, 432) | 7 | 7 |
| Survol de la zone voisine | (725, 360) | (725, 432) | 8 | 7 |
| Clic hors des objets | (640, 460) | (640, 530) | Aucun | Aucune |

Les captures `target/us2/standalone-overlap-neighbor.png` et
`target/us2/integrated-overlap-neighbor.png` montrent le polygone 7
sélectionné en rose et le polygone 8 survolé en jaune clair.

## T028 — Validation dans les deux fenêtres

Rejeu Windows sur RTX 5060 Ti, profil debug, zone de globe de 1280 × 720
pixels physiques dans les deux fenêtres. Le script clique dans la fenêtre
au premier plan et relève le résultat renvoyé par chaque présentation.
Le mode de validation de la fenêtre intégrée affiche les diagnostics
dans la barre de commandes pour garder une zone de globe de taille fixe.

| Scène | Présentation | Pointages conformes | Écart raster maximal | Erreur horizontale de pointage maximale | Preuves |
| --- | --- | ---: | ---: | ---: | --- |
| Crête | Autonome | 4/4 | 0,471 px | — | [Capture annotée](t028/ridge-standalone-annotated.svg), [pointages](t028/ridge-standalone-picks.csv) |
| Crête | Intégrée | 4/4 | 0,471 px | — | [Capture annotée](t028/ridge-integrated-annotated.svg), [pointages](t028/ridge-integrated-picks.csv) |
| Précision | Autonome | 10/10 | 0,000 px | 2,442 cm | [Capture annotée](t028/precision-standalone-annotated.svg), [pointages](t028/precision-standalone-picks.csv) |
| Précision | Intégrée | 10/10 | 0,000 px | 2,442 cm | [Capture annotée](t028/precision-integrated-annotated.svg), [pointages](t028/precision-integrated-picks.csv) |

Sur la crête, les 18 repères contrôlent les deux bords du polygone et
l’axe de la ligne. Les clics à (639, 539) et (343, 539) désignent les
objets 1 et 2. À (478, 229) et (963, 229), le terrain masque les objets
arrière et le pointage aboutit sur le versant proche, sans objet.

Pour la précision, la caméra est verticale à 30 m, à 3,45 cm/pixel.
Le barycentre raster est évalué sur la grille de pixels. L’erreur de
pointage compare la position retournée au repère indépendant situé
au centre du pixel cliqué. La position du curseur Windows est entière,
ce qui introduit ici un décalage d’un demi-pixel par axe. Le test
analytique du calcul ECEF, mesuré séparément, donne au plus 8 nm.
Voir les [mesures récapitulatives](t028/results.csv).

- **SC-002** passe sur les vues témoins. Le seuil de 1 pixel est respecté
  dans les deux fenêtres et les régressions GPU vérifient les raccords,
  le trou à l’antiméridien et l’occultation.
- **SC-003, volet US2** passe dans les deux fenêtres. Les passages de
  l’antiméridien et le test de superposition complètent les nouveaux
  pointages. La molette conserve la sélection 6. La largeur du polygone
  sélectionné passe de 238 à 268 pixels dans l’autonome, de 244 à 264 pixels
  dans l’intégrée. Le clic dans le trou désélectionne. Captures du zoom
  sous `target/us2/standalone-zoomed.png` et `target/us2/integrated-zoomed.png`.
  Le verdict complet de SC-003 reste lié aux trois profils de charge US3,
  dont les interactions et le déplacement de zone en charge.
- **SC-004** passe. Les erreurs maximales de calcul et de pointage
  sont chacune inférieures à 10 cm.

Pour reproduire depuis la racine, utiliser Python 3, Windows PowerShell,
un bureau visible à 100 % et deux dossiers de données vides à la génération.
Laisser la fenêtre au premier plan pendant chaque rejeu.

```powershell
python fixtures/s5/generate_us2_validation.py ridge target/us2/t028/ridge
python fixtures/s5/generate_us2_validation.py precision target/us2/t028/precision
cargo build --locked --offline -p mercatia-standalone -p mercatia-demo
foreach ($mercatiaCase in @('ridge','precision')) {
    foreach ($mercatiaHost in @('standalone','integrated')) {
        powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File fixtures/s5/replay-us2.ps1 -Case $mercatiaCase -HostKind $mercatiaHost
        if ($LASTEXITCODE -ne 0) { throw 'US2 replay failed' }
    }
}
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File fixtures/s5/check-us2-replay.ps1
```

Les manifestes des jeux utilisés ont pour empreintes SHA-256
`8331FC0070C9CA7D248A0E688F72667F979278E4153B3273E8CE20443FD44C1D` (crête)
et `FF3D6D0BC8E9A191AC00D15E8CB26E618532A197C8E2ADD510FB5C17F5450D80` (précision).
Les PNG bruts et les journaux de rejeu sont dans `target/us2/t028`.

## Préparation des lots en arrière-plan

Un travailleur CPU par globe prépare le drapage et les lots. Il ne traite
qu’une demande à la fois. La boucle de rendu conserve les derniers lots
publiés et rejette tout résultat dont la caméra, la scène d’objets ou le
terrain ont changé. Une fois la préparation disponible, seuls les lots
modifiés ou supprimés sont signalés au moteur. Les fragments conservent
la profondeur maximale de subdivision effectivement utilisée.

Sur la scène polaire `3-seed-1` sous Windows, une sonde temporaire a mesuré
3,43 s pour préparer directement les 393 216 sommets. Sur le même terrain,
l’appel par image qui programme ou relève la préparation a pris au plus
95 µs dans ce passage debug. Cette mesure isole l’appel CPU et exclut le
chargement du terrain, les transferts GPU et la présentation. Le calcul
continue de prendre plusieurs secondes en arrière-plan. Un travail déjà
lancé se termine avant le suivant, même si sa sortie est devenue périmée.

Les tests vérifient le rejet d’un résultat périmé, la publication des
retraits et le détail réel des fragments. Le formatage, Clippy, les tests
du workspace et les contrôles GPU passent sous Windows et WSL2. Le rejeu
des superpositions a également réussi dans les deux fenêtres Windows
après initialisation et chargement de la vue. Le délai de retour au
meilleur détail et le coût des transferts restent à mesurer en charge
dans US3.
