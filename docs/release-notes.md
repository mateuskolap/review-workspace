O painel agora **abre nos seus repositórios**, com o andamento das revisões de cada um, e as revisões ficam dentro do repositório a que pertencem.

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

- A página inicial mostra, em cada repositório, a branch em uso, a última atividade, as revisões abertas e concluídas, os passos decididos e o tempo que falta. Os de atividade mais recente vêm primeiro.
- Ela também diz o que há nas revisões abertas (em análise, prontas para fechar, com lote enviado ou com falha) e avisa quando a pasta de um repositório não pode ser lida.
- A página do repositório lista as revisões abertas, com o progresso, e as concluídas. Clicar numa revisão a abre, e o histórico dela fica no botão ao lado.
- O item "Revisões" saiu da barra lateral. O nome do repositório, no topo de uma revisão, leva às outras revisões dele.
- As duas páginas se atualizam sozinhas quando uma análise termina.
- Os dados das versões anteriores continuam valendo. Basta instalar por cima ou, no pacote do navegador, trocar a pasta do programa.
