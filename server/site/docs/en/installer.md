menu: Install Halo
title: Install Halo
lead: A single file installs Halo and Halo notes. It takes a few minutes, with no account to create.

## What you need

- Windows 11, or Windows 10 version 2004 (build 19041) or later
- A 64-bit PC (x64)
- An Internet connection for the download. After that, Halo works without one.

## Install

1. Download `Halo-Setup.exe` from [the home page](/).
2. Open the file. Choose the language, then the folder.
3. Follow the steps. The notch appears at the top of the screen at the end.

> Windows may show “Windows protected your PC”, because Halo does not have a paid certificate. Click “More info”, then “Run anyway”. Only do this for a file downloaded from halo.araylab.com.

## Check the file

To be sure of the file, compare its hash with the one in [the list of versions](/updates/releases.json). In PowerShell, type `Get-FileHash Halo-Setup.exe` and compare the result with the `sha256` value.

## Start Halo with Windows

The installer offers this. To change your mind, open Notch, then Behavior: the switch is at the top of the page.

## Uninstall

Open Windows Settings, then Apps, and look for Halo. Uninstalling also removes Halo notes. Your notes are files in a folder of your own: they stay. Your settings and your vaults stay too, unless you tick the box that deletes them.

> If you have a vault, take your files out of it before uninstalling Halo: nothing else can open it.
