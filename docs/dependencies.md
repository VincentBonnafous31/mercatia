# Dépendances du prototype S5

Versions résolues dans Cargo.lock le 2026-12-28, compilateur Rust 1.99.1.
Vérification : métadonnées Cargo et notices des paquets téléchargés.
Les versions proposées ont été conservées pour wgpu/egui malgré des versions
plus récentes ; ce sont celles déjà vérifiées lors de la préparation du poste.

| Dépendance directe | Version | Licence | Usage |
| --- | --- | --- | --- |
| glam | 0.34.4 | MIT OR Apache-2.0 | vecteurs f64 et calcul local |
| earcutr | 0.5.0 | ISC | triangulation de contours avec trous |
| rstar | 0.14.0 | MIT OR Apache-2.0 | index spatial CPU |
| serde | 1.0.230 | MIT OR Apache-2.0 | manifestes typés |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | fichiers JSON locaux |
| image | 0.25.10 | MIT OR Apache-2.0 | PNG uniquement |
| wgpu | 30.0.2 | MIT OR Apache-2.0 | rendu partagé |
| egui, egui-wgpu, eframe | 0.37.0 | MIT OR Apache-2.0 | intégration facultative |
| winit | 0.30.13 | Apache-2.0 | fenêtre autonome |
| pollster | 1.0.3 | MIT OR Apache-2.0 | initialisation synchrone |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT | encodage sûr des tampons |

Les projets sont publiés et documentés ; la compilation vérifie leur compatibilité
avec la chaîne retenue, sans garantir leur maintenance future.
Sources consultées : [glam](https://docs.rs/glam/0.34.4/glam/),
[earcutr](https://docs.rs/earcutr/0.5.0/earcutr/),
[rstar](https://docs.rs/rstar/0.14.0/rstar/).

Les métadonnées transitives contiennent des licences permissives et des choix
multiples. Retenir MIT ou Apache-2.0 lorsque proposés. Les fontes intégrées
epaint_default_fonts ajoutent OFL-1.1 et Ubuntu-font-1.0 ; leurs notices doivent
accompagner une distribution. Les données Unicode ajoutent Unicode-3.0.
Conserver les avis BSD/ISC/Zlib/BSL et les licences des dépendances distribuées.
L’inventaire complet est générable via cargo metadata --locked --offline.
Aucun client HTTP ajouté. La présence d’API système dans une dépendance ne prouve
ni absence ni présence d’une tentative réseau pendant un essai.
