import electron from 'electron';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { operationArgs, resolveCli } from './ipc-policy.mjs';

const { app, BrowserWindow, dialog, ipcMain, shell, nativeImage } = electron;

const here = path.dirname(fileURLToPath(import.meta.url));
const workspace = path.resolve(here, '..', '..', '..');
const MAX_OUTPUT = 32 * 1024 * 1024;

function finishSmoke(result, code) {
  const serialized = JSON.stringify(result);
  const resultArgument = process.argv.find((value) => value.startsWith('--smoke-result='));
  const resultPath = resultArgument?.slice('--smoke-result='.length) || process.env.OPENRECOVER_SMOKE_RESULT;
  if (resultPath) {
    fs.writeFileSync(resultPath, serialized, { encoding: 'utf8', flag: 'wx' });
  }
  console.log(serialized);
  app.exit(code);
}

function execute(operation, payload) {
  const database = path.join(app.getPath('userData'), 'openrecover.db');
  const executable = app.isPackaged
    ? path.join(process.resourcesPath, 'bin', process.platform === 'win32' ? 'openrecover.exe' : 'openrecover')
    : resolveCli(workspace, process.env.OPENRECOVER_CLI_PATH);
  const args = operationArgs(operation, payload, database);
  return new Promise((resolve, reject) => {
    const child = spawn(executable, args, { shell: false, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    child.stdout.setEncoding('utf8');
    child.stderr.setEncoding('utf8');
    let stdout = '';
    let stderr = '';
    let settled = false;
    const timeout = ['scan.run', 'acquire.run'].includes(operation) ? 600_000 : 120_000;
    const fail = (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      try { child.kill(); } catch {}
      reject(error);
    };
    const timer = setTimeout(() => fail(new Error(`Backend operation exceeded ${timeout / 60_000} minutes and was stopped. Some files may already be saved. Choose a smaller source folder or run this operation with the command-line tool for a larger scan.`)), timeout);
    const append = (current, chunk) => {
      const next = current + chunk.toString('utf8');
      if (Buffer.byteLength(next) > MAX_OUTPUT) throw new Error('Backend response exceeded the 32 MiB desktop limit. Some files may already be saved. Use a smaller case or source folder, or inspect this case with the command-line tool.');
      return next;
    };
    child.stdout.on('data', (chunk) => { if (!settled) try { stdout = append(stdout, chunk); } catch (error) { fail(error); } });
    child.stderr.on('data', (chunk) => { if (!settled) try { stderr = append(stderr, chunk); } catch (error) { fail(error); } });
    child.once('error', fail);
    child.once('close', (code) => {
      clearTimeout(timer);
      if (settled) return;
      settled = true;
      if (code !== 0) return reject(new Error(stderr.trim() || `Backend exited with code ${code}`));
      try { resolve(JSON.parse(stdout)); } catch { reject(new Error('Backend returned invalid JSON')); }
    });
  });
}

function createWindow(smokeTest = false) {
  const win = new BrowserWindow({
    width: 1440,
    height: 920,
    minWidth: 1060,
    minHeight: 680,
    backgroundColor: '#f5f7fa',
    show: false,
    webPreferences: {
      preload: path.join(here, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      webSecurity: true
    }
  });
  win.removeMenu();
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  win.webContents.on('will-navigate', (event) => event.preventDefault());
  win.loadFile(path.join(here, '..', 'dist', 'openrecover-desktop', 'browser', 'index.html'));
  if (smokeTest) {
    const timer = setTimeout(() => finishSmoke({ error: 'renderer smoke test timed out' }, 1), 30_000);
    win.webContents.once('did-fail-load', (_event, code, description) => {
      clearTimeout(timer);
      finishSmoke({ error: `renderer failed to load: ${code} ${description}` }, 1);
    });
    win.webContents.once('did-finish-load', async () => {
      clearTimeout(timer);
      const rendererReady = await win.webContents.executeJavaScript("Boolean(document.querySelector('openrecover-root .shell'))");
      const preloadBridge = await win.webContents.executeJavaScript("typeof window.openRecover?.invoke === 'function'");
      finishSmoke({ main_process: true, preload_bridge: preloadBridge, renderer_ready: rendererReady }, rendererReady && preloadBridge ? 0 : 1);
    });
  }
  if (!smokeTest) win.once('ready-to-show', () => win.show());
}

app.whenReady().then(() => {
  ipcMain.handle('openrecover:invoke', (_event, request) => {
    if (!request || typeof request !== 'object') throw new Error('Invalid request');
    return execute(request.operation, request.payload);
  });
  ipcMain.handle('openrecover:select-file', async () => {
    const result = await dialog.showOpenDialog({ properties: ['openFile'] });
    return result.canceled ? null : result.filePaths[0];
  });
  ipcMain.handle('openrecover:select-directory', async () => {
    const result = await dialog.showOpenDialog({ properties: ['openDirectory', 'createDirectory'] });
    return result.canceled ? null : result.filePaths[0];
  });
  ipcMain.handle('openrecover:default-paths', () => {
    const defaultOutput = path.join(app.getPath('userData'), 'recovered-output');
    try { fs.mkdirSync(defaultOutput, { recursive: true }); } catch {}
    const recycleBins = [];
    if (process.platform === 'win32') {
      for (const letter of ['C', 'D', 'E', 'F', 'G']) {
        const candidate = `${letter}:\\$Recycle.Bin`;
        try {
          if (fs.existsSync(candidate)) recycleBins.push(candidate);
        } catch {}
      }
    }
    return { defaultOutput, recycleBins };
  });
  ipcMain.handle('openrecover:read-image-data-url', async (_event, filePath) => {
    if (typeof filePath !== 'string' || !path.isAbsolute(filePath)) return null;
    try {
      const normalized = path.normalize(filePath);
      const stat = await fs.promises.stat(normalized);
      if (!stat.isFile() || stat.size === 0 || stat.size > 32 * 1024 * 1024) return null;
      const buf = await fs.promises.readFile(normalized);
      let mime = null;
      if (buf.length >= 3 && buf[0] === 0xff && buf[1] === 0xd8 && buf[2] === 0xff) {
        mime = 'image/jpeg';
      } else if (buf.length >= 8 && buf[0] === 0x89 && buf[1] === 0x50 && buf[2] === 0x4e && buf[3] === 0x47) {
        mime = 'image/png';
      } else if (buf.length >= 12 && buf.toString('ascii', 0, 4) === 'RIFF' && buf.toString('ascii', 8, 12) === 'WEBP') {
        mime = 'image/webp';
      } else {
        const ext = path.extname(normalized).toLowerCase();
        if (ext === '.jpg' || ext === '.jpeg') mime = 'image/jpeg';
        else if (ext === '.png') mime = 'image/png';
        else if (ext === '.webp') mime = 'image/webp';
      }
      if (!mime) return null;
      const decoded = nativeImage.createFromBuffer(buf);
      if (decoded.isEmpty()) return null;
      const size = decoded.getSize();
      if (!size.width || !size.height) return null;
      const scale = Math.min(1, 640 / size.width, 480 / size.height);
      const preview = scale < 1 ? decoded.resize({
        width: Math.max(1, Math.floor(size.width * scale)),
        height: Math.max(1, Math.floor(size.height * scale)),
        quality: 'good'
      }) : decoded;
      return `data:image/jpeg;base64,${preview.toJPEG(75).toString('base64')}`;
    } catch {
      return null;
    }
  });
  ipcMain.handle('openrecover:reveal-file', (_event, filePath) => {
    if (typeof filePath === 'string' && path.isAbsolute(filePath)) {
      shell.showItemInFolder(path.normalize(filePath));
    }
  });
  const smokeTest = process.argv.includes('--smoke-test') || process.env.OPENRECOVER_SMOKE_TEST === '1';
  createWindow(smokeTest);
  if (smokeTest) return;
  app.on('activate', () => { if (BrowserWindow.getAllWindows().length === 0) createWindow(); });
});
app.on('window-all-closed', () => { if (process.platform !== 'darwin') app.quit(); });
