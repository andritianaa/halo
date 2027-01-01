menu: Política de privacidad
title: Política de privacidad
lead: Sin cuenta, sin publicidad, sin estadísticas. Tus datos se quedan en tu PC, y estos son los únicos casos en que algo sale de él.

## En resumen

Halo no mide lo que haces. Si falla, envía un pequeño informe, que puedes apagar. Algunas funciones consultan un servicio en línea; las principales están en la tabla de abajo. El «Modo estricto solo local», en Seguridad y después Privacidad, las corta todas de golpe en Halo. Esta página es del 31 de diciembre de 2026.

## Lo que se queda en tu PC

- Tus ajustes, tus tareas, tus notas y tus capturas.
- El portapapeles del notch: lo que copias se guarda 30 días al principio. Puedes cambiar ese plazo o desactivarlo.
- El historial del portapapeles y el seguimiento de actividad, desactivados al principio. Halo nunca registra lo que escribes.
- La caja fuerte, cifrada con tu contraseña. Nosotros no podemos abrirla.
- Un registro técnico, que ayuda a entender un fallo. Puede contener títulos de canciones o de ventanas. Nunca se envía, y puedes borrarlo o desactivarlo.

## Lo que Halo envía

Como con cualquier página web, el servicio consultado ve tu dirección IP.

| Función | Al principio | Qué se envía | A quién |
| Actualizaciones | Activado | Nada sobre ti | halo.araylab.com o GitHub |
| Informes de fallos | Activado | La versión, el lugar del código y la versión de Windows, después de un fallo | halo.araylab.com |
| Nueva instalación | Activado | La palabra «installed», una sola vez | halo.araylab.com |
| Carátulas | Activado | El título y el artista, o el enlace de la canción | YouTube, SoundCloud, Spotify |
| Letras | Activado | El título, el artista, el álbum y la duración | Servicios de letras como LRCLIB, Musixmatch o Genius |
| Subtítulos | Activado | El identificador del vídeo | YouTube |
| Vídeos de fondo | Activado | El título, el artista y el enlace de la canción | Spotify, Musixmatch, canvasdownloader.com |
| Clima | Desactivado | Tu dirección IP o la ciudad que escribes | ipwho.is, Open-Meteo |
| IA de la búsqueda y de Halo notes | Con tu clave | Tu mensaje y la conversación, o el texto de la nota, y la clave | El proveedor que elegiste |
| Listas de modelos de IA | Con tu clave | La clave, una vez al día | El mismo proveedor |
| Conversión de monedas | Cuando la pides | Las dos monedas, no la cantidad | frankfurter.dev |
| Modelos de traducción | Cuando los pides | Una petición de descarga, nunca tu texto | Hugging Face, NuGet |

La lista completa, servicio por servicio, está [junto al código](https://github.com/andritianaa/halo/blob/main/docs/PRIVACY_POLICY.md).

## Los informes de fallos

Cuando Halo o Halo notes falla, se envía un pequeño informe en el siguiente inicio. Dice qué versión falló, en qué lugar del código, cuándo y en qué versión de Windows. Nunca contiene tus notas, tus archivos, tu nombre ni un número que identifique tu PC. El servidor no anota tu dirección IP y borra los informes a los 90 días.

Para apagarlo, abre Seguridad y después Privacidad. La elección vale también para Halo notes. Puedes leer los informes en tu PC, en `%APPDATA%\Halo\crashes`.

## Halo notes

Halo notes funciona sin conexión y sin cuenta. Se conecta si una nota muestra una imagen de la web, si eliges una fuente que hay que descargar, si abres un enlace o si pides algo a la IA.

## Este sitio

- **Sin medición de audiencia,** sin publicidad, sin nada cargado desde otro sitio.
- **Una sola cookie,** que se guarda cuando eliges un idioma. Solo contiene ese idioma y dura un año.
- **El registro del servidor** anota la dirección IP, la fecha, la página y el navegador, por seguridad y para resolver fallos. Se borra al cabo de unas dos semanas. El pequeño contador al pie del sitio suma las descargas del instalador, leídas en este registro y en GitHub. Solo guarda el número de cada día, nunca una dirección. También indica el número de instalaciones: en su primer inicio, cada copia de Halo envía una sola vez la palabra «installed», sin nada que identifique tu PC, y el servidor solo suma 1 al total. Se evita desactivando los informes de fallos o activando el modo estrictamente local en los 15 segundos siguientes al primer inicio.
- **Cloudflare** transmite y protege el sitio. Por eso ve pasar las visitas, según [sus propias reglas](https://www.cloudflare.com/privacypolicy/).
- **El pequeño escritorio de la página de inicio** funciona en tu navegador. Lo que escribes o sueltas en él no se envía.

## Tus derechos

En tu PC todo es tuyo: cada historial se borra en los ajustes. Sobre los datos del sitio, puedes preguntar qué tenemos y pedir que lo corrijamos o lo borremos. También puedes escribir a la autoridad de protección de datos de tu país.

Escríbenos en [GitHub](https://github.com/andritianaa/halo/issues), sin poner información privada: te daremos una forma de responder en privado.
