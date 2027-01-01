menu: Política de privacidade
title: Política de privacidade
lead: Sem conta, sem anúncios, sem estatísticas. Seus dados ficam no seu PC, e estes são os únicos casos em que algo sai dele.

## Em resumo

O Halo não mede o que você faz. Se falhar, envia um pequeno relatório, que você pode desligar. Alguns recursos consultam um serviço online; os principais estão na tabela abaixo. O “Modo estritamente offline”, em Segurança, depois Privacidade, corta todos de uma vez no Halo. Esta página é de 31 de dezembro de 2026.

## O que fica no seu PC

- Suas configurações, tarefas, notas e capturas.
- A área de transferência do notch: o que você copia fica lá por 30 dias no início. Você pode mudar esse prazo ou desativá-la.
- O histórico da área de transferência e o registro de atividade, desativados no início. O Halo nunca registra o que você digita.
- O cofre, criptografado com a sua senha. Nós não conseguimos abri-lo.
- Um registro técnico, que ajuda a entender uma falha. Ele pode conter títulos de músicas ou de janelas. Nunca é enviado, e você pode apagá-lo ou desativá-lo.

## O que o Halo envia

Como em qualquer página da web, o serviço consultado vê o seu endereço IP.

| Recurso | No início | O que é enviado | Para quem |
| Atualizações | Ativado | Nada sobre você | halo.araylab.com ou GitHub |
| Relatórios de falhas | Ligado | A versão, o lugar no código e a versão do Windows, depois de uma falha | halo.araylab.com |
| Nova instalação | Ativado | A palavra “installed”, uma única vez | halo.araylab.com |
| Capas | Ativado | O título e o artista, ou o link da música | YouTube, SoundCloud, Spotify |
| Letras | Ativado | O título, o artista, o álbum e a duração | Serviços de letras como LRCLIB, Musixmatch ou Genius |
| Legendas | Ativado | O identificador do vídeo | YouTube |
| Vídeos de fundo | Ativado | O título, o artista e o link da música | Spotify, Musixmatch, canvasdownloader.com |
| Previsão do tempo | Desativado | Seu endereço IP ou a cidade que você digita | ipwho.is, Open-Meteo |
| IA na busca e no Halo notes | Com a sua chave | Sua mensagem e a conversa, ou o texto da nota, e a chave | O provedor que você escolheu |
| Listas de modelos de IA | Com a sua chave | A chave, uma vez por dia | O mesmo provedor |
| Conversão de moedas | Quando você pede | As duas moedas, não o valor | frankfurter.dev |
| Modelos de tradução | Quando você pede | Um pedido de download, nunca o seu texto | Hugging Face, NuGet |

A lista completa, serviço por serviço, está [junto do código](https://github.com/andritianaa/halo/blob/main/docs/PRIVACY_POLICY.md).

## Os relatórios de falhas

Quando o Halo ou o Halo notes falha, um pequeno relatório é enviado na próxima inicialização. Ele diz qual versão falhou, onde no código, quando e em qual versão do Windows. Nunca contém suas notas, seus arquivos, seu nome ou um número que identifique seu PC. O servidor não anota seu endereço IP e apaga os relatórios após 90 dias.

Para desligar, abra Segurança, depois Privacidade. A escolha vale também para o Halo notes. Você pode ler os relatórios no seu PC, em `%APPDATA%\Halo\crashes`.

## Halo notes

O Halo notes funciona sem conexão e sem conta. Ele se conecta se uma nota mostra uma imagem da web, se você escolhe uma fonte para baixar, se abre um link ou se pede algo à IA.

## Este site

- **Nenhuma medição de audiência,** nenhum anúncio, nada carregado de outro site.
- **Um único cookie,** gravado quando você escolhe um idioma. Ele contém só esse idioma e dura um ano.
- **O registro do servidor** anota o endereço IP, a data, a página e o navegador, por segurança e para resolver falhas. Ele é apagado depois de cerca de duas semanas. O pequeno contador no rodapé do site soma os downloads do instalador, lidos neste registro e no GitHub. Ele guarda só o número de cada dia, nunca um endereço. Ele também mostra o número de instalações: na primeira vez que abre, cada cópia do Halo envia uma única vez a palavra “installed”, sem nada que identifique seu PC, e o servidor só soma 1 ao total. Desativar os relatórios de falhas ou ativar o modo estritamente local nos 15 segundos após a primeira abertura impede isso.
- **A Cloudflare** transmite e protege o site. Por isso ela vê as visitas passarem, segundo [suas próprias regras](https://www.cloudflare.com/privacypolicy/).
- **A pequena área de trabalho da página inicial** funciona no seu navegador. O que você escreve ou solta nela não é enviado.

## Seus direitos

No seu PC, tudo é seu: cada histórico pode ser apagado nas configurações. Sobre os dados do site, você pode perguntar o que temos e pedir para corrigir ou apagar. Você também pode escrever à autoridade de proteção de dados do seu país.

Escreva para nós no [GitHub](https://github.com/andritianaa/halo/issues), sem informações privadas: daremos um meio de responder em particular.
