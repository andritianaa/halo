menu: Datenschutz
title: Datenschutzerklärung
lead: Kein Konto, keine Werbung, keine Statistik. Ihre Daten bleiben auf Ihrem PC, und nur in diesen Fällen verlässt ihn etwas.

## Kurz gesagt

Halo misst nicht, was Sie tun. Stürzt es ab, sendet es einen kleinen Bericht, den Sie ausschalten können. Manche Funktionen fragen einen Onlinedienst ab; die wichtigsten stehen unten in der Tabelle. „Strikter Nur-Lokal-Modus“ unter „Sicherheit“ und dann „Datenschutz“ schaltet in Halo alle auf einmal ab. Stand dieser Seite: 31. Dezember 2026.

## Was auf Ihrem PC bleibt

- Ihre Einstellungen, Aufgaben, Notizen und Aufnahmen.
- Die Zwischenablage der Notch: Was Sie kopieren, bleibt dort anfangs 30 Tage. Sie können die Dauer ändern oder die Funktion ausschalten.
- Der Zwischenablageverlauf und die Aktivitätserfassung, beide anfangs ausgeschaltet. Halo zeichnet nie auf, was Sie tippen.
- Der Tresor, verschlüsselt mit Ihrem Passwort. Wir können ihn nicht öffnen.
- Ein technisches Protokoll, das bei Störungen hilft. Es kann Titel von Liedern oder Fenstern enthalten. Es wird nie gesendet, und Sie können es löschen oder ausschalten.

## Was Halo sendet

Wie bei jeder Webseite sieht der abgefragte Dienst Ihre IP-Adresse.

| Funktion | Anfangs | Was gesendet wird | An wen |
| Updates | Ein | Nichts über Sie | halo.araylab.com oder GitHub |
| Absturzberichte | An | Nach einem Absturz: die Version, die Stelle im Code und die Windows-Version | halo.araylab.com |
| Neue Installation | Ein | Das Wort „installed“, nur einmal | halo.araylab.com |
| Cover | Ein | Titel und Interpret oder der Link des Lieds | YouTube, SoundCloud, Spotify |
| Liedtexte | Ein | Titel, Interpret, Album und Länge | Liedtextdienste wie LRCLIB, Musixmatch oder Genius |
| Untertitel | Ein | Die Kennung des Videos | YouTube |
| Hintergrundvideos | Ein | Titel, Interpret und der Link des Lieds | Spotify, Musixmatch, canvasdownloader.com |
| Wetter | Aus | Ihre IP-Adresse oder die Stadt, die Sie eingeben | ipwho.is, Open-Meteo |
| KI in der Suche und in Halo notes | Mit Ihrem Schlüssel | Ihre Nachricht und das Gespräch oder der Text der Notiz, und der Schlüssel | Der Anbieter Ihrer Wahl |
| Listen der KI-Modelle | Mit Ihrem Schlüssel | Der Schlüssel, einmal am Tag | Derselbe Anbieter |
| Währungsumrechnung | Auf Anfrage | Die beiden Währungen, nicht der Betrag | frankfurter.dev |
| Übersetzungsmodelle | Auf Anfrage | Eine Downloadanfrage, nie Ihr Text | Hugging Face, NuGet |

Die vollständige Liste, Dienst für Dienst, liegt [beim Code](https://github.com/andritianaa/halo/blob/main/docs/PRIVACY_POLICY.md).

## Absturzberichte

Stürzt Halo oder Halo notes ab, wird beim nächsten Start ein kleiner Bericht gesendet. Er sagt, welche Version abgestürzt ist, wo im Code, wann und unter welcher Windows-Version. Er enthält nie Ihre Notizen, Ihre Dateien, Ihren Namen oder eine Nummer, die Ihren PC erkennt. Der Server notiert Ihre IP-Adresse nicht dazu und löscht die Berichte nach 90 Tagen.

Zum Ausschalten öffnen Sie „Sicherheit“ und dann „Datenschutz“. Die Wahl gilt auch für Halo notes. Sie können die Berichte auf Ihrem PC lesen, in `%APPDATA%\Halo\crashes`.

## Halo notes

Halo notes funktioniert ohne Verbindung und ohne Konto. Es geht online, wenn eine Notiz ein Bild aus dem Web zeigt, wenn Sie eine Schriftart zum Herunterladen wählen, wenn Sie einen Link öffnen oder wenn Sie die KI etwas fragen.

## Diese Website

- **Keine Besuchermessung,** keine Werbung, nichts wird von einer anderen Website geladen.
- **Ein einziges Cookie,** gesetzt, wenn Sie eine Sprache wählen. Es enthält nur diese Sprache und gilt ein Jahr.
- **Das Serverprotokoll** hält IP-Adresse, Datum, Seite und Browser fest, für die Sicherheit und bei Störungen. Es wird nach etwa zwei Wochen gelöscht. Der kleine Zähler unten auf der Website zählt die Downloads des Installers, aus diesem Protokoll und von GitHub. Er behält nur die Zahl jedes Tages, nie eine Adresse. Er nennt auch die Zahl der Installationen: Beim ersten Start sendet jede Kopie von Halo ein einziges Mal das Wort „installed“, ohne etwas, das Ihren PC erkennbar macht, und der Server erhöht nur die Summe um 1. Wer in den ersten 15 Sekunden nach dem ersten Start die Absturzberichte ausschaltet oder den streng lokalen Modus einschaltet, verhindert das.
- **Cloudflare** überträgt und schützt die Website. Es sieht daher die Besuche, nach [eigenen Regeln](https://www.cloudflare.com/privacypolicy/).
- **Der kleine Desktop auf der Startseite** läuft in Ihrem Browser. Was Sie dort schreiben oder ablegen, wird nicht gesendet.

## Ihre Rechte

Auf Ihrem PC gehört alles Ihnen: Jeder Verlauf lässt sich in den Einstellungen löschen. Zu den Daten der Website können Sie fragen, was wir haben, und verlangen, dass wir es berichtigen oder löschen. Sie können sich auch an die Datenschutzbehörde Ihres Landes wenden.

Schreiben Sie uns auf [GitHub](https://github.com/andritianaa/halo/issues), ohne private Angaben: Wir nennen Ihnen dann einen Weg, privat zu antworten.
