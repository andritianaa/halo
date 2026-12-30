menu: Installare Halo
title: Installare Halo
lead: Un solo file installa Halo e Halo notes. Bastano pochi minuti, senza creare un account.

## Cosa serve

- Windows 11, oppure Windows 10 versione 2004 (build 19041) o successiva
- Un PC a 64 bit (x64)
- Una connessione a Internet per il download. Dopo, Halo funziona anche senza.

## Installare

1. Scarica `Halo-Setup.exe` dalla [pagina iniziale](/).
2. Apri il file. Scegli la lingua, poi la cartella.
3. Segui i passaggi. Alla fine il notch compare in cima allo schermo.

> Windows può mostrare «PC protetto da Windows», perché Halo non ha un certificato a pagamento. Fai clic su «Ulteriori informazioni», poi su «Esegui comunque». Fallo solo per un file scaricato da halo.araylab.com.

## Controllare il file

Per essere sicuro del file, confronta la sua impronta con quella nell’[elenco delle versioni](/updates/releases.json). In PowerShell, scrivi `Get-FileHash Halo-Setup.exe` e confronta il risultato con il valore `sha256`.

## Avviare Halo con Windows

Te lo propone il programma di installazione. Se cambi idea, apri Notch, poi Comportamento: l’interruttore è in cima alla pagina.

## Disinstallare

Apri le Impostazioni di Windows, poi App, e cerca Halo. La disinstallazione rimuove anche Halo notes. Le tue note sono file in una cartella tua: quelle restano. Restano anche le impostazioni e le casseforti, a meno che tu non spunti la casella che le elimina.

> Se hai una cassaforte, togli i tuoi file prima di disinstallare Halo: solo Halo può aprirla.
