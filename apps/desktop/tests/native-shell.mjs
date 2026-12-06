// The native shell, on the real executable: start with Windows, close to the tray, start in the
// background, the background worker, and one running Muro for each data directory. It talks to the shell's `request` command from the
// page (window.__TAURI_INTERNALS__.invoke) and through the Sync interface. It asks the window
// to close the way the operating system does: WM_CLOSE posted to it. Whether the window is shown is
// read from user32 (IsWindowVisible): document.visibilityState stays 'visible' in WebView2 when
// its host window is hidden, so it says nothing here.
//
// A registry that is held while the window asks (section 8): a source that takes seconds to answer makes a check hold the
// registry lock that long. It is a git clone of a local server that accepts the connection and hangs up after a while.
//
// Not covered here: the tray menu itself, and the kept place and theme, which .github/scripts/desktop-smoke.ps1 covers.
//
// Runs in the release (checks in .github/release.json), on the program it built. Its engine must open a debugging port of its own choice
// (--remote-debugging-port=0, by the policy AdditionalBrowserArguments of WebView2, as the release sets it): the port is read
// from the engine's folder, one for each data directory.
import { chromium } from '@playwright/test';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { setTimeout as delay } from 'node:timers/promises';
import { mkdtemp, mkdir, writeFile, readFile, rm } from 'node:fs/promises';
import { randomBytes } from 'node:crypto';
import { existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { createServer } from 'node:net';
import { resolve, join, dirname } from 'node:path';
import assert from 'node:assert/strict';

const executable = resolve(process.env.MURO_DESKTOP_EXE || 'target/debug/muro-desktop.exe');
const ctl = [join(dirname(executable), 'tools', 'muroctl.exe'), join(dirname(executable), 'muroctl.exe')].find(existsSync);
assert.ok(existsSync(executable) && ctl, `${executable} and its muroctl.exe are built`);
const root = await mkdtemp(join(tmpdir(), 'muro-native-shell-'));
const data = join(root, 'data'), profile = join(root, 'opencode'), artifact = join(root, 'package');
await Promise.all([mkdir(data), mkdir(profile), mkdir(artifact)]);
await writeFile(join(profile, 'opencode.json'), '{}');
await writeFile(join(artifact, 'package.json'), JSON.stringify({ name: 'muro-native-shell-smoke', version: '1.0.0', type: 'module', main: 'index.js' }));
await writeFile(join(artifact, 'index.js'), 'export default async () => ({});\n');

// A Run value of this test's own, deleted in the finally: never the real one, named `Muro`.
const valueName = `MuroTest-${randomBytes(6).toString('hex')}`;
const runKey = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run';
const reg = join(process.env.SystemRoot, 'System32', 'reg.exe');
const runValue = () => {
  const result = spawnSync(reg, ['query', runKey, '/v', valueName], { encoding: 'utf8' });
  if (result.status === 1) return null;
  assert.equal(result.status, 0, result.stderr);
  const line = result.stdout.split(/\r?\n/).find(l => l.trim().startsWith(valueName));
  return line.trim().slice(valueName.length).trim().replace(/^REG_SZ\s+/, '');
};
const command = `"${executable}" --background`;
const sameText = (a, b) => a?.toLowerCase() === b.toLowerCase();

// The main window of a process, found and closed through user32.
const windowScript = join(root, 'window.ps1');
await writeFile(windowScript, `param([uint32]$ProcessId, [string]$Action, [int]$Milliseconds = 0)
$source = @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class MuroWindow {
  delegate bool EnumProc(IntPtr window, IntPtr parameter);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr parameter);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int count);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
  public static IntPtr Find(uint process, string name) {
    IntPtr found = IntPtr.Zero;
    EnumWindows(delegate (IntPtr window, IntPtr parameter) {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      if (owner != process) return true;
      StringBuilder text = new StringBuilder(256);
      GetClassName(window, text, 256);
      if (text.ToString() != name) return true;
      found = window;
      return false;
    }, IntPtr.Zero);
    return found;
  }
  public static bool Visible(IntPtr window) { return IsWindowVisible(window); }
  public static void Close(IntPtr window) { PostMessage(window, 0x0010, IntPtr.Zero, IntPtr.Zero); }
}
'@
Add-Type -TypeDefinition $source
$found = $false; $visible = $false; $posted = $false
$end = [DateTime]::UtcNow.AddMilliseconds($Milliseconds)
do {
  $window = [MuroWindow]::Find($ProcessId, 'Tauri Window')
  if ($window -ne [IntPtr]::Zero) {
    $found = $true
    if ([MuroWindow]::Visible($window)) { $visible = $true }
    if ($Action -eq 'close') { [MuroWindow]::Close($window); $posted = $true; break }
  }
  if ($Milliseconds -gt 0) { Start-Sleep -Milliseconds 100 }
} while ([DateTime]::UtcNow -lt $end)
@{ found = $found; visible = $visible; posted = $posted } | ConvertTo-Json -Compress
`);
/** action 'look': whether the window exists and whether it was visible at any moment of the next
 *  \`milliseconds\`; 'close': posts WM_CLOSE to it, as the close button does. */
const windowOf = (app, action, milliseconds = 0) => {
  const result = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', windowScript,
    '-ProcessId', String(app.pid), '-Action', action, '-Milliseconds', String(milliseconds)], { encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr + result.stdout);
  return JSON.parse(result.stdout.trim().split(/\r?\n/).pop());
};

const until = async (what, check, timeout = 60000) => {
  const end = Date.now() + timeout;
  let last;
  for (;;) {
    try { const value = await check(); if (value) return value; } catch (error) { last = error; }
    if (Date.now() > end) throw Error(`Timed out: ${what}${last ? `: ${last.message}` : ''}`);
    await delay(200);
  }
};
const exited = async (app, ms) => {
  if (app.exitCode !== null) return true;
  return Promise.race([once(app, 'exit').then(() => true), delay(ms).then(() => false)]);
};
const json = async file => JSON.parse(await readFile(file, 'utf8'));
const automation = () => json(join(data, 'automation-status.json'));

async function writeRegistry(dataDir, action, payloadOf) {
  const file = join(root, 'payload.json');
  // The packaged program records its own Python in a new registry, so its revision is not 0.
  const read = spawnSync(ctl, ['--data', dataDir, 'request', 'registry'], { encoding: 'utf8' });
  assert.equal(read.status, 0, read.stderr);
  const registry = JSON.parse(read.stdout);
  await writeFile(file, JSON.stringify({ revision: registry.revision, ...payloadOf(registry) }));
  const done = spawnSync(ctl, ['--data', dataDir, 'request', action, '--input', file], { encoding: 'utf8' });
  assert.equal(done.status, 0, done.stderr);
}

const running = new Set();
/** Starts the executable with `args` and reaches its page over CDP. The window is not hidden by the
 *  operating system's start-up flags: whether it shows is the shell's own doing. */
async function launch(args = [], { dataDir = data } = {}) {
  const portFile = join(dataDir, 'webview', 'EBWebView', 'DevToolsActivePort');
  await rm(portFile, { force: true });
  const app = spawn(executable, args, {
    env: { ...process.env, MURO_DATA_DIR: dataDir, MURO_AUTOSTART_NAME: valueName },
    stdio: 'pipe', windowsHide: false,
  });
  running.add(app);
  let output = '';
  app.stdout.on('data', b => output += b); app.stderr.on('data', b => output += b);
  try {
    const endpoint = await until('CDP', async () => {
      if (app.exitCode !== null) throw Error(`App exited ${app.exitCode}: ${output}`);
      const at = `http://127.0.0.1:${(await readFile(portFile, 'utf8')).split('\n')[0].trim()}`;
      return (await fetch(`${at}/json/version`)).ok && at;
    });
    const browser = await chromium.connectOverCDP(endpoint);
    // The page that has the shell's bridge, asked again of every page there is at each turn. A wait inside the first page found
    // (page.waitForFunction) once ended the release build after 30 s with nothing said: it goes by the page's frames, which a window
    // still hidden need not draw, and it stays with a page the engine may have made anew while it started.
    const pages = () => browser.contexts().flatMap(c => c.pages()).filter(p => !p.url().startsWith('devtools:'));
    const page = await until('the shell in the page', async () => {
      for (const p of pages()) if (await p.evaluate(() => typeof window.__TAURI_INTERNALS__?.invoke === 'function').catch(() => false)) return p;
      throw Error(`no page has it yet (${pages().map(p => p.url()).join(', ') || 'no page'})`);
    });
    // Straight to the shell's command: the registry answers one writer at a time, and waiting for it is the shell's own doing.
    const call = (action, payload = {}) => page.evaluate(([a, p]) => window.__TAURI_INTERNALS__.invoke('request', { action: a, payload: p }), [action, payload]);
    const save = async (action, key, value) => call(action, { revision: (await call('registry')).revision, [key]: value });
    const settings = async changes => {
      const registry = await call('registry');
      return call('settings', { revision: registry.revision, settings: { ...registry.settings, ...changes } });
    };
    return { app, browser, page, call, save, settings, output: () => output };
  } catch (error) { app.kill(); console.error(output); throw error; }
}
/** Posts WM_CLOSE and returns whether the process ended within `ms`. */
const closeWindow = async (run, ms) => { windowOf(run.app, 'close'); return exited(run.app, ms); };

/** Starts the executable again, as a user does with a Muro already running, and gives it `ms` to end
 *  on its own: whether it did, its exit code, how long it took and what it printed. */
async function startAgain(args = [], dataDir = data, ms = 5000) {
  const began = Date.now();
  const app = spawn(executable, args, {
    env: { ...process.env, MURO_DATA_DIR: dataDir, MURO_AUTOSTART_NAME: valueName },
    stdio: 'pipe', windowsHide: false,
  });
  running.add(app);
  let output = '';
  app.stdout.on('data', b => output += b); app.stderr.on('data', b => output += b);
  const ended = await exited(app, ms);
  const took = Date.now() - began;
  if (!ended) app.kill();
  running.delete(app);
  return { ended, code: app.exitCode, took, output };
}

/** How many backends (muroctl) serve `dir` right now, whoever started them. */
const backends = dir => {
  const result = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command',
    `@(Get-CimInstance Win32_Process -Filter "Name='muroctl.exe'" | Where-Object { $_.CommandLine.Contains($env:MURO_PROBE) }).Count`],
    { encoding: 'utf8', env: { ...process.env, MURO_PROBE: dir } });
  assert.equal(result.status, 0, result.stderr);
  return Number(result.stdout.trim());
};

const results = [];
// What section 8 starts and the finally ends: the processes that hold the registry, and the server that never answers.
const holders = [];
const stalledConnections = new Set();
let stall;
try {
  // 1. Started as a user starts it: the window is shown once the backend answers.
  const first = await launch();
  await until('window shown', () => windowOf(first.app, 'look').visible);
  results.push('window shown without --background');

  // 2. Start with Windows: the shell answers `autostart` and `set_autostart` itself.
  assert.equal((await first.call('registry')).settings.close_to_tray, true);
  assert.deepEqual(await first.call('autostart'), { supported: true, enabled: false, current: false });
  assert.equal(runValue(), null);
  assert.deepEqual(await first.call('set_autostart', { enabled: true }), { supported: true, enabled: true, current: true });
  assert.ok(sameText(runValue(), command), `Run value ${runValue()} is not ${command}`);
  assert.deepEqual(await first.call('autostart'), { supported: true, enabled: true, current: true });
  assert.deepEqual(await first.call('set_autostart', { enabled: false }), { supported: true, enabled: false, current: false });
  assert.equal(runValue(), null);
  for (const enabled of ['yes', null, undefined]) {
    await assert.rejects(first.call('set_autostart', { enabled }), /enabled must be a boolean/);
  }
  assert.equal(runValue(), null);
  results.push('autostart on and off in the Run key, refused unless a boolean');

  // 3. The worker's first pass: a check that only looks, as automatic sync is off. Empty registry.
  const idle = await until('first pass', automation);
  assert.deepEqual([idle.action, idle.status, idle.message], ['Background check', 'complete', 'Everything is in sync']);
  results.push('worker checks at start without applying when auto_sync is off');

  // 4. Seed the registry: one harness over a profile folder, one plugin built for it.
  await first.save('save_target', 'target', { id: 'oc', harness: 'opencode', name: 'OpenCode shell test', root: profile, executable: '', exclusive: true, enabled: true });
  await first.save('save_plugin', 'plugin', { id: 'example', name: 'Example', source: artifact, policy: 'pinned', pinned_version: '1.0.0', targets: ['oc'], distributions: [{ harness: 'opencode', path: artifact, version: '1.0.0' }] });
  const plugins = async () => ((await json(join(profile, 'opencode.json'))).plugins ?? []).length;

  // 4b. Whoever asks for it, a sync_now goes through the shell's gate and runs after the one in
  // progress. Alone, the registry refuses the second writer with "Registry is busy". The worker's own
  // reads can take that lock for a moment too, so a round with a refusal is tried again: without the
  // gate every round has one.
  const raw = () => first.page.evaluate(() => window.__TAURI_INTERNALS__.invoke('request', { action: 'sync_now', payload: { apply: false } }));
  let refused = [];
  for (let round = 0; round < 3; round++) {
    refused = (await Promise.allSettled([raw(), raw(), raw()])).filter(r => r.status === 'rejected').map(r => String(r.reason));
    if (refused.length === 0) break;
  }
  assert.deepEqual(refused, [], 'simultaneous sync_now calls were not run one after the other');
  results.push('simultaneous sync_now requests run one after the other');

  // 5. Closing the window: with close_to_tray the process stays and the window is hidden.
  assert.equal(await closeWindow(first, 1000), false, 'closed with close_to_tray on');
  const hidden = windowOf(first.app, 'look');
  assert.deepEqual([hidden.found, hidden.visible], [true, false]);

  // 5a. The window that was hidden reads the registry again when it is shown: what the worker did meanwhile shows. Hidden,
  // the page asks nothing by itself, so its calls of the shell's command (which go over ipc.localhost) are counted.
  const calls = () => first.page.evaluate(() => performance.getEntriesByType('resource').filter(e => new URL(e.name).host === 'ipc.localhost' && new URL(e.name).pathname === '/request').length);
  const callsHidden = await calls();

  // 5b. One Muro for each data directory. Started again while it waits in the tray, Muro shows the
  // window of the one that runs; the new process ends by itself, with no error and no second backend.
  assert.equal(backends(data), 1);
  const again = await startAgain();
  assert.deepEqual([again.ended, again.code, again.output], [true, 0, ''], `second start: ${JSON.stringify(again)}`);
  assert.ok(again.took < 5000, `second start took ${again.took} ms`);
  await until('first window shown by the second start', () => windowOf(first.app, 'look').visible, 5000);
  await until('the window shown again reads the registry again', async () => await calls() > callsHidden, 10000);
  results.push('a window that is shown again reads the registry again');
  assert.equal(backends(data), 1, 'a second backend was started');
  results.push('a second start for the same data directory ends with 0 and shows the window that runs');

  // Started with Windows (--background) while Muro runs: it ends and shows nothing.
  assert.equal(await closeWindow(first, 1000), false, 'closed with close_to_tray on');
  assert.equal(windowOf(first.app, 'look').visible, false);
  const quiet = await startAgain(['--background']);
  assert.deepEqual([quiet.ended, quiet.code, quiet.output], [true, 0, ''], `second start with --background: ${JSON.stringify(quiet)}`);
  const stillHidden = windowOf(first.app, 'look', 1500);
  assert.deepEqual([stillHidden.found, stillHidden.visible], [true, false], 'a window was shown by --background');
  assert.equal(backends(data), 1);
  results.push('a second start with --background ends with 0 and shows nothing');

  // Another data directory is another Muro: its own backend and window, the first one untouched.
  const otherData = join(root, 'other-data');
  const other = await launch([], { dataDir: otherData });
  await until('window of the other data directory', () => windowOf(other.app, 'look').visible);
  assert.equal((await other.call('snapshot')).data_dir, otherData);
  assert.equal(backends(otherData), 1);
  assert.equal(backends(data), 1);
  assert.equal(first.app.exitCode, null);
  assert.equal(windowOf(first.app, 'look').visible, false, 'the other Muro woke the first one');
  await other.settings({ close_to_tray: false });
  assert.equal(await closeWindow(other, 3000), true, 'the other Muro did not end');
  await other.browser.close().catch(() => {});
  running.delete(other.app);
  results.push('another data directory starts its own backend and window');

  await first.settings({ close_to_tray: false });
  assert.equal(await closeWindow(first, 3000), true, 'still running after close with close_to_tray off');
  await first.browser.close().catch(() => {});
  running.delete(first.app);
  results.push('close hides the window with close_to_tray on and ends the process with it off');

  // 6. --background: no window. The value that names another copy of Muro is repaired at start.
  spawnSync(reg, ['add', runKey, '/v', valueName, '/t', 'REG_SZ', '/d', '"C:\\Muro Old\\Muro.exe" --background', '/f']);
  const second = await launch(['--background']);
  // The repair runs beside the window, on a thread of its own, so it is waited for.
  await until('the Run value is repaired', () => sameText(runValue(), command), 10000).catch(() => assert.fail(`Run value not repaired: ${runValue()}`));
  // The worker has run once the status shows what it found: by then setup is over.
  const waiting = await until('background check', async () => { const s = await automation(); return s.message === '1 change waiting' && s; });
  assert.deepEqual([waiting.action, waiting.status], ['Background check', 'complete']);
  const look = windowOf(second.app, 'look', 1500);
  assert.deepEqual([look.found, look.visible], [true, false], 'a window was shown with --background');
  assert.equal(await plugins(), 0, 'applied with auto_sync off');
  results.push('--background starts without a window; a value of another copy is repaired; a check leaves the plugin uninstalled');

  // 7. Enable automatic sync between launches so only the startup pass can install the plugin.
  assert.equal(await closeWindow(second, 3000), true);
  await second.browser.close().catch(() => {});
  running.delete(second.app);
  await writeRegistry(data, 'settings', registry => ({ settings: { ...registry.settings, auto_sync: true } }));
  // A value that names another Muro that is still there is left to it: a development build or a
  // portable copy that starts does not become the one that starts with Windows.
  const installed = `"${process.execPath}" --background`;
  spawnSync(reg, ['add', runKey, '/v', valueName, '/t', 'REG_SZ', '/d', installed, '/f']);
  const third = await launch(['--background']);
  const applied = await until('automatic sync', async () => { const s = await automation(); return s.action === 'Automatic sync' && s; });
  assert.deepEqual([applied.status, applied.message], ['complete', '1 change applied']);
  assert.equal(await plugins(), 1);
  assert.ok(sameText(runValue(), installed), `a value of another existing executable was taken over: ${runValue()}`);
  assert.equal(await closeWindow(third, 3000), true);
  await third.browser.close().catch(() => {});
  running.delete(third.app);
  results.push('worker applies at start when auto_sync is on; a value naming another existing executable is left alone');

  // 8. A registry that is held while the window asks. `muroctl request check` is another process that holds it for as long as the
  // source takes to answer; `sync_now` is the shell's own worker doing the same.
  let stallMs = 6000;
  stall = createServer(socket => {
    socket.on('error', () => {});
    if (stallMs === null) {
      stalledConnections.add(socket);
      socket.once('close', () => stalledConnections.delete(socket));
    } else {
      setTimeout(() => socket.destroy(), stallMs);
    }
  });
  const releaseStall = () => {
    stallMs = 6000;
    for (const socket of stalledConnections) socket.destroy();
  };
  await new Promise(done => stall.listen(0, '127.0.0.1', done));
  const slowData = join(root, 'slow-data'), slowProfile = join(root, 'slow-profile');
  await mkdir(slowProfile);
  await writeFile(join(slowProfile, 'opencode.json'), '{}');
  await writeRegistry(slowData, 'save_target', () => ({ target: { id: 'slow-oc', harness: 'opencode', name: 'OpenCode slow test', root: slowProfile, executable: '', exclusive: false, enabled: true } }));
  await writeRegistry(slowData, 'save_plugin', () => ({ plugin: { id: 'slow', name: 'Slow source', source: `https://127.0.0.1:${stall.address().port}/slow/plugin.git`, policy: 'pinned', pinned_version: 'v1', targets: [], distributions: [] } }));
  const slowOnly = join(root, 'slow-source-only.json');
  await writeFile(slowOnly, JSON.stringify({ plugin_ids: ['slow'] }));
  const startHolder = () => { const holder = spawn(ctl, ['--data', slowData, 'request', 'check', '--input', slowOnly], { stdio: 'ignore', windowsHide: true }); holders.push(holder); return holder; };
  const registryBusy = () => /Registry is busy/.test(spawnSync(ctl, ['--data', slowData, 'request', 'registry'], { encoding: 'utf8' }).stderr);
  // A check that meets another reader at its start is refused and ends, the probe's own included: it is given a second alone, and started again.
  const holdRegistry = async (controlled = false) => {
    let holder;
    await until('the registry is held', async () => {
      if (!holder || holder.exitCode !== null) { holder = startHolder(); await delay(1000); }
      return holder.exitCode === null && (!controlled || stalledConnections.size > 0) && registryBusy();
    }, 30000);
    return holder;
  };
  const slowAutomation = () => json(join(slowData, 'automation-status.json'));

  // 8a. Muro starts while another process holds the registry: it waits for it, and shows its page.
  await holdRegistry();
  const slow = await launch([], { dataDir: slowData });
  const goTo = async view => {
    await slow.page.locator('[data-window-control="close"]').waitFor({ timeout: 60000 });
    await slow.page.keyboard.press('Control+k');
    await slow.page.getByRole('dialog').waitFor();
    await slow.page.keyboard.type(`go to ${view}`);
    await slow.page.keyboard.press('Enter');
  };
  await slow.page.locator('[data-window-control="close"]').waitFor({ timeout: 60000 });
  await slow.call('snapshot');
  results.push('a launch while the registry is held waits for it and shows its page');

  // 8b. The worker's first check could not resolve the source: the run is a failed one, with the plugin's name.
  const first8 = await until('the worker checked', async () => { const s = await slowAutomation(); return s.action === 'Background check' && s; }, 60000);
  assert.deepEqual([first8.status, first8.message], ['failed', 'Sources not checked: Slow source']);
  const recorded = await json(join(slowData, 'sync-status.json'));
  assert.deepEqual([recorded.errors, recorded.pending, recorded.blockers], [1, 0, 0]);
  results.push('a check that could not resolve a source is recorded as failed, with its name, and counted in sync-status.json');

  // 8c. The window opens on the last recorded check while another process still holds the registry.
  await slow.page.addInitScript(() => {
    window.__unavailable = false;
    new MutationObserver(() => { if (document.body?.innerText.includes('Registry not available')) window.__unavailable = true; }).observe(document, { subtree: true, childList: true, characterData: true });
  });
  stallMs = null;
  const externalCheck = await holdRegistry(true);
  await slow.page.reload();
  await goTo('sync');
  await slow.page.getByText('1 source could not be checked').first().waitFor({ timeout: 15000 });
  assert.ok(externalCheck.exitCode === null && stalledConnections.size > 0 && registryBusy(),
    'the page opened after the external check released the registry');
  assert.equal(await slow.page.evaluate(() => window.__unavailable), false, 'the page said the registry is not available');
  releaseStall();
  assert.equal(await exited(externalCheck, 30000), true);
  results.push('the window opens on the recorded check while another process holds the registry');

  // 8d. Snapshot also answers during the shell's own sync. Requests that take the writer
  // lock wait for Sync, even past the 15 seconds of the registry's busy retry.
  stallMs = null;
  const before = Number((await slowAutomation()).time);
  const syncing = slow.call('sync_now', { apply: false });
  syncing.catch(() => {});
  await until('the sync is holding the registry', () => stalledConnections.size > 0 && registryBusy());
  let registryFinished = false;
  const registryRequest = slow.call('registry').finally(() => { registryFinished = true; });
  registryRequest.catch(() => {});
  const snapshot = await Promise.race([
    slow.call('snapshot'),
    delay(10000).then(() => assert.fail('Snapshot did not answer during Sync')),
  ]);
  assert.equal(snapshot.registry.plugins.length, 1);
  assert.equal(registryFinished, false, 'the registry request finished before Snapshot');
  await delay(16000);
  assert.equal(registryFinished, false, 'the registry request finished while Sync held the writer lock');
  assert.ok(stalledConnections.size > 0 && registryBusy(), 'Sync stopped holding the registry before the test released it');
  releaseStall();
  const result = await syncing;
  assert.equal((await registryRequest).plugins.length, 1);
  assert.equal(result.errors.length, 1);
  assert.ok(Number((await slowAutomation()).time) > before);
  results.push('Snapshot answers during Sync and a request that needs the writer lock waits for Sync to finish');

  // Confirm Apply in the UI while another process holds the registry. The review must get
  // out of the way before that writer returns, and the same operation must finish afterwards.
  await slow.save('save_plugin', 'plugin', { id: 'example', name: 'Example', source: artifact, policy: 'pinned', pinned_version: '1.0.0', targets: ['slow-oc'], distributions: [{ harness: 'opencode', path: artifact, version: '1.0.0' }] });
  await slow.call('check', { plugin_ids: ['example'] });
  await slow.page.reload();
  await goTo('sync');
  await slow.page.getByRole('button', { name: 'Review', exact: true }).click();
  const review = slow.page.getByRole('dialog', { name: 'Review changes' });
  await review.waitFor();
  stallMs = null;
  const applyHolder = await holdRegistry(true);
  await review.getByRole('button', { name: 'Apply 1 change', exact: true }).click();
  await review.waitFor({ state: 'hidden', timeout: 5000 });
  await goTo('activity');
  await slow.page.getByRole('heading', { name: 'Activity', exact: true }).waitFor({ timeout: 5000 });
  await slow.page.getByText('Applying 1 change…', { exact: true }).waitFor({ timeout: 5000 });
  assert.ok(applyHolder.exitCode === null && stalledConnections.size > 0 && registryBusy(), 'Apply finished waiting before Activity opened');
  releaseStall();
  assert.equal(await exited(applyHolder, 30000), true);
  await until('the confirmed plugin is installed', async () => (await json(join(slowProfile, 'opencode.json'))).plugins?.length === 1);
  await slow.page.getByText('1 change applied.', { exact: true }).waitFor({ timeout: 5000 });
  await slow.page.getByText('Applying 1 change…', { exact: true }).waitFor({ state: 'hidden' });
  results.push('Apply closes its review immediately, stays visible in Activity and finishes in the background');

  // Changing the registry after Review makes Apply refuse the saved plan. A reinstall must
  // be reviewed again in the same scope, even when the ordinary Sync plan has no change.
  await goTo('sync');
  await slow.page.getByRole('button', { name: 'Example', exact: true }).click();
  const example = slow.page.getByRole('dialog', { name: 'Example', exact: true });
  await example.getByRole('button', { name: 'Other actions', exact: true }).click();
  await example.getByRole('button', { name: 'Plan a reinstall', exact: true }).click();
  const reinstall = slow.page.getByRole('dialog', { name: 'Reinstall Example', exact: true });
  const confirmReinstall = reinstall.getByRole('button', { name: 'Reinstall Example', exact: true });
  await reinstall.waitFor();
  await slow.settings({ interval_minutes: 120 });
  const completedSyncs = async () => (await slow.call('snapshot')).activity
    .filter(event => event.action === 'sync' && event.status === 'complete').length;
  const completedBeforeReinstall = await completedSyncs();
  await confirmReinstall.click();
  await slow.page.getByText('That did not complete: Registry revision changed; calculate a new plan', { exact: true }).waitFor();
  await confirmReinstall.waitFor();
  assert.equal(await completedSyncs(), completedBeforeReinstall, 'the refused reinstall ran without fresh confirmation');
  await confirmReinstall.click();
  await reinstall.waitFor({ state: 'hidden' });
  await slow.page.waitForFunction(() => document.activeElement?.matches('[data-slot="app-shell-content"]'));
  await until('the reviewed reinstall completed', async () => await completedSyncs() === completedBeforeReinstall + 1);
  results.push('a refused reinstall gets a new scoped review and returns focus to the page after confirmation');

  // 8e. Close with "Keep running when the window is closed" off, in the middle of a sync: the window goes at once, the process
  // waits for the sync (and records it) and then ends. Before, a registry that was busy meant "stay".
  stallMs = null;
  await slow.settings({ close_to_tray: false });
  const earlier = Number((await slowAutomation()).time);
  const midSync = slow.call('sync_now', { apply: false });
  midSync.catch(() => {});
  await until('the closing sync is holding the registry', () => stalledConnections.size > 0 && registryBusy());
  windowOf(slow.app, 'close');
  assert.equal(windowOf(slow.app, 'look').visible, false, 'the window stayed');
  assert.equal(await exited(slow.app, 2500), false, 'it ended in the middle of the sync');
  releaseStall();
  assert.equal(await exited(slow.app, 40000), true, 'it did not end after the sync');
  const ended = await slowAutomation();
  assert.ok(Number(ended.time) > earlier, 'the sync was cut off before it recorded itself');
  assert.equal(ended.message, 'Sources not checked: Slow source');
  await slow.browser.close().catch(() => {});
  running.delete(slow.app);
  results.push('a close with the setting off ends Muro after the sync in progress, while the registry is held');
  console.log(JSON.stringify({ status: 'pass', test: 'native shell: autostart, close to tray, background start, worker, one running Muro, a held registry', checks: results, data_dir: root }));
} catch (e) {
  throw e;
} finally {
  for (const app of running) app.kill();
  for (const holder of holders) holder.kill();
  for (const socket of stalledConnections) socket.destroy();
  stall?.close();
  spawnSync(reg, ['delete', runKey, '/v', valueName, '/f']);
  await delay(500);
  await rm(root, { recursive: true, force: true }).catch(() => {});
}
