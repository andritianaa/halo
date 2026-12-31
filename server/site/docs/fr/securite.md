menu: Coffre et vie privée
title: Protéger ses données
lead: Halo garde vos données sur votre PC. Voici ce qui peut en sortir, et comment tout couper.

## Le coffre-fort

Le coffre garde des fichiers chiffrés, noms compris. Il est éteint au départ, et vous pouvez en créer plusieurs.

1. Ouvrez Sécurité, puis Coffre-fort, et activez-le.
2. Créez un coffre avec un nom et un mot de passe d’au moins 8 caractères. Une longue phrase est plus sûre.
3. Notez la clé de récupération. Elle ne s’affiche qu’une fois.
4. Ajoutez vos fichiers. Les originaux restent à leur place : effacez-les vous-même si vous ne voulez garder que la version chiffrée.

> Sans le mot de passe ni la clé de récupération, le contenu est perdu. Personne ne peut le récupérer, nous non plus.

Le coffre se referme seul après 10 minutes sans activité. Il utilise Argon2id et XChaCha20-Poly1305, deux méthodes de chiffrement reconnues.

![Le coffre-fort fermé](/static/img/app-vault.webp)

## Ce qui passe par Internet

| Fonction | Ce qui est envoyé | À qui |
| Météo | Votre ville | Un service météo |
| Paroles et pochettes | Le titre et l’artiste | Des services de musique |
| Recherche par IA | Votre question | L’IA que vous avez choisie |
| Mises à jour | Rien sur vous | halo.araylab.com |
| Rapports de plantage | La version, l’endroit dans le code et la version de Windows | halo.araylab.com |

Halo ne mesure pas ce que vous faites et n’envoie aucune statistique.

## Tout couper

Dans Sécurité, puis Confidentialité, activez le « Mode strictement local ». Halo n’utilise alors plus le réseau. La météo, les paroles et les mises à jour s’arrêtent aussi.

![La page Confidentialité](/static/img/app-n-privacy.webp)
