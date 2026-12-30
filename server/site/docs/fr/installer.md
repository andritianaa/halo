menu: Installer Halo
title: Installer Halo
lead: Un seul fichier installe Halo et Halo notes. Comptez quelques minutes, sans compte à créer.

## Ce qu’il faut

- Windows 11, ou Windows 10 version 2004 (build 19041) ou plus récente
- Un PC 64 bits (x64)
- Une connexion Internet pour le téléchargement. Ensuite, Halo marche sans.

## Installer

1. Téléchargez `Halo-Setup.exe` depuis [la page d’accueil](/).
2. Ouvrez le fichier. Choisissez la langue, puis le dossier.
3. Suivez les étapes. L’encoche apparaît en haut de l’écran à la fin.

> Windows peut afficher « Windows a protégé votre ordinateur », car Halo n’a pas de certificat payant. Cliquez sur « Informations complémentaires », puis « Exécuter quand même ». Ne le faites que pour un fichier téléchargé depuis halo.araylab.com.

## Vérifier le fichier

Pour être sûr du fichier, comparez son empreinte avec celle de [la liste des versions](/updates/releases.json). Dans PowerShell, tapez `Get-FileHash Halo-Setup.exe` et comparez le résultat avec la valeur `sha256`.

## Lancer Halo avec Windows

L’installateur vous le propose. Pour changer d’avis, ouvrez Encoche, puis Comportement : l’interrupteur est en haut de la page.

## Désinstaller

Ouvrez les Paramètres de Windows, puis Applications, et cherchez Halo. La désinstallation retire aussi Halo notes. Vos notes sont des fichiers dans un dossier à vous : elles restent. Vos réglages et vos coffres-forts restent aussi, sauf si vous cochez la case qui les supprime.

> Si vous avez un coffre-fort, sortez-en vos fichiers avant de désinstaller Halo : lui seul sait l’ouvrir.
