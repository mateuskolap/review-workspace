// Builds the downloadable package of the panel from the release binaries and the frontend's build.
//
// Usage: node scripts/package.mjs <rust target> <package name>, e.g. x86_64-unknown-linux-gnu linux-x86_64
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const [target, platform] = process.argv.slice(2);

if (!target || !platform) {
    throw new Error('Usage: node scripts/package.mjs <rust target> <package name>');
}

const run = (program, args) => execFileSync(program, args, { encoding: 'utf8', maxBuffer: 512 * 1024 * 1024 });
const isWindows = target.includes('windows');
const exe = isWindows ? '.exe' : '';
const crate = JSON.parse(run('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', target]));
const app = crate.packages.find((candidate) => candidate.id === crate.resolve.root);
const name = `review-workspace-${app.version}-${platform}`;
const binaries = join(crate.target_directory, target, 'release');
const folder = join('dist', name);

if (existsSync(folder)) {
    throw new Error(`${folder} already exists`);
}

if (existsSync('public/hot')) {
    throw new Error('public/hot exists: stop the Vite server before packaging');
}

mkdirSync(join(folder, 'bin'), { recursive: true });
cpSync(join(binaries, `launcher${exe}`), join(folder, `review-workspace${exe}`));
cpSync(join(binaries, `review-workspace${exe}`), join(folder, 'bin', `review-workspace${exe}`));
cpSync('public', join(folder, 'public'), { recursive: true });
cpSync('resources/views', join(folder, 'resources', 'views'), { recursive: true });
cpSync('LICENSE.md', join(folder, 'LICENSE.md'));
writeFileSync(join(folder, 'LEIAME.md'), readme());
writeFileSync(join(folder, 'LICENCAS-DE-TERCEIROS.txt'), notices());

if (!isWindows) {
    chmodSync(join(folder, 'review-workspace'), 0o755);
    chmodSync(join(folder, 'bin', 'review-workspace'), 0o755);
}

const archive = `${name}${isWindows ? '.zip' : '.tar.gz'}`;

if (isWindows) {
    // The tar that comes with Windows also writes zip files; Git's own, which may come first in PATH, does not.
    execFileSync(join(process.env.SystemRoot, 'System32', 'tar.exe'), ['-a', '-cf', archive, name], { cwd: 'dist' });
} else {
    execFileSync('tar', ['-czf', archive, name], { cwd: 'dist', env: { ...process.env, COPYFILE_DISABLE: '1' } });
}

const hash = createHash('sha256')
    .update(readFileSync(join('dist', archive)))
    .digest('hex');

writeFileSync(join('dist', `${archive}.sha256`), `${hash}  ${archive}\n`);
console.log(`dist/${archive}`);

function readme() {
    const system = isWindows
        ? {
              requirement: 'Windows 10 ou 11 de 64 bits (x86_64)',
              start: '.\\review-workspace.exe',
              data: '%LOCALAPPDATA%\\review-workspace',
              note: 'Extraia o .zip antes de abrir (botão direito, "Extrair tudo"): de dentro dele, o programa não funciona.\n\nO programa não tem assinatura digital. Se o SmartScreen avisar, escolha "Mais informações" e "Executar assim mesmo".',
          }
        : target.includes('apple')
          ? {
                requirement: `macOS 11 ou mais novo, em Mac com ${target.startsWith('aarch64') ? 'Apple Silicon' : 'processador Intel'}`,
                start: './review-workspace',
                data: '~/Library/Application Support/review-workspace',
                note: 'O programa não tem assinatura da Apple. Se o macOS bloquear o que foi baixado pelo navegador, rode antes, nesta pasta: `xattr -dr com.apple.quarantine .`',
            }
          : {
                requirement: 'Linux x86_64 com glibc 2.35 ou mais nova (Ubuntu 22.04, Debian 12 e posteriores)',
                start: './review-workspace',
                data: '~/.local/share/review-workspace',
                note: 'Aberto com dois cliques, o painel roda sem terminal, até o fim da sessão do sistema. Para poder encerrá-lo com Ctrl+C, rode-o num terminal.\n\nO botão que abre o seletor de pastas usa o zenity ou o kdialog. Sem eles, digite o caminho.',
            };

    return `# review-workspace ${app.version}

Painel web local para revisão de código guiada por IA.

## Requisitos

- ${system.requirement}
- Git
- Claude Code 2.1.337 ou mais novo, instalado e autenticado (sem ele, o roteiro funciona, mas a IA não)

## Como rodar

    ${system.start}

O navegador abre o painel em http://127.0.0.1:8000, só para a sua máquina. Ctrl+C encerra. Se o painel já estiver rodando, abrir o programa de novo só leva a ele. A opção --no-browser não abre o navegador, e --help mostra como trocar a porta e a pasta dos dados.

${system.note}

O banco e as configurações ficam em ${system.data}, fora desta pasta. Para atualizar, baixe a versão nova e rode-a: os dados continuam, e o banco é atualizado ao iniciar. Mantenha os arquivos desta pasta juntos.

O guia de uso está em https://github.com/mateuskolap/review-workspace#como-usar
`;
}

/** The licenses of everything that ends up in the package, grouped by text. */
function notices() {
    const used = new Set(
        run('cargo', ['tree', '--locked', '-e', 'normal', '--target', target, '--prefix', 'none', '--format', '{p}'])
            .split('\n')
            .map((line) => line.split(' ').slice(0, 2).join(' ')),
    );
    const crates = crate.packages
        .filter((candidate) => candidate.id !== app.id && used.has(`${candidate.name} v${candidate.version}`))
        .map((candidate) => ({ ...candidate, folder: dirname(candidate.manifest_path) }));
    const modules = Object.entries(JSON.parse(readFileSync('package-lock.json', 'utf8')).packages)
        .filter(([path, entry]) => path && !entry.dev && !entry.optional && !entry.devOptional && existsSync(path))
        .map(([path, entry]) => ({ ...entry, name: path.replace(/^.*node_modules\//, ''), folder: path }));
    const groups = new Map();

    for (const component of [...crates, ...modules].sort((a, b) => a.name.localeCompare(b.name))) {
        const text = readdirSync(component.folder)
            .filter((file) => /^(licen[sc]e|notice|copying)/i.test(file))
            .map((file) => join(component.folder, file))
            .filter((file) => statSync(file).isFile())
            .map((file) => readFileSync(file, 'utf8').trim())
            .join('\n\n');
        const title = `${component.name} ${component.version} (${component.license ?? component.license_file ?? '?'})`;

        groups.set(text, [...(groups.get(text) ?? []), title]);
    }

    const sections = [...groups].map(
        ([text, titles]) =>
            `${'='.repeat(80)}\n${titles.join('\n')}\n${'-'.repeat(80)}\n${text || 'O pacote não traz o texto da licença; vale a licença indicada acima.'}\n`,
    );

    return `Licenças dos componentes de terceiros incluídos no review-workspace

Liquid Glass (https://github.com/bilalgursen/liquid-glass), copiado em resources/js/components/liquid-glass: MIT

${sections.join('\n')}`;
}
