menu: Caja fuerte y privacidad
title: Proteger tus datos
lead: Halo guarda tus datos en tu PC. Esto es lo que puede salir de él, y cómo cortarlo todo.

## La caja fuerte

La caja fuerte guarda archivos cifrados, incluidos sus nombres. Está desactivada al principio, y puedes crear varias.

1. Abre Seguridad, después Caja fuerte, y actívala.
2. Crea una caja fuerte con un nombre y una contraseña de al menos 8 caracteres. Una frase larga es más segura.
3. Anota la clave de recuperación. Solo se muestra una vez.
4. Añade tus archivos. Los originales se quedan donde están: bórralos tú si solo quieres conservar la versión cifrada.

> Sin la contraseña ni la clave de recuperación, el contenido se pierde. Nadie puede recuperarlo, nosotros tampoco.

La caja fuerte se cierra sola tras 10 minutos sin actividad. Usa Argon2id y XChaCha20-Poly1305, dos métodos de cifrado reconocidos.

![La caja fuerte cerrada](/static/img/app-vault.webp)

## Lo que pasa por internet

| Función | Qué se envía | A quién |
| Clima | Tu ciudad | Un servicio meteorológico |
| Letras y carátulas | El título y el artista | Servicios de música |
| Búsqueda con IA | Tu pregunta | La IA que hayas elegido |
| Actualizaciones | Nada sobre ti | halo.araylab.com |
| Informes de fallos | La versión, el lugar del código y la versión de Windows | halo.araylab.com |

Halo no mide lo que haces y no envía ninguna estadística.

## Cortarlo todo

En Seguridad y después Privacidad, activa el «Modo estricto solo local». Halo deja entonces de usar la red. El clima, las letras y las actualizaciones también se detienen.

![La página Privacidad](/static/img/app-n-privacy.webp)
