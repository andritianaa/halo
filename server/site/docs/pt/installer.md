menu: Instalar o Halo
title: Instalar o Halo
lead: Um único arquivo instala o Halo e o Halo notes. Leva alguns minutos, sem criar conta.

## O que é preciso

- Windows 11, ou Windows 10 versão 2004 (build 19041) ou mais recente
- Um PC de 64 bits (x64)
- Uma conexão com a internet para o download. Depois disso, o Halo funciona sem ela.

## Instalar

1. Baixe o `Halo-Setup.exe` na [página inicial](/).
2. Abra o arquivo. Escolha o idioma e depois a pasta.
3. Siga as etapas. No fim, o notch aparece no topo da tela.

> O Windows pode mostrar “O Windows protegeu o computador”, porque o Halo não tem um certificado pago. Clique em “Mais informações” e depois em “Executar assim mesmo”. Só faça isso com um arquivo baixado de halo.araylab.com.

## Verificar o arquivo

Para ter certeza sobre o arquivo, compare o hash dele com o da [lista de versões](/updates/releases.json). No PowerShell, digite `Get-FileHash Halo-Setup.exe` e compare o resultado com o valor `sha256`.

## Iniciar o Halo com o Windows

O instalador oferece essa opção. Para mudar de ideia, abra Notch, depois Comportamento: a opção fica no topo da página.

## Desinstalar

Abra as Configurações do Windows, depois Aplicativos, e procure Halo. A desinstalação também remove o Halo notes. Suas notas são arquivos em uma pasta sua: elas ficam. Suas configurações e seus cofres também ficam, a não ser que você marque a caixa que os apaga.

> Se você tem um cofre, tire seus arquivos dele antes de desinstalar o Halo: só ele consegue abri-lo.
