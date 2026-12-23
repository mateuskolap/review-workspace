// Starts an extracted package the way a reviewer would, reviews a small repository in it, and starts it again.
//
// Usage: node scripts/smoke-test.mjs <package folder>
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

const isWindows = process.platform === 'win32';
const folder = resolve(process.argv[2]);
const port = 8123;
const url = `http://127.0.0.1:${port}`;
// A path with what a URL or a shell would trip on.
const root = mkdtempSync(join(tmpdir(), 'painel é #1 '));
const data = join(root, 'dados');
const repository = join(root, 'projeto');
const cookies = new Map();
const program = `review-workspace${isWindows ? '.exe' : ''}`;
// Stand-ins for the programs that open the browser and the error window write down what they were asked for. Windows
// finds its own before any in PATH, so there the browser stays closed.
const tools = join(root, 'programas');
const opened = join(root, 'aberto.txt');

const check = (condition, message) => {
    if (!condition) {
        throw new Error(message);
    }

    console.log(`ok: ${message}`);
};

function start({ from = folder, port: chosen = port } = {}) {
    const panel = spawn(join(from, program), isWindows ? ['--no-browser'] : [], {
        // The settings of another project must not reach the panel.
        env: {
            ...process.env,
            REVIEW_WORKSPACE_DATA: data,
            REVIEW_WORKSPACE_PORT: chosen,
            PATH: tools + delimiter + process.env.PATH,
            DISPLAY: ':0',
            DATABASE_URL: 'sqlite:///another/project.sqlite',
            DB_CONNECTION: 'mysql',
        },
    });
    panel.log = '';
    panel.ended = new Promise((done) => panel.on('exit', (code) => done(code ?? 'signal')));

    for (const stream of [panel.stdout, panel.stderr]) {
        stream.on('data', (chunk) => (panel.log += chunk));
    }

    return panel;
}

async function until(condition, message, panel) {
    for (let attempt = 0; attempt < 300; attempt++) {
        if (await condition()) {
            return check(true, message);
        }

        await sleep(100);
    }

    throw new Error(`timed out: ${message}\n${panel.log}`);
}

async function stop(panel) {
    if (isWindows) {
        // There is no Ctrl+C to send from here.
        execFileSync('taskkill', ['/PID', String(panel.pid), '/T', '/F']);
        await panel.ended;
    } else {
        panel.kill('SIGINT');
        check((await panel.ended) === 0, 'Ctrl+C stops the panel');
    }
}

async function request(path, form) {
    const response = await fetch(url + path, {
        method: form ? 'POST' : 'GET',
        redirect: 'manual',
        headers: {
            origin: url,
            cookie: [...cookies].map(([name, value]) => `${name}=${value}`).join('; '),
            'x-xsrf-token': decodeURIComponent(cookies.get('XSRF-TOKEN') ?? ''),
        },
        body: form && new URLSearchParams(form),
    });

    for (const cookie of response.headers.getSetCookie()) {
        const [, name, value] = cookie.match(/^([^=]+)=([^;]*)/);
        cookies.set(name, value);
    }

    return { status: response.status, location: response.headers.get('location'), body: await response.text() };
}

const git = (...args) =>
    execFileSync('git', ['-c', 'user.name=T', '-c', 'user.email=t@example.com', ...args], { cwd: repository });
const requested = () => (existsSync(opened) ? readFileSync(opened, 'utf8').trim().split('\n') : []);
const page = async (path) => (await request(path)).status;

mkdirSync(tools);

for (const tool of isWindows ? [] : ['xdg-open', 'open', 'zenity']) {
    writeFileSync(join(tools, tool), `#!/bin/sh\necho "${tool}" "$@" >> "${opened}"\n`, { mode: 0o755 });
}

mkdirSync(repository);
git('init', '--quiet', '--initial-branch', 'main');
writeFileSync(join(repository, 'lib.rs'), 'pub fn first() -> u8 {\n    1\n}\n');
git('add', '.');
git('commit', '--quiet', '-m', 'one');
git('switch', '--quiet', '-c', 'feature');
writeFileSync(
    join(repository, 'lib.rs'),
    'pub fn first() -> u8 {\n    2\n}\n\npub fn second() -> u8 {\n    first()\n}\n',
);
git('commit', '--quiet', '-a', '-m', 'two');

let panel = start();

try {
    await until(() => panel.log.includes(url), 'the panel starts', panel);

    if (!isWindows) {
        await until(() => requested().some((line) => line.endsWith(`open ${url}`)), 'the browser opens', panel);
    }

    for (const path of ['/', '/repositories', '/reviews', '/diagnostics', '/up']) {
        check((await page(path)) === 200, `${path} opens`);
    }

    const script = readdirSync(join(folder, 'public', 'build', 'assets')).find((file) => file.endsWith('.js'));
    check((await page(`/build/assets/${script}`)) === 200, 'the assets are served');

    const second = start({ port: port + 1 });
    check(
        (await second.ended) === 0 && second.log.includes(`já está rodando em ${url}`),
        'a second start leads to the running panel',
    );

    if (!isWindows) {
        await until(
            () => requested().filter((line) => line.endsWith(`open ${url}`)).length === 2,
            'the second start opens the browser too',
            second,
        );
    }

    const alone = join(root, 'sozinho');
    mkdirSync(alone);
    copyFileSync(join(folder, program), join(alone, program));
    const incomplete = start({ from: alone });
    check(
        (await incomplete.ended) === 1 && incomplete.log.includes('Extraia o pacote inteiro'),
        'the program alone asks for the whole package',
    );

    if (process.platform === 'linux') {
        check(
            requested().some((line) => line.startsWith('zenity --error')),
            'an error without a terminal opens a window',
        );
    }

    await request('/repositories', { path: repository, name: 'projeto', default_branch: 'main' });
    const review = await request('/reviews', { repository_id: 1, base: 'main', head: 'feature' });
    check(review.location?.endsWith('/reviews/1'), 'a review is opened');
    // Only the queue worker writes the script...
    await until(
        async () => (await request('/reviews/1')).body.includes('second'),
        'the worker writes the script',
        panel,
    );

    await stop(panel);
    check(existsSync(join(data, 'storage', 'app', 'database.sqlite')), 'the database is in the data folder');

    panel = start();
    await until(() => panel.log.includes(url), 'the panel starts again', panel);
    check((await page('/reviews/1')) === 200, 'the review is still there');
    await stop(panel);
} catch (error) {
    console.error(panel.log);
    panel.kill();
    throw error;
}
