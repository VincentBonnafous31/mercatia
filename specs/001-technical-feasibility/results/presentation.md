# Mesure de la présentation S5

## Windows

PresentMon portable 2.6.1 a été téléchargé depuis la publication officielle.
L’empreinte SHA-256 du binaire correspond à celle publiée. Le premier essai,
ciblé sur `mercatia-demo.exe`, échoue à la création de la session ETW avec
`access denied`. Le compte de session doit disposer du droit de démarrer la
session ETW, par exemple via le groupe **Performance Log Users** ou une
élévation. Les deux exports réalisés après autorisation ont distingué
les affichages et les abandons. Le premier laisse les compteurs de perte
vides, le second les omet. Le collecteur relève ces compteurs via
`ControlTraceW` avant la fermeture de sa propre session.
[Publication PresentMon 2.6.1](https://github.com/GameTechDev/PresentMon/releases/expanded_assets/v2.6.1)

Le journal de la campagne contient un numéro de trame, les bornes du passage
dans la boucle d’interface, et l’association entre la trame et les réponses
affichables. La version instrumentée ajoute des repères reliant l’horloge
monotone à QPC via des lectures UTC encadrées et un témoin visible numéroté
quand le lot correspondant est soumis. Le rejeu court de qualification
a corrélé 5 051 trames, dont 540 présentées et 4 511 abandonnées,
avec dix repères d’horloge et une incertitude maximale de 0,265 ms.
Les trois compteurs de perte ETW étaient à zéro. Les résultats
SC-005 et SC-006 s’appuient sur les passages de 60 s de la campagne.
[Preuves de calibration](windows/calibration)

La capture Windows doit commencer avant le lancement de la campagne et
durer jusqu’à la fermeture de sa fenêtre. Utiliser un nom de session dédié
et conserver l’intégralité du CSV, y compris les présentations abandonnées.
La commande suivante s’exécute dans une session disposant des droits ETW.
Créer le dossier de capture, attendre `etw-ready.json` dans une seconde
console, lancer la campagne dans le sous-dossier `run`, puis créer
`application-closed` dans le dossier de capture une fois la fenêtre fermée.
Utiliser `calibrate-presentation` pour le rejeu court de qualification.

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File fixtures/s5/capture-presentmon.ps1 -Directory target/s5-etw -PresentMon target/s5-tools/PresentMon-2.6.1-x64.exe
```

Après l’arrêt de la capture, placer le CSV et `etw-status.json` dans le
dossier des journaux, puis exécuter `correlate_presentmon.py` et `report`.
Ajouter `--pass B-1` au convertisseur après un rejeu court.
Le convertisseur exige un processus et une chaîne de présentation sans
ambiguïté, des compteurs de perte à zéro, des horloges corrélées et une seule
ligne de capture par trame applicative. La borne d’incertitude retenue est de
2 ms. Le rapport ajoute cette marge aux latences comparées aux seuils.

```text
python fixtures/s5/correlate_presentmon.py target/s5-etw/run target/s5-etw/run/presentmon.csv --etw-status target/s5-etw/run/etw-status.json
cargo run --release --locked --offline -p mercatia-demo -- report --input target/s5-etw/run
```

Les tests synthétiques du lecteur refusent les pertes ETW, les horloges
insuffisamment corrélées et les correspondances manquantes ou multiples.
Le test Rust de qualification vérifie qu’une trame abandonnée ne compte
pas comme image affichée. Les essais synthétiques vérifient l’outil d’analyse.
[Colonnes CSV de PresentMon](https://github.com/GameTechDev/PresentMon/blob/v2.6.1/README-ConsoleApplication.md)
[Compteurs d’une session ETW](https://learn.microsoft.com/en-us/windows/desktop/ETW/event-trace-properties)

## Linux et WSL2

Le candidat pour une session Wayland native est le retour `wp_presentation`
associé à chaque soumission de surface. Il fournit une horloge et un état
`presented` ou `discarded`. La boucle eframe actuelle ne journalise pas ce
retour. En WSLg le serveur Weston passe par le transport RDP vers Windows.
Un retour du compositeur WSLg ne vérifie pas à lui seul l’affichage physique
sur le poste Windows. Les essais WSL2 sont consignés comme diagnostics
d’exécution. Le poste Linux natif et la corrélation de son compositeur restent
à vérifier.
[Protocole Wayland presentation-time](https://wayland.app/protocols/presentation-time)
[Architecture WSLg](https://devblogs.microsoft.com/commandline/wslg-architecture/)
