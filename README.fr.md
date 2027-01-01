# Halo

[English](README.md)

Halo est une application Windows gratuite et open source. Elle ajoute une encoche à votre écran, avec votre musique, vos tâches et vos fichiers. Elle apporte aussi les captures d'écran, la recherche, la traduction, un coffre chiffré et une application de notes.

Pas de compte, pas de publicité, pas de statistiques d'usage. Une nouvelle copie dit seulement une fois qu'elle a été installée, sans rien qui identifie votre PC. S'il plante, Halo envoie un petit rapport technique, que vous pouvez éteindre.

[Site](https://halo.araylab.com) · [Documentation](https://halo.araylab.com/docs/) · [Nouveautés](CHANGELOG.md) (en anglais)

![L'encoche ouverte, avec la pochette, le titre et les commandes de la chanson en cours](server/site/static/img/fr/notch-media.webp)

## Ce que fait Halo

**L'encoche.** Elle reste petite tant que vous ne passez pas la souris dessus. Elle peut occuper douze places, le long de tous les bords de l'écran, et montre autant d'icônes que vous voulez ; passez la souris dessus pour voir leur nom et leur raccourci. Elle se ferme dès que la souris part, ou d'un clic. Vous pouvez aussi la désactiver et garder seulement les outils et leurs raccourcis.

**Musique.** La pochette, les commandes, un bouton stop, les paroles et un volume pour chaque application. Halo suit Spotify, les navigateurs et tous les lecteurs que Windows reconnaît. Les playlists jouent la musique rangée sur votre PC.

**Tâches et concentration.** Une liste de tâches, des sessions de concentration, un minuteur et, si vous l'activez, un résumé du temps passé dans chaque application.

![La page Productivité, avec la liste des tâches et la session de concentration](server/site/static/img/fr/app-productivity.webp)

**Fichiers et presse-papiers.** Déposez des fichiers sur l'encoche et reprenez-les dans une autre fenêtre. Un historique du presse-papiers peut être activé, chiffré si vous le voulez.

**Captures et images.** Capturez une zone, enregistrez une vidéo ou du son, prélevez une couleur, convertissez des images en WebP, JPEG, PNG ou AVIF, et secouez la souris pour retrouver le pointeur. Tout est rangé dans `Documents\Halo`.

**Recherche et texte.** Trouvez applications, fichiers et calculs depuis une seule barre. Tapez les accents en gardant une lettre enfoncée. Traduisez le texte sélectionné sur votre PC, sans l'envoyer. La barre peut aussi interroger une IA, avec votre propre clé. Tapez `/mop` pour bloquer le clavier et la souris le temps de les nettoyer.

**Coffre.** Des fichiers chiffrés, noms compris. Sans le mot de passe ou la clé de récupération, personne ne peut les ouvrir.

**Réseau et PC.** Les données utilisées par chaque application, les mots de passe Wi-Fi enregistrés, le processeur, la mémoire, la batterie et les appareils Bluetooth. Limiter le débit d'une application demande les droits d'administrateur et [WinDivert](https://github.com/basil00/WinDivert), que Halo ne fournit pas.

**Notes.** Halo notes s'installe avec Halo et s'ouvre dans sa propre fenêtre. Vos notes sont des fichiers, dans un dossier de votre PC. La même IA peut les corriger, les résumer ou les traduire quand vous le demandez.

![L'onglet Halo de l'encoche, avec les tâches du jour et l'état du PC](server/site/static/img/fr/notch-halo.webp)

### Raccourcis

| Raccourci | Effet |
| --- | --- |
| `Alt+Espace` | Rechercher |
| `Ctrl+Alt+S` | Capturer une zone |
| `Ctrl+Alt+R` | Démarrer ou arrêter une vidéo |
| `Ctrl+Alt+C` | Prélever une couleur |
| `Ctrl+Alt+V` | Ouvrir le presse-papiers dans l'encoche |
| `Ctrl+Alt+H` | Ouvrir les outils |
| `Maj` deux fois | Traduire le texte sélectionné |
| `Ctrl+Alt+Maj+I` | Cacher l'encoche des captures et du partage d'écran |

Toutes les autres pages et tous les autres outils ont aussi le leur, avec `Ctrl+Alt+Maj` et une lettre ou un chiffre : voyez [la liste complète](https://halo.araylab.com/docs/raccourcis). Pour en changer un, cliquez dessus et appuyez sur d'autres touches.

## Installer

Il vous faut Windows 11, ou Windows 10 version 2004 ou plus récente, sur un PC 64 bits (x64).

Téléchargez l'installateur sur [halo.araylab.com](https://halo.araylab.com). Halo se met ensuite à jour tout seul. Windows affichera peut-être un avertissement, car le projet n'a pas de certificat payant. Le [guide d'installation](https://halo.araylab.com/docs/installer) explique comment vérifier le fichier.

### Et aussi

- Encoche : météo, calendrier, vue de la caméra, réglages rapides du Wi-Fi, du Bluetooth, de la luminosité et de l'éclairage nocturne, gestes, verre liquide et îlot flottant.
- Son : choix de la sortie, un curseur de volume par application, bruits de fond avec le minuteur.
- PC : profils de performance, limites de vos abonnements IA, un point quand le micro ou la caméra sert.
- 17 langues.

## Vie privée

Vos données restent sur votre PC. Certaines fonctions interrogent un service en ligne : la météo, les paroles, les pochettes, les vidéos de fond, les réponses de l'IA et les mises à jour. La [politique de confidentialité](docs/PRIVACY_POLICY.md) (en anglais) les cite toutes, avec ce qu'elles envoient et si elles sont actives au départ. Un seul réglage, « Mode strictement local », les coupe toutes dans Halo. Halo notes a ses propres réglages.

## Compiler

La compilation se fait sous Windows, avec :

- [Rust](https://rustup.rs), 1.100 ou plus récent. Le dossier `notes` fixe sa propre version, que rustup installe.
- Visual Studio 2022 ou ses Build Tools, avec « Développement Desktop en C++ », le SDK Windows et les outils CMake.

Pour compiler Halo et le lancer :

```powershell
.\scripts\r.ps1
```

Pour créer l'installateur :

```powershell
.\scripts\b.ps1
```

Ce script compile Halo, Halo notes et le moteur de traduction, télécharge les bibliothèques d'apprentissage automatique et NSIS s'ils manquent, puis écrit `installers\Halo-Setup.exe`. Sous Linux, `scripts/build-release.sh` produit le même installateur avec Docker : voir [Building on Linux](docs/BUILD_ON_LINUX.md). Le manifeste de mise à jour n'est signé que si vous avez la clé privée du projet.

`.\scripts\t.ps1` lance les tests, et `.\scripts\f.ps1 -Clippy` vérifie le format et le code.

| Dossier | Contenu |
| --- | --- |
| `rust` | Halo. Les crates `vnotch-*` contiennent l'encoche et ses réglages, les crates `halo-*` les outils |
| `notes` | Halo notes |
| `Locales` | Traductions de l'encoche et des réglages |
| `Tools/TranslationRuntime` | Moteur de traduction |
| `server` | Site et flux de mise à jour |
| `docs` | Politiques, mentions et notes techniques |

## Aide

Signalez un problème ou proposez une idée dans [les issues](https://github.com/andritianaa/halo/issues). Pour un problème de sécurité, suivez [SECURITY.md](SECURITY.md).

## Licence

Vous pouvez utiliser, copier, modifier, partager et vendre Halo. Gardez la licence et les mentions des auteurs avec vos copies.

Halo est sous [licence Apache 2.0](LICENSE), et Halo notes sous [licence MIT](notes/LICENSE). [NOTICE](NOTICE) et les [mentions des tiers](docs/THIRD_PARTY_NOTICES.md) listent ce que Halo contient du travail des autres.
