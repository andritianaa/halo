menu: Instalar Halo
title: Instalar Halo
lead: Un solo archivo instala Halo y Halo notes. Lleva unos minutos, sin crear ninguna cuenta.

## Qué hace falta

- Windows 11, o Windows 10 versión 2004 (compilación 19041) o posterior
- Un PC de 64 bits (x64)
- Una conexión a internet para la descarga. Después, Halo funciona sin ella.

## Instalar

1. Descarga `Halo-Setup.exe` desde [la página de inicio](/).
2. Abre el archivo. Elige el idioma y después la carpeta.
3. Sigue los pasos. Al terminar, el notch aparece en la parte superior de la pantalla.

> Windows puede mostrar «Windows protegió su PC», porque Halo no tiene un certificado de pago. Haz clic en «Más información» y después en «Ejecutar de todas formas». Hazlo solo con un archivo descargado de halo.araylab.com.

## Comprobar el archivo

Para estar seguro del archivo, compara su huella con la de [la lista de versiones](/updates/releases.json). En PowerShell, escribe `Get-FileHash Halo-Setup.exe` y compara el resultado con el valor `sha256`.

## Iniciar Halo con Windows

El instalador te lo propone. Si cambias de idea, abre Muesca y después Comportamiento: el interruptor está en la parte superior de la página.

## Desinstalar

Abre la Configuración de Windows, después Aplicaciones, y busca Halo. La desinstalación también quita Halo notes. Tus notas son archivos en una carpeta tuya: se quedan. Tus ajustes y tus cajas fuertes también se quedan, salvo que marques la casilla que los borra.

> Si tienes una caja fuerte, saca tus archivos de ella antes de desinstalar Halo: solo él sabe abrirla.
