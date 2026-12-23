// The licenses of what ends up in what we distribute.
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';

const run = (program, args) => execFileSync(program, args, { encoding: 'utf8', maxBuffer: 512 * 1024 * 1024 });

/** The crates a program is built from, except its own. */
export function crates(manifest, target) {
    const options = ['--locked', '--manifest-path', manifest];
    const { packages, resolve } = JSON.parse(
        run('cargo', ['metadata', '--format-version', '1', '--filter-platform', target, ...options]),
    );
    const used = new Set(
        run('cargo', ['tree', ...options, '-e', 'normal', '--target', target, '--prefix', 'none', '--format', '{p}'])
            .split('\n')
            .map((line) => line.split(' ').slice(0, 2).join(' ')),
    );

    return packages
        .filter((candidate) => candidate.id !== resolve.root && used.has(`${candidate.name} v${candidate.version}`))
        .map((candidate) => ({ ...candidate, folder: dirname(candidate.manifest_path) }));
}

/** The modules of the frontend's build. */
export function modules() {
    return Object.entries(JSON.parse(readFileSync('package-lock.json', 'utf8')).packages)
        .filter(([path, entry]) => path && !entry.dev && !entry.optional && !entry.devOptional && existsSync(path))
        .map(([path, entry]) => ({ ...entry, name: path.replace(/^.*node_modules\//, ''), folder: path }));
}

/** Their licenses, grouped by text. */
export function notices(introduction, components) {
    const groups = new Map();

    for (const component of components.sort((a, b) => a.name.localeCompare(b.name))) {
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

    return `${introduction}\n\n${sections.join('\n')}`;
}
