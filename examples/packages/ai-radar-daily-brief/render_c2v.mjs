// Zero-dependency Node.js (>=22) Modular Motion Library Chrome CDP -> FFmpeg Renderer
// Uses the EXACT same ES modules in ./motion_lib/ as the interactive Motion Lab Studio!

import fs from 'fs';
import http from 'http';
import os from 'os';
import path from 'path';
import { spawn } from 'child_process';
import { fileURLToPath } from 'url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const MOTION_LIB_DIR = path.join(HERE, 'motion_lib');

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i++) {
    if (argv[i].startsWith('--')) {
      const k = argv[i].slice(2);
      const next = argv[i + 1];
      if (!next || next.startsWith('--')) out[k] = true;
      else { out[k] = next; i++; }
    }
  }
  return out;
}

function findBrowser() {
  const envBin = (process.env.CF_BROWSER_BIN || '').trim();
  const candidates = [
    envBin && envBin !== 'none' ? envBin : '',
    'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
    'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
    'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
    'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
  ].filter(Boolean);
  const found = candidates.find(p => fs.existsSync(p));
  if (!found) throw new Error('No Chrome/Edge executable found for c2v rendering.');
  return found;
}

function findFontFile(candidates) {
  return candidates.find(p => p && fs.existsSync(p)) || null;
}

function resolveFonts() {
  const winFonts = path.join(process.env.WINDIR || 'C:\\Windows', 'Fonts');
  return {
    noto: findFontFile([
      path.join(winFonts, 'NotoSansSC-VF.ttf'),
      path.join(winFonts, 'msyhbd.ttc'),
      '/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc',
      '/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc',
    ]),
    bahn: findFontFile([
      path.join(winFonts, 'bahnschrift.ttf'),
      path.join(winFonts, 'arialbd.ttf'),
      '/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf',
    ]),
    mono: findFontFile([
      path.join(winFonts, 'consolab.ttf'),
      '/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf',
    ]),
  };
}

function safeJoin(root, rel) {
  const norm = path.normalize(rel).replace(/^(\.\.(\/|\\|$))+/, '');
  const full = path.resolve(root, norm);
  return full.startsWith(path.resolve(root)) ? full : null;
}

function startAssetServer(spec, fonts) {
  const imgMap = spec.image_files || {};

  const fontCss = [
    fonts.noto ? `@font-face{font-family:'CFNotoSC';font-weight:100 900;src:url('/fonts/noto') format('truetype');font-display:block}` : '',
    fonts.bahn ? `@font-face{font-family:'CFBahn';font-weight:100 900;src:url('/fonts/bahn') format('truetype');font-display:block}` : '',
    fonts.mono ? `@font-face{font-family:'CFMono';font-weight:400 800;src:url('/fonts/mono') format('truetype');font-display:block}` : '',
  ].join('\n');

  const html = Buffer.from(`<!doctype html><html><head><meta charset="utf-8"><style>
${fontCss}
html,body{margin:0;padding:0;width:1920px;height:1080px;overflow:hidden;background:#14171D}
canvas{display:block;width:1920px;height:1080px}
</style></head><body><canvas id="out" width="1920" height="1080"></canvas>
<script type="module">
import { renderEpisodeFrame, renderEpisodeCover } from '/motion_lib/compositor.mjs';
const cv = document.getElementById('out');
const ctx = cv.getContext('2d');
let SPEC = null;
const IMGS = new Map();

window.initC2V = async (spec) => {
  SPEC = spec;
  await document.fonts.ready;
  const urls = spec.image_urls || {};
  await Promise.all(Object.entries(urls).map(([key, url]) => new Promise(res => {
    const im = new Image();
    im.onload = () => { IMGS.set(key, im); res(); };
    im.onerror = () => res();
    im.src = url;
  })));
  return { ok: true, images: IMGS.size, shots: (spec.shots || []).length };
};

window.render = (t) => {
  if (SPEC) renderEpisodeFrame(ctx, SPEC, t, IMGS);
};

window.renderFrameB64 = (t, q = 0.91) => {
  if (SPEC) renderEpisodeFrame(ctx, SPEC, t, IMGS);
  return cv.toDataURL('image/jpeg', q).slice(23);
};

window.renderCoverPngB64 = () => {
  if (SPEC) renderEpisodeCover(ctx, SPEC, IMGS);
  return cv.toDataURL('image/png').slice(22);
};

window.__c2vReady = true;
</script></body></html>`, 'utf8');

  const srv = http.createServer((req, res) => {
    const urlPath = decodeURIComponent((req.url || '/').split('?')[0]);
    if (urlPath === '/' || urlPath === '/index.html') {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      res.end(html);
      return;
    }
    if (urlPath.startsWith('/motion_lib/')) {
      const fp = safeJoin(MOTION_LIB_DIR, urlPath.slice('/motion_lib/'.length));
      if (fp && fs.existsSync(fp) && fs.statSync(fp).isFile()) {
        res.writeHead(200, { 'Content-Type': 'application/javascript; charset=utf-8' });
        fs.createReadStream(fp).pipe(res);
        return;
      }
    }
    if (urlPath.startsWith('/fonts/')) {
      const fp = fonts[urlPath.slice('/fonts/'.length)];
      if (fp && fs.existsSync(fp)) {
        res.writeHead(200, { 'Content-Type': 'application/octet-stream' });
        fs.createReadStream(fp).pipe(res);
        return;
      }
    }
    if (urlPath.startsWith('/img/')) {
      const key = urlPath.slice('/img/'.length);
      const fp = imgMap[key];
      if (fp && fs.existsSync(fp)) {
        const ext = path.extname(fp).toLowerCase();
        const mime = ext === '.jpg' || ext === '.jpeg' ? 'image/jpeg' : ext === '.webp' ? 'image/webp' : 'image/png';
        res.writeHead(200, { 'Content-Type': mime });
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

async function openChromePage(browserPath, pageUrl) {
  const userDir = fs.mkdtempSync(path.join(os.tmpdir(), 'cf-c2v-'));
  const profileDir = path.join(userDir, 'profile');
  fs.mkdirSync(profileDir, { recursive: true });
  const chromeEnv = { ...process.env };
  if (process.platform === 'win32') {
    const home = chromeEnv.USERPROFILE || os.userInfo().homedir;
    chromeEnv.SystemDrive = chromeEnv.SystemDrive || 'C:';
    chromeEnv.SystemRoot = chromeEnv.SystemRoot || 'C:\\Windows';
    chromeEnv.WINDIR = chromeEnv.WINDIR || 'C:\\Windows';
    chromeEnv.USERPROFILE = home;
    chromeEnv.LOCALAPPDATA = chromeEnv.LOCALAPPDATA || path.join(home, 'AppData', 'Local');
    chromeEnv.APPDATA = chromeEnv.APPDATA || path.join(home, 'AppData', 'Roaming');
  }
  const proc = spawn(browserPath, [
    '--headless=new',
    '--remote-debugging-port=0',
    `--user-data-dir=${profileDir}`,
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-background-networking',
    '--disable-extensions',
    '--window-size=1920,1080',
    '--force-device-scale-factor=1',
    '--font-render-hinting=none',
    '--force-color-profile=srgb',
    pageUrl,
  ], { stdio: ['ignore', 'ignore', 'pipe'], env: chromeEnv });

  const wsBrowserUrl = await new Promise((resolve, reject) => {
    let errBuf = '';
    const timer = setTimeout(() => reject(new Error('Chrome CDP launch timeout: ' + errBuf.slice(-400))), 20000);
    proc.stderr.on('data', chunk => {
      const s = chunk.toString();
      errBuf += s;
      const m = s.match(/DevTools listening on (ws:\/\/\S+)/);
      if (m) { clearTimeout(timer); resolve(m[1]); }
    });
    proc.once('exit', code => { clearTimeout(timer); reject(new Error(`Chrome exited early (${code}): ${errBuf.slice(-400)}`)); });
  });

  const httpBase = wsBrowserUrl.replace(/^ws:/, 'http:').replace(/\/devtools\/browser\/.*$/, '');
  let pageTarget = null;
  for (let i = 0; i < 30; i++) {
    const list = await (await fetch(httpBase + '/json/list')).json();
    pageTarget = list.find(t => t.type === 'page' && t.url && t.url.startsWith('http://127.0.0.1'));
    if (pageTarget) break;
    await new Promise(r => setTimeout(r, 100));
  }
  if (!pageTarget) throw new Error('Chrome page target not ready.');

  const ws = new WebSocket(pageTarget.webSocketDebuggerUrl);
  await new Promise((res, rej) => {
    ws.addEventListener('open', res, { once: true });
    ws.addEventListener('error', rej, { once: true });
  });

  let seq = 1;
  const pending = new Map();
  ws.addEventListener('message', ev => {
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
    const ready = await evalJs('window.__c2vReady === true');
    if (ready) break;
    await new Promise(r => setTimeout(r, 80));
  }

  const close = async () => {
    try { ws.close(); } catch {}
    try { proc.kill(); } catch {}
    await new Promise(r => setTimeout(r, 250));
    try { fs.rmSync(userDir, { recursive: true, force: true }); } catch {}
  };

  return { evalJs, close };
}

function runFfmpeg(ffmpegBin, args, cwd = undefined) {
  return new Promise((resolve, reject) => {
    const p = spawn(ffmpegBin, args, { cwd, stdio: ['ignore', 'ignore', 'pipe'] });
    let err = '';
    p.stderr.on('data', d => { err += d.toString(); if (err.length > 8000) err = err.slice(-4000); });
    p.on('close', code => {
      if (code === 0) resolve();
      else reject(new Error(`ffmpeg exited ${code}:\n${err.slice(-1200)}`));
    });
  });
}

async function probeVideoEncoder(ffmpegBin, fps) {
  // Prefer hardware NVENC if actually operational on this host; fall back safely to fast libx264
  const nvencArgs = [
    '-nostdin', '-y', '-f', 'lavfi', '-i', 'color=c=black:s=256x144:d=0.1',
    '-r', String(fps), '-c:v', 'h264_nvenc', '-preset', 'p4', '-cq', '20',
    '-pix_fmt', 'yuv420p', '-f', 'null', '-',
  ];
  try {
    await runFfmpeg(ffmpegBin, nvencArgs);
    return {
      name: 'h264_nvenc',
      args: ['-c:v', 'h264_nvenc', '-preset', 'p4', '-rc', 'vbr', '-cq', '20', '-g', String(fps * 2), '-pix_fmt', 'yuv420p'],
    };
  } catch {
    return {
      name: 'libx264',
      args: ['-c:v', 'libx264', '-preset', 'veryfast', '-crf', '19', '-g', String(fps * 2), '-pix_fmt', 'yuv420p'],
    };
  }
}

async function renderSegmentWorker(workerId, browserPath, baseUrl, clientSpec, startFrame, endFrame, fps, ffmpegBin, encoder, outWidth, segPath, coverPath) {
  const page = await openChromePage(browserPath, baseUrl + '/');
  try {
    await page.evalJs(`window.initC2V(${JSON.stringify(clientSpec)})`, true);
    if (coverPath) {
      const coverB64 = await page.evalJs('window.renderCoverPngB64()');
      fs.writeFileSync(coverPath, Buffer.from(coverB64, 'base64'));
    }

    const scaleArgs = outWidth && outWidth < 1920 ? ['-vf', `scale=${outWidth}:-2:flags=lanczos`] : [];
    const ff = spawn(ffmpegBin, [
      '-nostdin', '-y',
      '-f', 'image2pipe', '-vcodec', 'mjpeg', '-framerate', String(fps), '-i', 'pipe:0',
      ...scaleArgs,
      ...encoder.args,
      segPath,
    ], { stdio: ['pipe', 'ignore', 'pipe'] });

    let ffErr = '';
    ff.stderr.on('data', d => { ffErr += d.toString(); if (ffErr.length > 4000) ffErr = ffErr.slice(-2000); });
    const ffDone = new Promise((res, rej) => {
      ff.on('close', code => code === 0 ? res() : rej(new Error(`worker ${workerId} ffmpeg ${code}:\n${ffErr.slice(-800)}`)));
    });

    for (let f = startFrame; f < endFrame; f++) {
      const t = f / fps;
      const b64 = await page.evalJs(`window.renderFrameB64(${t.toFixed(4)}, 0.89)`);
      const buf = Buffer.from(b64, 'base64');
      if (!ff.stdin.write(buf)) {
        await new Promise(res => ff.stdin.once('drain', res));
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
  if (!args.spec) throw new Error('Missing --spec <json>');
  const spec = JSON.parse(fs.readFileSync(args.spec, 'utf8'));
  const browserPath = findBrowser();
  const fonts = resolveFonts();
  const { srv, baseUrl } = await startAssetServer(spec, fonts);

  const imageUrls = {};
  for (const key of Object.keys(spec.image_files || {})) {
    imageUrls[key] = `${baseUrl}/img/${encodeURIComponent(key)}`;
  }
  const clientSpec = { ...spec, image_urls: imageUrls };
  delete clientSpec.image_files;

  try {
    if (args.stills) {
      fs.mkdirSync(args.stills, { recursive: true });
      const page = await openChromePage(browserPath, baseUrl + '/');
      try {
        const info = await page.evalJs(`window.initC2V(${JSON.stringify(clientSpec)})`, true);
        const coverB64 = await page.evalJs('window.renderCoverPngB64()');
        fs.writeFileSync(path.join(args.stills, '00_cover.png'), Buffer.from(coverB64, 'base64'));
        for (let i = 0; i < (spec.shots || []).length; i++) {
          const s = spec.shots[i];
          const tSample = s.a + Math.min(2.2, (s.b - s.a) * 0.55);
          const pngB64 = await page.evalJs(`(() => { window.render(${tSample.toFixed(3)}); return document.getElementById('out').toDataURL('image/png').slice(22); })()`);
          const fname = `${String(i + 1).padStart(2, '0')}_${s.kind}_${s.id || i}.png`;
          fs.writeFileSync(path.join(args.stills, fname), Buffer.from(pngB64, 'base64'));
        }
        console.log(JSON.stringify({ ok: true, mode: 'stills', ...info, out: args.stills }));
      } finally {
        await page.close();
      }
      return;
    }

    const fps = Number(args.fps || 24);
    const outWidth = Number(args.width || 1920);
    const defaultWorkers = Math.max(3, Math.min(6, Math.floor((os.cpus().length || 6) / 2)));
    const workers = Math.max(1, Math.min(8, Number(args.workers || defaultWorkers)));
    const ffmpegBin = args.ffmpeg || process.env.CF_FFMPEG_BIN || 'ffmpeg';
    const outMp4 = path.resolve(args.out);
    const coverPath = args.cover ? path.resolve(args.cover) : null;
    fs.mkdirSync(path.dirname(outMp4), { recursive: true });

    const encoder = await probeVideoEncoder(ffmpegBin, fps);
    const totalFrames = Math.max(1, Math.ceil((spec.duration_sec || 10) * fps));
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
        jobs.push(renderSegmentWorker(w, browserPath, baseUrl, clientSpec, sf, ef, fps, ffmpegBin, encoder, outWidth, sp, w === 0 ? coverPath : null));
      }
      await Promise.all(jobs);

      const listTxt = path.join(segDir, 'segs.txt');
      fs.writeFileSync(listTxt, segPaths.map(p => `file '${p.replace(/\\/g, '/')}'`).join('\n') + '\n', 'utf8');

      const muxArgs = ['-nostdin', '-y', '-f', 'concat', '-safe', '0', '-i', listTxt];
      if (args.audio && fs.existsSync(args.audio)) {
        muxArgs.push('-i', path.resolve(args.audio), '-c:v', 'copy', '-af', 'loudnorm=I=-14:TP=-1.0:LRA=9', '-ar', '48000', '-ac', '2', '-c:a', 'aac', '-b:a', '192k', '-shortest', '-movflags', '+faststart', outMp4);
      } else {
        muxArgs.push('-c:v', 'copy', '-movflags', '+faststart', outMp4);
      }
      await runFfmpeg(ffmpegBin, muxArgs);
      const sec = ((Date.now() - t0) / 1000).toFixed(2);
      console.log(JSON.stringify({ ok: true, mode: 'video', encoder: encoder.name, width: outWidth, frames: totalFrames, fps, workers: segPaths.length, render_sec: Number(sec), out: outMp4 }));
    } finally {
      try { fs.rmSync(segDir, { recursive: true, force: true }); } catch {}
    }
  } finally {
    srv.close();
  }
}

main().catch(err => {
  console.error(err?.stack || String(err));
  process.exit(1);
});
