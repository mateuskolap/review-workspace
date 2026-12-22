O painel agora também roda no **Windows** e no **macOS**.

| Sistema | Arquivo |
| --- | --- |
| Windows 10 e 11 (64 bits) | `windows-x86_64.zip` |
| macOS com Apple Silicon | `macos-arm64.tar.gz` |
| macOS com processador Intel | `macos-x86_64.tar.gz` |
| Linux x86_64 (glibc 2.35 ou mais nova) | `linux-x86_64.tar.gz` |

## Como rodar

Extraia o arquivo e rode o `review-workspace` da pasta extraída. O painel abre em http://127.0.0.1:8000, só para a sua máquina, e `Ctrl+C` encerra. É preciso ter o Git e o Claude Code 2.1.337 ou mais novo, instalado e autenticado.

Os programas não têm assinatura digital, e o sistema pode bloqueá-los na primeira vez:

- **Windows:** no aviso do SmartScreen, escolha "Mais informações" e "Executar assim mesmo".
- **macOS:** na pasta extraída, rode `xattr -dr com.apple.quarantine .`

## O que mudou

- Pacotes para Windows e macOS, com o seletor de pastas de cada sistema.
- Um iniciador único, no lugar do script que só funcionava no Linux.
- Quem usa a 0.1.0 pode trocar a pasta do programa: os dados continuam.

## Limitação conhecida

Com cerca de seis abas do painel abertas ao mesmo tempo, o navegador pode parar de carregar páginas novas. Fechar algumas resolve.
