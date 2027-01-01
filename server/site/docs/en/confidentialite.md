menu: Privacy policy
title: Privacy policy
lead: No account, no ads, no statistics. Your data stays on your PC, and these are the only cases where something leaves it.

## In short

Halo does not measure what you do. If it crashes, it sends a small report, which you can turn off. Some features ask an online service for something; the main ones are in the table below. “Strict Local-Only Mode”, in Security, then Privacy, cuts them all at once in Halo. This page is dated December 31, 2026.

## What stays on your PC

- Your settings, tasks, notes and screenshots.
- The notch’s clipboard: what you copy stays there for 30 days at first. You can change that time or turn it off.
- The clipboard history and activity tracking, off at first. Halo never records what you type.
- The vault, encrypted with your password. We cannot open it.
- A technical log, which helps to understand a failure. It can hold titles of songs or windows. It is never sent, and you can clear it or turn it off.

## What Halo sends

As with any web page, the service that is asked sees your IP address.

| Feature | At first | What is sent | To whom |
| Updates | On | Nothing about you | halo.araylab.com, or GitHub |
| Crash reports | On | The version, the place in the code and the version of Windows, after a crash | halo.araylab.com |
| New installation | On | The word “installed”, only once | halo.araylab.com |
| Covers | On | Title and artist, or the song’s link | YouTube, SoundCloud, Spotify |
| Lyrics | On | Title, artist, album and length | Lyrics services such as LRCLIB, Musixmatch or Genius |
| Subtitles | On | The video’s ID | YouTube |
| Background videos | On | Title, artist and the song’s link | Spotify, Musixmatch, canvasdownloader.com |
| Weather | Off | Your IP address or the city you type | ipwho.is, Open-Meteo |
| AI in the search and in Halo notes | With your key | Your message and the conversation, or the text of the note, and the key | The provider you chose |
| Lists of AI models | With your key | The key, once a day | The same provider |
| Currency conversion | On request | The two currencies, not the amount | frankfurter.dev |
| Translation models | On request | A download request, never your text | Hugging Face, NuGet |

The complete list, service by service, is [with the code](https://github.com/andritianaa/halo/blob/main/docs/PRIVACY_POLICY.md).

## Crash reports

When Halo or Halo notes crashes, a small report is sent at the next start. It says which version crashed, where in the code, when, and on which version of Windows. It never holds your notes, your files, your name or a number that identifies your PC. The server does not write down your IP address with it, and deletes reports after 90 days.

To turn it off, open Security, then Privacy. The choice also covers Halo notes. You can read the reports on your PC, in `%APPDATA%\Halo\crashes`.

## Halo notes

Halo notes works without a connection and without an account. It goes online if a note shows an image from the web, if you choose a font to download, if you open a link or if you ask the AI something.

## This site

- **No audience measurement,** no ads, nothing loaded from another site.
- **A single cookie,** set when you choose a language. It holds only that language and lasts one year.
- **The server’s log** notes the IP address, the date, the page and the browser, for security and failures. It is deleted after about two weeks. The small counter at the foot of the site adds up the downloads of the installer, read in this log and on GitHub. It keeps only the number of each day, never an address. It also gives the number of installations: at its first start, each copy of Halo sends the word “installed” a single time, with nothing that identifies your PC, and the server only adds 1 to the total. Turning off crash reports or turning on “Strict Local-Only Mode” within 15 seconds of the first start prevents it.
- **Cloudflare** delivers and protects the site. It therefore sees visits go by, under [its own rules](https://www.cloudflare.com/privacypolicy/).
- **The small desktop on the home page** runs in your browser. What you type or drop there is not sent.

## Your rights

On your PC, everything is yours: each history can be cleared in the settings. For the site’s data, you can ask what we have, and ask us to correct or delete it. You can also write to your country’s data protection authority.

Write to us on [GitHub](https://github.com/andritianaa/halo/issues), without any private information: we will give you a way to reply in private.
