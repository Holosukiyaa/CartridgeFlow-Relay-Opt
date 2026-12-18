// Live Motion Library Visual Acceptance Studio Server (Zero npm dependencies, Node 22+)
// Usage: node lab_server.mjs --port 18425 --data-dir <path/to/data>

import fs from 'fs';
import http from 'http';
import path from 'path';
import { fileURLToPath } from 'url';

const HERE = path.dirname(fileURLToPath(import.meta.url));

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i++) {
    if (argv[i].startsWith('--')) {
      out[argv[i].slice(2)] = argv[i + 1] || true;
      i++;
    }
  }
  return out;
}

function findFont(cands) {
  return cands.find(p => p && fs.existsSync(p)) || null;
}

const args = parseArgs(process.argv.slice(2));
const port = Number(args.port || 18425);
const dataDir = path.resolve(args['data-dir'] || path.join(HERE, '..', '..', '..', '..', '演示产物', 'news-harvester-win', 'data'));
const evidenceDir = path.join(dataDir, 'evidence');
const acceptancePath = path.join(HERE, 'acceptance.json');

const winFonts = path.join(process.env.WINDIR || 'C:\\Windows', 'Fonts');
const FONTS = {
  noto: findFont([
    path.join(winFonts, 'NotoSansSC-VF.ttf'),
    path.join(winFonts, 'msyhbd.ttc'),
    '/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc',
  ]),
  bahn: findFont([
    path.join(winFonts, 'bahnschrift.ttf'),
    path.join(winFonts, 'arialbd.ttf'),
  ]),
  mono: findFont([
    path.join(winFonts, 'consolab.ttf'),
  ]),
};

function readAcceptance() {
  try { return JSON.parse(fs.readFileSync(acceptancePath, 'utf8')); } catch { return {}; }
}

function safeJoin(root, rel) {
  const norm = path.normalize(rel).replace(/^(\.\.(\/|\\|$))+/, '');
  const full = path.resolve(root, norm);
  if (!full.startsWith(path.resolve(root))) return null;
  return full;
}

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
};

const server = http.createServer((req, res) => {
  const urlPath = decodeURIComponent((req.url || '/').split('?')[0]);

  if (urlPath === '/' || urlPath === '/index.html') {
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    fs.createReadStream(path.join(HERE, 'studio.html')).pipe(res);
    return;
  }

  if (urlPath.startsWith('/motion_lib/')) {
    const full = safeJoin(HERE, urlPath.slice('/motion_lib/'.length));
    if (full && fs.existsSync(full) && fs.statSync(full).isFile()) {
      const ext = path.extname(full).toLowerCase();
      res.writeHead(200, { 'Content-Type': MIME[ext] || 'application/octet-stream', 'Cache-Control': 'no-store' });
      fs.createReadStream(full).pipe(res);
      return;
    }
  }

  if (urlPath.startsWith('/fonts/')) {
    const fp = FONTS[urlPath.slice('/fonts/'.length)];
    if (fp && fs.existsSync(fp)) {
      res.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Cache-Control': 'max-age=86400' });
      fs.createReadStream(fp).pipe(res);
      return;
    }
  }

  if (urlPath.startsWith('/evidence/')) {
    const full = safeJoin(evidenceDir, urlPath.slice('/evidence/'.length));
    if (full && fs.existsSync(full) && fs.statSync(full).isFile()) {
      const ext = path.extname(full).toLowerCase();
      res.writeHead(200, { 'Content-Type': MIME[ext] || 'image/png' });
      fs.createReadStream(full).pipe(res);
      return;
    }
  }

  if (urlPath === '/api/episode') {
    const candidates = [
      path.join(dataDir, 'brief_morning_20261208.json'),
      path.join(dataDir, 'brief_c2v_20261208.json'),
    ];
    const found = candidates.find(p => fs.existsSync(p));
    if (found) {
      res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' });
      fs.createReadStream(found).pipe(res);
      return;
    }
    res.writeHead(404); res.end('{"error":"no episode json"}'); return;
  }

  if (urlPath === '/api/acceptance' && req.method === 'GET') {
    res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' });
    res.end(JSON.stringify(readAcceptance()));
    return;
  }

  if (urlPath === '/api/acceptance' && req.method === 'POST') {
    let body = '';
    req.on('data', c => { body += c; if (body.length > 65536) req.destroy(); });
    req.on('end', () => {
      try {
        const parsed = JSON.parse(body || '{}');
        if (!parsed.id) throw new Error('missing id');
        const all = readAcceptance();
        all[parsed.id] = { status: parsed.status || 'pending', note: parsed.note || '', updated_at: parsed.updated_at || new Date().toISOString() };
        fs.writeFileSync(acceptancePath, JSON.stringify(all, null, 2), 'utf8');
        res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
        res.end(JSON.stringify({ ok: true }));
      } catch (e) {
        res.writeHead(400); res.end(JSON.stringify({ error: e.message }));
      }
    });
    return;
  }

  res.writeHead(404);
  res.end('Not found');
});

server.listen(port, '127.0.0.1', () => {
  console.log(`[Motion Lab Studio] listening on http://127.0.0.1:${port} | evidence=${evidenceDir}`);
});
