menu: Cofre e privacidade
title: Proteger os seus dados
lead: O Halo guarda seus dados no seu PC. Veja o que pode sair dele e como bloquear tudo.

## O cofre

O cofre guarda arquivos criptografados, inclusive os nomes. Ele vem desativado, e você pode criar vários.

1. Abra Segurança, depois Cofre, e ative-o.
2. Crie um cofre com um nome e uma senha de pelo menos 8 caracteres. Uma frase longa é mais segura.
3. Anote a chave de recuperação. Ela só aparece uma vez.
4. Adicione seus arquivos. Os originais ficam onde estão: apague-os você mesmo se quiser manter só a versão criptografada.

> Sem a senha nem a chave de recuperação, o conteúdo está perdido. Ninguém pode recuperá-lo, nem nós.

O cofre se fecha sozinho após 10 minutos sem atividade. Ele usa Argon2id e XChaCha20-Poly1305, dois métodos de criptografia reconhecidos.

![O cofre fechado](/static/img/app-vault.webp)

## O que passa pela internet

| Função | O que é enviado | Para quem |
| Previsão do tempo | Sua cidade | Um serviço de meteorologia |
| Letras e capas | O título e o artista | Serviços de música |
| Pesquisa com IA | Sua pergunta | A IA que você escolheu |
| Atualizações | Nada sobre você | halo.araylab.com |
| Relatórios de falhas | A versão, o lugar no código e a versão do Windows | halo.araylab.com |

O Halo não mede o que você faz e não envia nenhuma estatística.

## Bloquear tudo

Em Segurança, depois Privacidade, ative o “Modo estritamente offline”. A partir daí, o Halo não usa mais a rede. A previsão do tempo, as letras e as atualizações também param.

![A página Privacidade](/static/img/app-n-privacy.webp)
