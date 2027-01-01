menu: Informativa sulla privacy
title: Informativa sulla privacy
lead: Nessun account, nessuna pubblicità, nessuna statistica. I tuoi dati restano sul tuo PC, ed ecco i soli casi in cui qualcosa ne esce.

## In breve

Halo non misura ciò che fai. Se si blocca, invia un piccolo rapporto, che puoi spegnere. Alcune funzioni interrogano un servizio online; le principali sono nella tabella più in basso. La «Modalità rigorosamente offline», in Sicurezza, poi Privacy, le blocca tutte insieme in Halo. Questa pagina è del 31 dicembre 2026.

## Cosa resta sul tuo PC

- Le tue impostazioni, le attività, le note e le catture.
- Gli appunti del notch: ciò che copi resta lì 30 giorni all’inizio. Puoi cambiare questa durata o spegnerli.
- La cronologia degli appunti e il monitoraggio dell’attività, spenti all’inizio. Halo non registra mai ciò che scrivi.
- La cassaforte, cifrata con la tua password. Noi non possiamo aprirla.
- Un registro tecnico, che aiuta a capire un guasto. Può contenere titoli di brani o di finestre. Non viene mai inviato, e puoi cancellarlo o spegnerlo.

## Cosa invia Halo

Come per ogni pagina web, il servizio interrogato vede il tuo indirizzo IP.

| Funzione | All’inizio | Cosa viene inviato | A chi |
| Aggiornamenti | Acceso | Niente su di te | halo.araylab.com o GitHub |
| Rapporti di arresto | Acceso | La versione, il punto nel codice e la versione di Windows, dopo un arresto | halo.araylab.com |
| Nuova installazione | Acceso | La parola «installed», una sola volta | halo.araylab.com |
| Copertine | Acceso | Titolo e artista, o il link del brano | YouTube, SoundCloud, Spotify |
| Testi | Acceso | Titolo, artista, album e durata | Servizi di testi come LRCLIB, Musixmatch o Genius |
| Sottotitoli | Acceso | L’identificativo del video | YouTube |
| Video di sfondo | Acceso | Titolo, artista e link del brano | Spotify, Musixmatch, canvasdownloader.com |
| Meteo | Spento | Il tuo indirizzo IP o la città che scrivi | ipwho.is, Open-Meteo |
| IA nella ricerca e in Halo notes | Con la tua chiave | Il tuo messaggio e la conversazione, o il testo della nota, e la chiave | Il fornitore che hai scelto |
| Elenchi dei modelli IA | Con la tua chiave | La chiave, una volta al giorno | Lo stesso fornitore |
| Conversione di valute | Su richiesta | Le due valute, non l’importo | frankfurter.dev |
| Modelli di traduzione | Su richiesta | Una richiesta di download, mai il tuo testo | Hugging Face, NuGet |

L’elenco completo, servizio per servizio, è [insieme al codice](https://github.com/andritianaa/halo/blob/main/docs/PRIVACY_POLICY.md).

## I rapporti di arresto

Quando Halo o Halo notes si blocca, all’avvio successivo parte un piccolo rapporto. Dice quale versione si è bloccata, dove nel codice, quando e su quale versione di Windows. Non contiene mai le tue note, i tuoi file, il tuo nome o un numero che identifica il tuo PC. Il server non annota il tuo indirizzo IP e cancella i rapporti dopo 90 giorni.

Per spegnerlo, apri Sicurezza, poi Privacy. La scelta vale anche per Halo notes. Puoi leggere i rapporti sul tuo PC, in `%APPDATA%\Halo\crashes`.

## Halo notes

Halo notes funziona senza connessione e senza account. Va online se una nota mostra un’immagine del web, se scegli un carattere da scaricare, se apri un link o se chiedi qualcosa all’IA.

## Questo sito

- **Nessuna misura del pubblico,** nessuna pubblicità, niente caricato da un altro sito.
- **Un solo cookie,** salvato quando scegli una lingua. Contiene solo quella lingua e dura un anno.
- **Il registro del server** annota indirizzo IP, data, pagina e browser, per la sicurezza e i guasti. Viene cancellato dopo circa due settimane. Il piccolo contatore in fondo al sito somma i download del programma di installazione, letti in questo registro e su GitHub. Conserva solo il numero di ogni giorno, mai un indirizzo. Indica anche il numero di installazioni: al primo avvio, ogni copia di Halo invia una sola volta la parola «installed», senza nulla che identifichi il tuo PC, e il server aggiunge solo 1 al totale. Lo si evita disattivando i rapporti di arresto o attivando la modalità strettamente locale entro 15 secondi dal primo avvio.
- **Cloudflare** trasmette e protegge il sito. Vede quindi passare le visite, secondo [le proprie regole](https://www.cloudflare.com/privacypolicy/).
- **Il piccolo desktop della pagina iniziale** funziona nel tuo browser. Ciò che ci scrivi o trascini non viene inviato.

## I tuoi diritti

Sul tuo PC è tutto tuo: ogni cronologia si cancella nelle impostazioni. Per i dati del sito, puoi chiedere cosa abbiamo e farlo correggere o cancellare. Puoi anche scrivere all’autorità per la protezione dei dati del tuo paese.

Scrivici su [GitHub](https://github.com/andritianaa/halo/issues), senza informazioni private: ti daremo un modo per rispondere in privato.
