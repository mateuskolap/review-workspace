O review-workspace agora é um **aplicativo desktop**, com janela e ícone próprios, e a interface ficou bem mais fluida.

## Aplicativo desktop

| Sistema | Arquivo |
| --- | --- |
| Windows 10 e 11 (64 bits) | `windows-x86_64-instalador.exe` |
| macOS com Apple Silicon | `macos-arm64.dmg` |
| macOS com processador Intel | `macos-x86_64.dmg` |
| Ubuntu 22.04, Debian 12 e mais novos | `linux-x86_64.deb` |
| Fedora e outros com RPM | `linux-x86_64.rpm` |

Instale e abra pelo menu de programas. **Fechar a janela encerra a IA na hora**, mesmo no meio de um lote: o que ela já editou fica na pasta do repositório, e o painel marca o trabalho como interrompido.

É preciso ter o Git e o Claude Code 2.1.337 ou mais novo, instalado e autenticado.

Os programas não têm assinatura digital, e o sistema pode bloqueá-los na primeira vez:

- **Windows:** no aviso do SmartScreen, escolha "Mais informações" e "Executar assim mesmo".
- **macOS:** arraste o aplicativo para Aplicativos e rode `xattr -dr com.apple.quarantine /Applications/review-workspace.app`

## No navegador

Quem prefere o navegador, ou usa outra distribuição do Linux, continua com o `.zip` (Windows) ou o `.tar.gz` (macOS e Linux). Extraia o arquivo inteiro e abra o `review-workspace` da pasta extraída.

## O que mudou

- Os modais, os menus e a barra lateral não travam mais ao abrir, principalmente em navegadores WebKit.
- O segundo `Ctrl+C` no terminal agora encerra também a IA. Antes, ela podia continuar rodando sozinha.
- Uma tarefa da IA interrompida diz que foi interrompida.
- O ícone agora é o do review-workspace.
- Os dados das versões anteriores continuam valendo, nos dois formatos. O tema e as fontes ficam salvos em cada navegador, então o aplicativo começa com os padrões.
