// Builds the installers of the desktop app around the package that scripts/package.mjs left in dist/.
//
// Usage: node scripts/desktop.mjs <rust target> <package name>, e.g. x86_64-unknown-linux-gnu linux-x86_64
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { crates, notices } from './licenses.mjs';

const [target, platform] = process.argv.slice(2);

if (!target || !platform) {
    throw new Error('Usage: node scripts/desktop.mjs <rust target> <package name>');
}

const { version } = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--no-deps'], { encoding: 'utf8' }),
).packages[0];
const name = `review-workspace-${version}-${platform}`;
const panel = resolve('dist', name);

if (!existsSync(panel)) {
    throw new Error(`${panel} does not exist: run scripts/package.mjs first`);
}

// How each installer ends, in Tauri's folder of its kind and in ours.
const kinds = target.includes('windows')
    ? { nsis: ['-setup.exe', '-instalador.exe'] }
    : target.includes('apple')
      ? { dmg: ['.dmg', '.dmg'] }
      : { deb: ['.deb', '.deb'], rpm: ['.rpm', '.rpm'] };
const bundles = resolve('desktop', 'target', target, 'release', 'bundle');
const licenses = resolve('dist', 'LICENCAS-DO-APLICATIVO.txt');
const config = resolve('dist', 'tauri.conf.json');

writeFileSync(
    licenses,
    notices(
        'Licenças dos componentes de terceiros da janela do review-workspace. As do painel estão em panel/.',
        crates('desktop/Cargo.toml', target),
    ),
);
writeFileSync(
    config,
    JSON.stringify({
        version,
        bundle: { resources: { [`${panel}/`]: 'panel/', [licenses]: 'LICENCAS-DO-APLICATIVO.txt' } },
    }),
);
// Those of another version would be taken for this one's.
rmSync(bundles, { recursive: true, force: true });

execFileSync(
    process.execPath,
    [
        resolve('node_modules', '@tauri-apps', 'cli', 'tauri.js'),
        'build',
        `--target=${target}`,
        `--bundles=${Object.keys(kinds).join(',')}`,
        `--config=${config}`,
        '--',
        '--locked',
    ],
    { cwd: 'desktop', stdio: 'inherit' },
);

for (const [kind, [ending, ours]] of Object.entries(kinds)) {
    const built = readdirSync(join(bundles, kind)).find((file) => file.endsWith(ending));

    if (!built) {
        throw new Error(`no ${kind} installer in ${bundles}`);
    }

    const installer = name + ours;
    copyFileSync(join(bundles, kind, built), join('dist', installer));

    const hash = createHash('sha256')
        .update(readFileSync(join('dist', installer)))
        .digest('hex');
    writeFileSync(join('dist', `${installer}.sha256`), `${hash}  ${installer}\n`);
    console.log(`dist/${installer}`);
}

rmSync(config);
rmSync(licenses);
