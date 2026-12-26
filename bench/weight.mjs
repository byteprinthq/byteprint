// weight.mjs <address> <server or ''>: opens the first page and the page of a server in a fresh browser and says what came over the wire.
// DEVTOOLS=http://127.0.0.1:9300 takes a headless browser that runs already, for example on another machine.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const [base, server] = process.argv.slice(2);
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const ready = process.env.DEVTOOLS;
const chrome = process.env.CHROME ?? ['C:/Program Files/Google/Chrome/Application/chrome.exe', '/usr/bin/google-chrome', '/usr/bin/chromium'].find((one) => fs.existsSync(one));
const profile = !ready && fs.mkdtempSync(path.join(process.env.BENCH_TMP ?? os.tmpdir(), 'weight-'));
const browser = !ready && spawn(chrome, ['--headless=new', '--disable-gpu', '--remote-debugging-port=0', `--user-data-dir=${profile}`, 'about:blank'], { stdio: 'ignore' });
try {
    let port;
    for (let n = 0; n < 60 && !port && !ready; n++) {
        await wait(250);
        try { port = fs.readFileSync(`${profile}/DevToolsActivePort`, 'utf8').split('\n')[0]; } catch { /* not there yet */ }
    }
    const page = ready
        ? await (await fetch(`${ready}/json/new?about:blank`, { method: 'PUT' })).json()
        : (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((one) => one.type === 'page');
    const socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((done) => (socket.onopen = done));
    let last = 0, requests = 0, bytes = 0, at = 0;
    const open = new Map(), under = new Set();
    socket.onmessage = ({ data }) => {
        const said = JSON.parse(data);
        if (said.id) open.get(said.id)?.(said.result);
        if (said.method === 'Network.requestWillBeSent') { requests++; under.add(said.params.requestId); at = Date.now(); }
        if (said.method === 'Network.loadingFinished') { bytes += said.params.encodedDataLength; under.delete(said.params.requestId); at = Date.now(); }
        if (said.method === 'Network.loadingFailed') { under.delete(said.params.requestId); at = Date.now(); }
    };
    const send = (method, params = {}) => new Promise((done) => { open.set(++last, done); socket.send(JSON.stringify({ id: last, method, params })); });
    const run = async (expression) => (await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })).result?.value;
    await send('Page.enable');
    await send('Network.enable');
    await send('Page.navigate', { url: `${base}/auth/login` });
    await wait(2500);
    const body = JSON.stringify(JSON.stringify({ user: process.env.BENCH_NAME, password: process.env.BENCH_PASSWORD }));
    const answer = await run(`fetch('/sanctum/csrf-cookie').then(() => fetch('/auth/login', { method: 'POST', headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-XSRF-TOKEN': decodeURIComponent(document.cookie.match(/XSRF-TOKEN=([^;]+)/)[1]) }, body: ${body} })).then((r) => r.status)`);
    if (answer !== 200) throw new Error(`The sign-in was answered with ${answer}.`);
    for (const [name, to] of [['home', '/'], ...(server ? [['server', `/server/${server}`]] : [])]) {
        // Like somebody who comes for the first time, and once more for the time alone.
        await send('Network.clearBrowserCache');
        requests = bytes = 0;
        under.clear();
        at = Date.now();
        const begun = Date.now();
        await send('Page.navigate', { url: base + to });
        // Nothing under way and quiet for a second and a half: everything is there. What asks again and again ends the wait after 25 seconds.
        while ((under.size || Date.now() - at < 1500) && Date.now() - begun < 25000) await wait(100);
        const scripts = await run(`performance.getEntriesByType('resource').filter((r) => /\\/extensions\\//.test(r.name) && /assets/.test(r.name)).length`);
        console.log(`${name}_kb ${Math.round(bytes / 1024)}\n${name}_requests ${requests}\n${name}_extension_files ${scripts}\n${name}_ready_ms ${at - begun}`);
    }
    if (ready) await fetch(`${ready}/json/close/${page.id}`);
    socket.close();
} catch (error) {
    console.error(error.message);
    process.exitCode = 1;
}
if (!ready) {
    browser.kill();
    await wait(600);
    try { fs.rmSync(profile, { recursive: true, force: true }); } catch { /* Windows holds it a moment longer */ }
}
