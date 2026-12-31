menu: Cassaforte e privacy
title: Proteggere i tuoi dati
lead: Halo tiene i tuoi dati sul tuo PC. Ecco che cosa può uscirne, e come bloccare tutto.

## La cassaforte

La cassaforte conserva file crittografati, nomi compresi. È spenta all’inizio, e puoi crearne più di una.

1. Apri Sicurezza, poi Cassaforte, e attivala.
2. Crea una cassaforte con un nome e una password di almeno 8 caratteri. Una frase lunga è più sicura.
3. Annota la chiave di ripristino. Viene mostrata una sola volta.
4. Aggiungi i tuoi file. Gli originali restano al loro posto: eliminali tu se vuoi tenere solo la versione crittografata.

> Senza la password né la chiave di ripristino, il contenuto è perso. Nessuno può recuperarlo, nemmeno noi.

La cassaforte si richiude da sola dopo 10 minuti di inattività. Usa Argon2id e XChaCha20-Poly1305, due metodi di crittografia riconosciuti.

![La cassaforte chiusa](/static/img/app-vault.webp)

## Che cosa passa da Internet

| Funzione | Che cosa viene inviato | A chi |
| Meteo | La tua città | Un servizio meteo |
| Testi e copertine | Il titolo e l’artista | Servizi musicali |
| Ricerca con l’IA | La tua domanda | L’IA che hai scelto |
| Aggiornamenti | Niente su di te | halo.araylab.com |
| Rapporti di arresto | La versione, il punto nel codice e la versione di Windows | halo.araylab.com |

Halo non misura ciò che fai e non invia nessuna statistica.

## Bloccare tutto

In Sicurezza, poi Privacy, attiva la «Modalità rigorosamente offline». Da quel momento Halo non usa più la rete. Si fermano anche il meteo, i testi e gli aggiornamenti.

![La pagina Privacy](/static/img/app-n-privacy.webp)
