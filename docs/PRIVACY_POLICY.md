# Halo privacy policy

**Applies to:** Halo 1.0.3 and Halo notes, the notes app installed with it
**Contact:** [github.com/andritianaa/halo/issues](https://github.com/andritianaa/halo/issues) (public: never post a password or a private file there)

[Tiếng Việt](PRIVACY_POLICY_VI.md)

## In short

- Halo has no account, no advertising, no analytics and no usage statistics. At its first start it says once that it was installed, with nothing that identifies your PC: see [Counting installations](#counting-installations). When it crashes, it sends a small report, unless you turn that off: see [Crash reports](#crash-reports).
- Your data stays in files on your PC.
- Some features ask an online service for something. They are all listed below, with what they send. **Strict Local-Only Mode** (Security, then Privacy) stops them all in Halo at once, except the connection test to your own router.
- The source is public, so you can check all of this: [github.com/andritianaa/halo](https://github.com/andritianaa/halo).

Any service reached over the Internet sees your IP address, as with any web page. The services below are run by other people, under their own privacy policies.

## What Halo sends

| Feature | At first | What is sent | To whom |
| --- | --- | --- | --- |
| Updates | On | Nothing about you: the program name and an ordinary web request | `halo.araylab.com`, or GitHub if the site does not answer |
| Covers | On | Title and artist of what is playing, or its link | YouTube, SoundCloud, Spotify's image server |
| Lyrics | On | Title, artist, album and length | The lyrics services below |
| Subtitles | On | The identifier of the YouTube video | YouTube |
| Background videos (Spotify Canvas) | On | Title and artist, then the Spotify link of the track | Spotify, Musixmatch, `canvasdownloader.com` |
| Weather | Off | Your IP address to find the city, or the city you type, then its coordinates | `ipwho.is`, Open-Meteo |
| AI in the search bar | Needs your own key | Your message, the recent conversation and your key | The provider you chose |
| List of AI models, key test | When a key is set, then once a day; the test when you click | Your key, and one word for the test | The provider of that key |
| AI subscriptions | Off | A request made by your own Codex program | OpenAI |
| Currency conversion | When you ask for one | The two currency codes, not the amount | `api.frankfurter.dev` |
| Translation models | When you download one | An ordinary download request, never your text | Hugging Face, and NuGet for graphics card support |
| Network menu | When you open it | A connection test | Your router and `1.1.1.1` (Cloudflare) |
| Copy public IP | When you ask for it | An ordinary web request | `api.ipify.org` |
| Dropping an image from a web page | When you do it | An ordinary download request | The site that holds the image |

**Lyrics.** Halo may ask several services for the same track: BetterLyrics (`lyrics-api.boidu.dev`), BiniLyrics (`lyrics-api.binimum.org`), PaxSenix, LyricsPlus, SimpMusic, Unison, KuGou, LRCLIB, Musixmatch, Genius, Qobuzify, Megalobiz, YouTube Music and Apple (`itunes.apple.com`).

**Background videos.** This feature is experimental and on at first. It needs no Spotify account and is not approved by Spotify. You can turn it off in the privacy page.

**Updates.** Halo reads `https://halo.araylab.com/updates/releases.json` from time to time. At first it also downloads and installs new versions by itself, while you are away from the PC. It installs a file only if its signature, size and hash are right. Both switches are in Application, then Updates.

**AI.** Opening the search bar or typing sends nothing. A message leaves the PC only when you send it, straight to the provider, without going through a server of ours. Each key goes only to its own provider: OpenRouter, OpenAI, Anthropic, DeepSeek, Google Gemini, Mistral, Groq, xAI, Together, Fireworks, Perplexity or Cohere. You can also use Ollama or LM Studio, which run on your PC, or a server at an address you type. For the providers you have set up, Halo asks for the list of models once a day, or when you click. What the provider keeps depends on its own rules and on your account.

## What stays on your PC

- **What is playing.** Halo reads the track from Windows. To recognise a site, it reads window titles and the address of media tabs in the browser. Turn off "Browser media URL detection" to stop reading addresses.
- **Search.** Applications, files and calculations are searched on the PC. Halo remembers what you open often, to show it first.
- **Clipboard tray.** The notch keeps what you copy, for 30 days at first. You can turn off text, images or files separately, and change the duration. Halo skips what an application marks as private, as password managers do, but it cannot recognise every secret.
- **Clipboard history.** This separate tool, in Text & search, is off at first. It can be encrypted for your Windows account.
- **Activity.** Off at first. It records which application is in front and for how long. It never records what you type. Window titles are left out unless you ask for them.
- **Quick Accent.** To offer accents, Halo watches the keys you hold. It keeps and sends nothing.
- **Translation.** The text is translated on the PC.
- **Screen.** The glass effect reads the part of the screen behind the notch and forgets it at once. Screenshots, videos and sound recordings are made when you ask, and saved in the folder you chose.
- **Camera.** The camera tab shows the picture while it is open. Nothing is recorded.
- **Vault.** Files and their names are encrypted with your password. Nobody can open a vault without the password or the recovery key, us included.
- **Network and Wi-Fi.** Off at first. Data use comes from the counters of Windows, and Wi-Fi passwords are read when you open the page. Neither is sent.
- **AI subscriptions.** For Claude Code, Halo adds a line to its settings when you ask, and stores only percentages and times. See [AI account limits](AI_ACCOUNT_USAGE.md).

## Where the files are

| Folder | What is in it |
| --- | --- |
| `%LOCALAPPDATA%\HaloNotch` | Settings of the notch, clipboard tray, AI conversations, translation models |
| `%APPDATA%\HaloNotch` | Diagnostic and crash logs, in `logs` |
| `%APPDATA%\Halo\crashes` | Crash reports, sent and not sent. You can open them with Notepad |
| `%APPDATA%\Halo` | Settings of the tools, AI keys (`ai.json`, also read by Halo notes) and lists of models (`ai-models.json`), tasks, activity, clipboard history, network rules, vaults |
| `Documents\Halo notes` | Your notes, unless you chose another folder |
| `%LOCALAPPDATA%\halo-note` | Settings, downloaded fonts and logs of Halo notes |

AI keys and AI conversations are encrypted by Windows for your account (DPAPI). This protects the files, not a session left open or a PC with malware.

**Logs.** Halo writes a diagnostic log on the PC. It can hold the titles of tracks and windows. It is never sent. Turn it off or clear it in the privacy page, and read it before you attach it to an issue.

## Counting installations

Fifteen seconds after its first start, each copy of Halo sends the word `installed` once to `halo.araylab.com`, our own server. Nothing else goes with it: no identifier, no version, no name. The server adds 1 to a total, shown at the foot of the site, and does not write down the IP address. Turning off crash reports, or Strict Local-Only Mode, also stops it. An empty file, `%APPDATA%\Halo\counted`, remembers that it was done.

## Crash reports

When Halo or Halo notes crashes, it writes a small report on your PC. At the next start, the report goes to `halo.araylab.com`, our own server. This is on at first. Turn it off in Security, then Privacy, or in the settings of Halo notes: one choice covers both. Strict Local-Only Mode also stops it.

A report says:

- which app crashed, its version, and the version of Windows,
- when, and how long the app had been running,
- where in the code: the names of the program files, and positions in them,
- the technical message of the error, without anything quoted, paths, long numbers or accented text,
- for Halo notes, the last few kinds of action, such as "open a board", never what is in them.

It never holds your notes, your files, their names, your user name or a number that identifies your PC. Our server does not write down your IP address with it, and deletes reports after 90 days. If Windows itself recorded a crash of Halo or Halo notes, only the place and the code of the error are read from its report.

## Deleting your data

The clipboard, the activity history, the search history, the AI conversations and the log can each be cleared in the settings. Uninstalling Halo keeps your data, unless you tick the box that also deletes the first three folders above, **vaults included**. Your notes and the folder of Halo notes always stay: delete them yourself if you want to remove everything.

Deleting something here does not delete what a service already received. Ask that service.

## Halo notes

Halo notes works without a connection and without an account. It sends no usage counts, and does not check for updates by itself.

It goes online in these cases:

- **Images from the web.** A note that shows an image from a site loads it from that site. You can turn this off in its settings, under Network & Privacy.
- **Fonts.** Choosing some fonts, or writing Chinese, Japanese or Korean on a board, downloads a font from `halo.araylab.com`.
- **AI.** It uses the provider and the key set up in Halo. When you click an action or send a request in the AI panel, the selected text, or the whole note if nothing is selected, goes straight to that provider with your request. The panel names the provider. Pictures, files and their paths are left out. Nothing is sent before that.
- **Links, embeds and imports.** Opening a link, showing an embedded page or importing from an online service contacts that site.

Strict Local-Only Mode covers Halo and the AI of Halo notes, not the rest of Halo notes.

## The website

halo.araylab.com has no analytics and loads nothing from other sites. It keeps your choice of language in a cookie. Its server keeps an ordinary access log: IP address, date, page and browser.

## Changes

Changes to this policy are published in [the repository](https://github.com/andritianaa/halo), where you can compare the versions.
