// Zero-dependency Node.js (>=22) Headless Chrome CDP -> Canvas 2D frame(t) -> FFmpeg C2V Renderer.
// Supports 16:9 (1920x1080) & 9:16 (1080x1920), parallel Chrome workers, cover PNG, and 6-frame visual verification contact sheet.

import fs from 'fs';
import http from 'http';
import os from 'os';
import path from 'path';
import { spawn } from 'child_process';
import { fileURLToPath } from 'url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const LIB_DIR = path.join(HERE, 'c2v_lib');

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i++) {
    if (argv[i].startsWith('--')) {
      const k = argv[i].slice(2);
      const next = argv[i + 1];
      if (!next || next.startsWith('--')) out[k] = true;
      else {
        out[k] = next;
        i++;
      }
    }
  }
  return out;
}

function findBrowser() {
  const candidates = [
    (process.env.CF_BROWSER_BIN || '').trim(),
    'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
    'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
    'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
    'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium',
  ].filter(Boolean);
  const found = candidates.find((p) => fs.existsSync(p));
  if (!found) throw new Error('No Chrome/Edge executable found for C2V rendering.');
  return found;
}

function findFont(cands) {
  return cands.find((p) => p && fs.existsSync(p)) || null;
}

function resolveFonts() {
  const winFonts = path.join(process.env.WINDIR || 'C:\\Windows', 'Fonts');
  return {
    noto: findFont([
      path.join(winFonts, 'NotoSansSC-VF.ttf'),
      path.join(winFonts, 'msyhbd.ttc'),
      path.join(winFonts, 'msyh.ttc'),
      path.join(winFonts, 'simhei.ttf'),
    ]),
    bahn: findFont([path.join(winFonts, 'bahnschrift.ttf'), path.join(winFonts, 'arialbd.ttf')]),
    mono: findFont([path.join(winFonts, 'consolab.ttf'), path.join(winFonts, 'consola.ttf')]),
  };
}

function safeJoin(root, rel) {
  const norm = path.normalize(rel).replace(/^(\.\.(\/|\\|$))+/, '');
  const full = path.resolve(root, norm);
  return full.startsWith(path.resolve(root)) ? full : null;
}

function startServer(W, H, fonts) {
  const fontCss = [
    fonts.noto ? `@font-face{font-family:'CFNotoSC';font-weight:100 900;src:url('/fonts/noto') format('truetype');font-display:block}` : '',
    fonts.bahn ? `@font-face{font-family:'CFBahn';font-weight:100 900;src:url('/fonts/bahn') format('truetype');font-display:block}` : '',
    fonts.mono ? `@font-face{font-family:'CFMono';font-weight:400 800;src:url('/fonts/mono') format('truetype');font-display:block}` : '',
  ].join('\n');

  const html = Buffer.from(`<!doctype html><html><head><meta charset="utf-8"><style>
${fontCss}
html,body{margin:0;padding:0;width:${W}px;height:${H}px;overflow:hidden;background:#080B12}
canvas{display:block;width:${W}px;height:${H}px}
</style></head><body><canvas id="out" width="${W}" height="${H}"></canvas>
<script type="module">
import { renderFrame, renderCover } from '/c2v_lib/compositor.mjs';
const cv = document.getElementById('out');
const ctx = cv.getContext('2d');
let SPEC = null;

window.initC2V = async (spec) => {
  SPEC = spec;
  await document.fonts.ready;
  return { ok: true, acts: (spec.acts || []).length };
};
window.renderFrameB64 = (t, q = 0.90) => {
  if (SPEC) renderFrame(ctx, ${W}, ${H}, SPEC, t);
  return cv.toDataURL('image/jpeg', q).slice(23);
};
window.renderFramePngB64 = (t) => {
  if (SPEC) renderFrame(ctx, ${W}, ${H}, SPEC, t);
  return cv.toDataURL('image/png').slice(22);
};
window.renderCoverPngB64 = () => {
  if (SPEC) renderCover(ctx, ${W}, ${H}, SPEC);
  return cv.toDataURL('image/png').slice(22);
};
window.__c2vReady = true;
</script></body></html>`, 'utf8');

  const srv = http.createServer((req, res) => {
    const u = decodeURIComponent((req.url || '/').split('?')[0]);
    if (u === '/' || u === '/index.html') {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      res.end(html);
      return;
    }
    if (u.startsWith('/c2v_lib/')) {
      const fp = safeJoin(LIB_DIR, u.slice('/c2v_lib/'.length));
      if (fp && fs.existsSync(fp) && fs.statSync(fp).isFile()) {
        res.writeHead(200, { 'Content-Type': 'application/javascript; charset=utf-8' });
        fs.createReadStream(fp).pipe(res);
        return;
      }
    }
    if (u.startsWith('/fonts/')) {
      const fp = fonts[u.slice('/fonts/'.length)];
      if (fp && fs.existsSync(fp)) {
        res.writeHead(200, { 'Content-Type': 'application/octet-stream' });
        fs.createReadStream(fp).pipe(res);
        return;
      }
    }
    res.writeHead(404);
    res.end('not found');
  });

  return new Promise((resolve) => {
    srv.listen(0, '127.0.0.1', () => {
      const { port } = srv.address();
      resolve({ srv, baseUrl: `http://127.0.0.1:${port}` });
    });
  });
}

async function openPage(browserPath, pageUrl, W, H) {
  const userDir = fs.mkdtempSync(path.join(os.tmpdir(), 'cf-c2v-mech-'));
  const profileDir = path.join(userDir, 'profile');
  fs.mkdirSync(profileDir, { recursive: true });
  const env = { ...process.env };
  if (process.platform === 'win32') {
    const home = env.USERPROFILE || os.userInfo().homedir;
    env.SystemDrive = env.SystemDrive || 'C:';
    env.SystemRoot = env.SystemRoot || 'C:\\Windows';
    env.WINDIR = env.WINDIR || 'C:\\Windows';
    env.USERPROFILE = home;
    env.LOCALAPPDATA = env.LOCALAPPDATA || path.join(home, 'AppData', 'Local');
    env.APPDATA = env.APPDATA || path.join(home, 'AppData', 'Roaming');
  }
  const proc = spawn(browserPath, [
    '--headless=new',
    '--remote-debugging-port=0',
    `--user-data-dir=${profileDir}`,
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-background-networking',
    '--disable-extensions',
    `--window-size=${W},${H}`,
    '--force-device-scale-factor=1',
    '--font-render-hinting=none',
    '--force-color-profile=srgb',
    pageUrl,
  ], { stdio: ['ignore', 'ignore', 'pipe'], env });

  const wsUrl = await new Promise((resolve, reject) => {
    let errBuf = '';
    const timer = setTimeout(() => reject(new Error('Chrome CDP launch timeout: ' + errBuf.slice(-400))), 20000);
    proc.stderr.on('data', (chunk) => {
      errBuf += chunk.toString();
      const m = errBuf.match(/DevTools listening on (ws:\/\/\S+)/);
      if (m) {
        clearTimeout(timer);
        resolve(m[1]);
      }
    });
    proc.once('exit', (code) => {
      clearTimeout(timer);
      reject(new Error(`Chrome exited early (${code}): ${errBuf.slice(-400)}`));
    });
  });

  const httpBase = wsUrl.replace(/^ws:/, 'http:').replace(/\/devtools\/browser\/.*$/, '');
  let target = null;
  for (let i = 0; i < 30; i++) {
    const list = await (await fetch(httpBase + '/json/list')).json();
    target = list.find((t) => t.type === 'page' && t.url && t.url.startsWith('http://127.0.0.1'));
    if (target) break;
    await new Promise((r) => setTimeout(r, 100));
  }
  if (!target) throw new Error('Chrome page target not ready.');

  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => {
    ws.addEventListener('open', res, { once: true });
    ws.addEventListener('error', rej, { once: true });
  });

  let seq = 1;
  const pending = new Map();
  ws.addEventListener('message', (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) {
      const { res, rej } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) rej(new Error(msg.error.message));
      else res(msg.result);
    }
  });
  const send = (method, params = {}) => new Promise((res, rej) => {
    const id = seq++;
    pending.set(id, { res, rej });
    ws.send(JSON.stringify({ id, method, params }));
  });
  const evalJs = async (expression, awaitPromise = false) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise, returnByValue: true });
    if (r.exceptionDetails) {
      throw new Error('Browser JS error: ' + (r.exceptionDetails.exception?.description || r.exceptionDetails.text));
    }
    return r.result?.value;
  };
  for (let i = 0; i < 60; i++) {
    if (await evalJs('window.__c2vReady === true')) break;
    await new Promise((r) => setTimeout(r, 80));
  }
  const close = async () => {
    try { ws.close(); } catch {}
    try { proc.kill(); } catch {}
    await new Promise((r) => setTimeout(r, 250));
    try { fs.rmSync(userDir, { recursive: true, force: true }); } catch {}
  };
  return { evalJs, close };
}

function runFfmpeg(bin, args) {
  return new Promise((resolve, reject) => {
    const p = spawn(bin, args, { stdio: ['ignore', 'ignore', 'pipe'] });
    let err = '';
    p.stderr.on('data', (d) => {
      err += d.toString();
      if (err.length > 8000) err = err.slice(-4000);
    });
    p.on('close', (code) => (code === 0 ? resolve() : reject(new Error(`ffmpeg exited ${code}:\n${err.slice(-1200)}`))));
  });
}

async function probeEncoder(bin, fps) {
  try {
    await runFfmpeg(bin, [
      '-nostdin', '-y', '-f', 'lavfi', '-i', 'color=c=black:s=256x144:d=0.1',
      '-r', String(fps), '-c:v', 'h264_nvenc', '-preset', 'p4', '-cq', '20', '-pix_fmt', 'yuv420p', '-f', 'null', '-',
    ]);
    return { name: 'h264_nvenc', args: ['-c:v', 'h264_nvenc', '-preset', 'p4', '-rc', 'vbr', '-cq', '19', '-g', String(fps * 2), '-pix_fmt', 'yuv420p'] };
  } catch {
    return { name: 'libx264', args: ['-c:v', 'libx264', '-preset', 'veryfast', '-crf', '18', '-g', String(fps * 2), '-pix_fmt', 'yuv420p'] };
  }
}

async function renderWorker(wId, browserPath, baseUrl, spec, W, H, sf, ef, fps, ffBin, enc, segPath, coverPath, stillsDir) {
  const page = await openPage(browserPath, baseUrl + '/', W, H);
  try {
    await page.evalJs(`window.initC2V(${JSON.stringify(spec)})`, true);
    if (coverPath) {
      const b64 = await page.evalJs('window.renderCoverPngB64()');
      fs.writeFileSync(coverPath, Buffer.from(b64, 'base64'));
    }
    if (stillsDir) {
      fs.mkdirSync(stillsDir, { recursive: true });
      const covB64 = await page.evalJs('window.renderCoverPngB64()');
      fs.writeFileSync(path.join(stillsDir, '00_cover.png'), Buffer.from(covB64, 'base64'));
      const acts = spec.acts || [];
      for (let i = 0; i < acts.length; i++) {
        const a = acts[i];
        const ts = a.start_sec + (a.end_sec - a.start_sec) * 0.68;
        const pB64 = await page.evalJs(`window.renderFramePngB64(${ts.toFixed(3)})`);
        fs.writeFileSync(path.join(stillsDir, `0${i + 1}_${a.scene}.png`), Buffer.from(pB64, 'base64'));
      }
    }

    const ff = spawn(ffBin, [
      '-nostdin', '-y',
      '-f', 'image2pipe', '-vcodec', 'mjpeg', '-framerate', String(fps), '-i', 'pipe:0',
      ...enc.args,
      segPath,
    ], { stdio: ['pipe', 'ignore', 'pipe'] });
    let ffErr = '';
    ff.stderr.on('data', (d) => { ffErr += d.toString(); if (ffErr.length > 4000) ffErr = ffErr.slice(-2000); });
    const ffDone = new Promise((res, rej) => {
      ff.on('close', (code) => (code === 0 ? res() : rej(new Error(`worker ${wId} ffmpeg ${code}:\n${ffErr.slice(-800)}`))));
    });

    for (let f = sf; f < ef; f++) {
      const t = f / fps;
      const b64 = await page.evalJs(`window.renderFrameB64(${t.toFixed(4)}, 0.90)`);
      const buf = Buffer.from(b64, 'base64');
      if (!ff.stdin.write(buf)) {
        await new Promise((res) => ff.stdin.once('drain', res));
      }
    }
    ff.stdin.end();
    await ffDone;
  } finally {
    await page.close();
  }
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const spec = JSON.parse(fs.readFileSync(args.spec, 'utf8'));
  const W = Number(args.width || spec.width || 1920);
  const H = Number(args.height || spec.height || 1080);
  const fps = Number(args.fps || spec.fps || 30);
  const ffBin = args.ffmpeg || 'ffmpeg';
  const outMp4 = path.resolve(args.out);
  const coverPath = args.cover ? path.resolve(args.cover) : null;
  const stillsDir = args.stills ? path.resolve(args.stills) : null;
  const workers = Math.max(1, Math.min(6, Number(args.workers || 4)));

  fs.mkdirSync(path.dirname(outMp4), { recursive: true });
  const browserPath = findBrowser();
  const fonts = resolveFonts();
  const { srv, baseUrl } = await startServer(W, H, fonts);
  const enc = await probeEncoder(ffBin, fps);
  const totalFrames = Math.max(1, Math.ceil((spec.duration_sec || 30) * fps));
  const segDir = fs.mkdtempSync(path.join(os.tmpdir(), 'cf-c2v-segs-'));
  const t0 = Date.now();

  try {
    const chunk = Math.ceil(totalFrames / workers);
    const jobs = [];
    const segPaths = [];
    for (let w = 0; w < workers; w++) {
      const sf = w * chunk;
      const ef = Math.min(totalFrames, sf + chunk);
      if (sf >= ef) break;
      const sp = path.join(segDir, `seg_${w}.mp4`);
      segPaths.push(sp);
      jobs.push(renderWorker(w, browserPath, baseUrl, spec, W, H, sf, ef, fps, ffBin, enc, sp, w === 0 ? coverPath : null, w === 0 ? stillsDir : null));
    }
    await Promise.all(jobs);

    const listTxt = path.join(segDir, 'segs.txt');
    fs.writeFileSync(listTxt, segPaths.map((p) => `file '${p.replace(/\\/g, '/')}'`).join('\n') + '\n', 'utf8');

    const muxArgs = ['-nostdin', '-y', '-f', 'concat', '-safe', '0', '-i', listTxt];
    if (args.audio && fs.existsSync(args.audio)) {
      muxArgs.push('-i', path.resolve(args.audio), '-c:v', 'copy', '-af', 'loudnorm=I=-14:TP=-1.0:LRA=9', '-ar', '48000', '-ac', '2', '-c:a', 'aac', '-b:a', '192k', '-shortest', '-movflags', '+faststart', outMp4);
    } else {
      muxArgs.push('-c:v', 'copy', '-movflags', '+faststart', outMp4);
    }
    await runFfmpeg(ffBin, muxArgs);
    console.log(JSON.stringify({ ok: true, encoder: enc.name, width: W, height: H, fps, frames: totalFrames, workers: segPaths.length, render_sec: Number(((Date.now() - t0) / 1000).toFixed(2)), out: outMp4 }));
  } finally {
    try { fs.rmSync(segDir, { recursive: true, force: true }); } catch {}
    srv.close();
  }
}

main().catch((err) => {
  console.error(err?.stack || String(err));
  process.exit(1);
});
