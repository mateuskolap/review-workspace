// Starts an extracted package the way a reviewer would, reviews a small repository in it, and starts it again.
//
// Usage: node scripts/smoke-test.mjs <package folder>
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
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

const check = (condition, message) => {
    if (!condition) {
        throw new Error(message);
    }

    console.log(`ok: ${message}`);
};

function start() {
    const panel = spawn(join(folder, `review-workspace${isWindows ? '.exe' : ''}`), {
        // The settings of another project must not reach the panel.
        env: {
            ...process.env,
            REVIEW_WORKSPACE_DATA: data,
            REVIEW_WORKSPACE_PORT: port,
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
const page = async (path) => (await request(path)).status;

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

    for (const path of ['/', '/repositories', '/reviews', '/diagnostics', '/up']) {
        check((await page(path)) === 200, `${path} opens`);
    }

    const script = readdirSync(join(folder, 'public', 'build', 'assets')).find((file) => file.endsWith('.js'));
    check((await page(`/build/assets/${script}`)) === 200, 'the assets are served');

    const second = start();
    check((await second.ended) === 1 && second.log.includes('já está rodando'), 'a second panel is refused');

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
