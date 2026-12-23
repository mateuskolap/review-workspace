// Starts the installed desktop app, has the AI work on something, closes the app, and checks that nothing is left.
//
// Usage: node scripts/smoke-desktop.mjs <the app's program>
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

const isWindows = process.platform === 'win32';
const program = resolve(process.argv[2]);
const port = 8124;
const url = `http://127.0.0.1:${port}`;
const root = mkdtempSync(join(tmpdir(), 'aplicativo é #1 '));
const cookies = new Map();

const check = (condition, message) => {
    if (!condition) {
        throw new Error(message);
    }

    console.log(`ok: ${message}`);
};

async function until(condition, message, seconds = 60) {
    for (let attempt = 0; attempt < seconds * 10; attempt++) {
        if (await condition()) {
            return check(true, message);
        }

        await sleep(100);
    }

    throw new Error(`timed out: ${message}\n${log}`);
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

    return response.status;
}

const answers = () => request('/up').then((status) => status === 200, () => false); // prettier-ignore
const runs = (id) => {
    try {
        process.kill(id, 0);

        return true;
    } catch {
        return false;
    }
};

// An agent that starts a program of its own, as Claude Code does to run commands, and never answers.
const working = join(root, 'trabalhando.txt');
const script = join(root, 'agente.mjs');
const agent = join(root, isWindows ? 'claude.cmd' : 'claude');
writeFileSync(
    script,
    `import { spawn } from 'node:child_process';
import { writeFileSync } from 'node:fs';
if (process.argv.includes('--version')) { console.log('2.1.999 (Claude Code)'); process.exit(); }
const child = spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], { stdio: 'ignore', detached: ${!isWindows} });
writeFileSync(${JSON.stringify(working)}, process.pid + ' ' + child.pid);
setInterval(() => {}, 1000);
`,
);
writeFileSync(
    agent,
    // By its own folder: Windows does not read a batch file as UTF-8, and would lose the accent of the full path.
    isWindows
        ? `@"${process.execPath}" "%~dp0agente.mjs" %*\r\n`
        : `#!/bin/sh\nexec "${process.execPath}" "${script}" "$@"\n`,
    { mode: 0o755 },
);

const repository = join(root, 'projeto');
const git = (...args) =>
    execFileSync('git', ['-c', 'user.name=T', '-c', 'user.email=t@example.com', ...args], { cwd: repository });

mkdirSync(repository);
git('init', '--quiet', '--initial-branch', 'main');
writeFileSync(join(repository, 'lib.rs'), 'pub fn first() -> u8 {\n    1\n}\n');
git('add', '.');
git('commit', '--quiet', '-m', 'one');
git('switch', '--quiet', '-c', 'feature');
writeFileSync(join(repository, 'lib.rs'), 'pub fn first() -> u8 {\n    2\n}\n');
git('commit', '--quiet', '-a', '-m', 'two');

let log = '';

function start() {
    const app = spawn(program, [], {
        env: {
            ...process.env,
            REVIEW_WORKSPACE_DATA: join(root, 'dados'),
            REVIEW_WORKSPACE_PORT: port,
            CLAUDE_BINARY: agent,
        },
    });
    app.ended = new Promise((done) => app.on('exit', done));

    for (const stream of [app.stdout, app.stderr]) {
        stream.on('data', (chunk) => (log += chunk));
    }

    return app;
}

let app = start();

try {
    await until(answers, 'the app starts the panel');
    await request('/repositories');
    await request('/repositories', { path: repository, name: 'projeto', default_branch: 'main' });
    await request('/reviews', { repository_id: 1, base: 'main', head: 'feature' });
    await until(async () => (await request('/reviews/1/steps/1')) === 200, 'a review is opened');
    await request('/reviews/1/steps/1/explanation', { model: 'sonnet' });
    await until(() => existsSync(working), 'the AI starts working');
    // Time for the window to be on the screen, whose closing is what is tried on Windows.
    await sleep(3000);

    const agents = readFileSync(working, 'utf8').split(' ').map(Number);
    check(agents.every(runs), 'the AI is working');

    if (isWindows) {
        // Without /F it asks the window to close, as its button does.
        execFileSync('taskkill', ['/PID', String(app.pid)]);
    } else {
        app.kill('SIGTERM');
    }

    await until(() => !agents.some(runs), 'closing the app stops the AI and what it was running', 15);
    await until(async () => !(await answers()), 'the panel stops with the app', 15);
    await app.ended;

    app = start();
    await until(answers, 'the app opens again');
    check((await request('/reviews/1')) === 200, 'the review is still there');

    // A crash gives the app no chance to stop anything.
    app.kill('SIGKILL');
    await until(async () => !(await answers()), 'the panel stops when the app crashes', 15);
} catch (error) {
    console.error(log);
    app.kill('SIGKILL');
    throw error;
}
