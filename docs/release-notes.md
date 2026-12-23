O painel agora **abre sozinho no navegador** e mostra os erros de quem o inicia com dois cliques.

| Sistema | Arquivo |
| --- | --- |
| Windows 10 e 11 (64 bits) | `windows-x86_64.zip` |
| macOS com Apple Silicon | `macos-arm64.tar.gz` |
| macOS com processador Intel | `macos-x86_64.tar.gz` |
| Linux x86_64 (glibc 2.35 ou mais nova) | `linux-x86_64.tar.gz` |

## Como rodar

**Extraia o arquivo inteiro antes de abrir** e rode o `review-workspace` da pasta extraída. De dentro do arquivo compactado, ou fora dessa pasta, ele não funciona. No Windows, use o botão direito no `.zip` e "Extrair tudo".

O navegador abre o painel em http://127.0.0.1:8000, só para a sua máquina, e `Ctrl+C` encerra. No Linux, para ter o `Ctrl+C`, rode o programa num terminal: com dois cliques, ele roda sem janela até o fim da sessão. É preciso ter o Git e o Claude Code 2.1.337 ou mais novo, instalado e autenticado.

Os programas não têm assinatura digital, e o sistema pode bloqueá-los na primeira vez:

- **Windows:** no aviso do SmartScreen, escolha "Mais informações" e "Executar assim mesmo".
- **macOS:** na pasta extraída, rode `xattr -dr com.apple.quarantine .`

## O que mudou

- O navegador abre quando o painel fica pronto. `--no-browser` desliga isso.
- Abrir o programa com o painel já rodando leva ao painel, em vez de dar erro.
- No Linux, um erro ao iniciar com dois cliques aparece numa janela. Antes, nada aparecia.
- A mensagem de quem abre o programa sem extrair o pacote diz o que fazer.
- Quem usa uma versão anterior pode trocar a pasta do programa: os dados continuam.

## Limitação conhecida

Com cerca de seis abas do painel abertas ao mesmo tempo, o navegador pode parar de carregar páginas novas. Fechar algumas resolve.
