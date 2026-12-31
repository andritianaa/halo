menu: Vault and privacy
title: Protect your data
lead: Halo keeps your data on your PC. Here is what may leave it, and how to cut everything off.

## The vault

The vault keeps encrypted files, names included. It is off at first, and you can create several.

1. Open Security, then Vault, and turn it on.
2. Create a vault with a name and a password of at least 8 characters. A long phrase is safer.
3. Write down the recovery key. It is shown only once.
4. Add your files. The originals stay where they are: delete them yourself if you only want to keep the encrypted version.

> Without the password or the recovery key, the content is lost. Nobody can get it back, and neither can we.

The vault locks by itself after 10 minutes without activity. It uses Argon2id and XChaCha20-Poly1305, two well-known encryption methods.

![The locked vault](/static/img/app-vault.webp)

## What goes through the Internet

| Feature | What is sent | To whom |
| Weather | Your city | A weather service |
| Lyrics and covers | The title and the artist | Music services |
| AI search | Your question | The AI you chose |
| Updates | Nothing about you | halo.araylab.com |
| Crash reports | The version, the place in the code and the version of Windows | halo.araylab.com |

Halo does not measure what you do and sends no statistics.

## Cutting everything off

In Security, then Privacy, turn on “Strict Local-Only Mode”. Halo then no longer uses the network. Weather, lyrics and updates stop too.

![The Privacy page](/static/img/app-n-privacy.webp)
