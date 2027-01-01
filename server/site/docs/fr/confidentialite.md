menu: Confidentialité
title: Politique de confidentialité
lead: Pas de compte, pas de publicité, pas de statistiques. Vos données restent sur votre PC, et voici les seuls cas où quelque chose en sort.

## En bref

Halo ne mesure pas ce que vous faites. S’il plante, il envoie un petit rapport, que vous pouvez éteindre. Certaines fonctions interrogent un service en ligne ; les principales sont dans le tableau plus bas. Le « Mode strictement local », dans Sécurité puis Confidentialité, les coupe d’un coup dans Halo. Cette page date du 31 décembre 2026.

## Ce qui reste sur votre PC

- Vos réglages, vos tâches, vos notes et vos captures.
- Le presse-papiers de l’encoche : ce que vous copiez y reste 30 jours au départ. Vous pouvez changer cette durée ou l’éteindre.
- L’historique du presse-papiers et le suivi d’activité, éteints au départ. Halo n’enregistre jamais ce que vous tapez.
- Le coffre-fort, chiffré avec votre mot de passe. Nous ne pouvons pas l’ouvrir.
- Un journal technique, qui aide à comprendre une panne. Il peut contenir des titres de morceaux ou de fenêtres. Il n’est jamais envoyé, et vous pouvez l’effacer ou l’éteindre.

## Ce que Halo envoie

Comme pour toute page web, le service interrogé voit votre adresse IP.

| Fonction | Au départ | Ce qui est envoyé | À qui |
| Mises à jour | Allumé | Rien sur vous | halo.araylab.com, ou GitHub |
| Rapports de plantage | Allumé | La version, l’endroit dans le code et la version de Windows, après un plantage | halo.araylab.com |
| Nouvelle installation | Allumé | Le mot « installed », une seule fois | halo.araylab.com |
| Pochettes | Allumé | Le titre et l’artiste, ou le lien du morceau | YouTube, SoundCloud, Spotify |
| Paroles | Allumé | Le titre, l’artiste, l’album et la durée | Des services de paroles, comme LRCLIB, Musixmatch ou Genius |
| Sous-titres | Allumé | L’identifiant de la vidéo | YouTube |
| Vidéos d’ambiance | Allumé | Le titre, l’artiste et le lien du morceau | Spotify, Musixmatch, canvasdownloader.com |
| Météo | Éteint | Votre adresse IP ou la ville que vous tapez | ipwho.is, Open-Meteo |
| IA de la recherche et de Halo notes | Avec votre clé | Votre message et la conversation, ou le texte de la note, et la clé | Le fournisseur que vous avez choisi |
| Listes de modèles IA | Avec votre clé | La clé, une fois par jour | Le même fournisseur |
| Conversion de monnaies | À la demande | Les deux monnaies, pas la somme | frankfurter.dev |
| Modèles de traduction | À la demande | Une demande de téléchargement, jamais votre texte | Hugging Face, NuGet |

La liste complète, service par service, est [avec le code](https://github.com/andritianaa/halo/blob/main/docs/PRIVACY_POLICY.md).

## Les rapports de plantage

Quand Halo ou Halo notes plante, un petit rapport part au démarrage suivant. Il dit quelle version a planté, où dans le code, quand et sur quelle version de Windows. Il ne contient jamais vos notes, vos fichiers, votre nom ni un numéro qui identifie votre PC. Le serveur n’y note pas votre adresse IP et efface les rapports après 90 jours.

Pour l’éteindre, ouvrez Sécurité, puis Confidentialité. Ce choix vaut aussi pour Halo notes. Les rapports restent lisibles sur votre PC, dans `%APPDATA%\Halo\crashes`.

## Halo notes

Halo notes marche sans connexion et sans compte. Il va en ligne si une note montre une image du web, si vous choisissez une police à télécharger, si vous ouvrez un lien ou si vous demandez quelque chose à l’IA.

## Ce site

- **Aucune mesure d’audience,** aucune publicité, rien de chargé depuis un autre site.
- **Un seul cookie,** posé quand vous choisissez une langue. Il ne contient que cette langue et dure un an.
- **Le journal du serveur** note l’adresse IP, la date, la page et le navigateur, pour la sécurité et les pannes. Il est effacé après environ deux semaines. Le petit compteur en bas du site additionne les téléchargements de l’installeur, lus dans ce journal et sur GitHub. Il ne garde que le nombre de chaque jour, jamais une adresse. Il indique aussi le nombre d’installations : au premier démarrage, chaque copie de Halo envoie une seule fois le mot « installed », sans rien qui identifie votre PC, et le serveur n’ajoute que 1 au total. Éteindre les rapports de plantage ou allumer le « Mode strictement local » dans les 15 secondes qui suivent le premier démarrage l’empêche.
- **Cloudflare** transmet et protège le site. Il voit donc passer les visites, selon [ses propres règles](https://www.cloudflare.com/privacypolicy/).
- **Le petit bureau de la page d’accueil** marche dans votre navigateur. Ce que vous y écrivez ou déposez n’est pas envoyé.

## Vos droits

Sur votre PC, tout est à vous : chaque historique s’efface dans les réglages. Pour les données du site, vous pouvez demander à savoir ce que nous avons, à le corriger ou à l’effacer. Vous pouvez aussi écrire à l’autorité de protection des données de votre pays.

Écrivez-nous sur [GitHub](https://github.com/andritianaa/halo/issues), sans y mettre d’information privée : nous vous donnerons un moyen de répondre en privé.
