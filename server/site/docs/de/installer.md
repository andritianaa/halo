menu: Halo installieren
title: Halo installieren
lead: Eine einzige Datei installiert Halo und Halo notes. Das dauert ein paar Minuten, ein Konto brauchen Sie nicht.

## Was Sie brauchen

- Windows 11 oder Windows 10 Version 2004 (Build 19041) oder neuer
- Einen 64-Bit-PC (x64)
- Eine Internetverbindung für den Download. Danach läuft Halo auch ohne.

## Installieren

1. Laden Sie `Halo-Setup.exe` von [der Startseite](/) herunter.
2. Öffnen Sie die Datei. Wählen Sie die Sprache und dann den Ordner.
3. Folgen Sie den Schritten. Am Ende erscheint die Notch oben am Bildschirm.

> Windows zeigt möglicherweise „Der Computer wurde durch Windows geschützt“ an, weil Halo kein kostenpflichtiges Zertifikat hat. Klicken Sie auf „Weitere Informationen“ und dann auf „Trotzdem ausführen“. Tun Sie das nur bei einer Datei, die Sie von halo.araylab.com heruntergeladen haben.

## Die Datei prüfen

Wenn Sie sichergehen möchten, vergleichen Sie den Hashwert der Datei mit dem in [der Versionsliste](/updates/releases.json). Geben Sie in PowerShell `Get-FileHash Halo-Setup.exe` ein und vergleichen Sie das Ergebnis mit dem Wert `sha256`.

## Halo mit Windows starten

Das Installationsprogramm bietet es Ihnen an. Wenn Sie es sich anders überlegen, öffnen Sie „Notch“ und dann „Verhalten“: Der Schalter steht ganz oben auf der Seite.

## Deinstallieren

Öffnen Sie die Windows-Einstellungen, dann „Apps“, und suchen Sie nach Halo. Dabei wird auch Halo notes entfernt. Ihre Notizen sind Dateien in Ihrem eigenen Ordner: Sie bleiben erhalten. Auch Ihre Einstellungen und Tresore bleiben erhalten, außer Sie setzen das Häkchen, das sie löscht.

> Wenn Sie einen Tresor haben, holen Sie Ihre Dateien heraus, bevor Sie Halo deinstallieren: Nur Halo kann ihn öffnen.
