menu: Tresor und Datenschutz
title: Ihre Daten schützen
lead: Halo behält Ihre Daten auf Ihrem PC. Hier steht, was ihn verlassen kann und wie Sie alles abschalten.

## Der Tresor

Der Tresor bewahrt verschlüsselte Dateien auf, auch ihre Namen sind verschlüsselt. Er ist anfangs ausgeschaltet, und Sie können mehrere anlegen.

1. Öffnen Sie „Sicherheit“ und dann „Tresor“ und schalten Sie ihn ein.
2. Erstellen Sie einen Tresor mit einem Namen und einem Passwort von mindestens 8 Zeichen. Ein langer Satz ist sicherer.
3. Notieren Sie den Wiederherstellungsschlüssel. Er wird nur einmal angezeigt.
4. Fügen Sie Ihre Dateien hinzu. Die Originale bleiben, wo sie sind: Löschen Sie sie selbst, wenn Sie nur die verschlüsselte Fassung behalten möchten.

> Ohne das Passwort und ohne den Wiederherstellungsschlüssel ist der Inhalt verloren. Niemand kann ihn wiederherstellen, auch wir nicht.

Der Tresor schließt sich nach 10 Minuten ohne Aktivität von selbst. Er verwendet Argon2id und XChaCha20-Poly1305, zwei anerkannte Verschlüsselungsverfahren.

![Der geschlossene Tresor](/static/img/app-vault.webp)

## Was über das Internet läuft

| Funktion | Was gesendet wird | An wen |
| Wetter | Ihre Stadt | Ein Wetterdienst |
| Liedtexte und Albumcover | Titel und Interpret | Musikdienste |
| KI-Suche | Ihre Frage | Die KI, die Sie gewählt haben |
| Updates | Nichts über Sie | halo.araylab.com |
| Absturzberichte | Die Version, die Stelle im Code und die Windows-Version | halo.araylab.com |

Halo misst nicht, was Sie tun, und sendet keine Statistiken.

## Alles abschalten

Schalten Sie unter „Sicherheit“ und dann „Datenschutz“ „Strikter Nur-Lokal-Modus“ ein. Halo nutzt dann das Netzwerk nicht mehr. Auch Wetter, Liedtexte und Updates sind dann abgeschaltet.

![Die Seite „Datenschutz“](/static/img/app-n-privacy.webp)
