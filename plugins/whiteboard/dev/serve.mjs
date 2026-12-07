// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// Development harness of the Whiteboard plugin (not packaged). Dependency-free Node server:
//   http://127.0.0.1:5182/<plugin id>/<file>  files of a built .stpplugin package, served with the
//                                             app's response headers (contract, section 3), with
//                                             stpplugin.localhost replaced by this origin
//   http://127.0.0.1:5181/                    harness.html + harness.js, a host simulator
// Usage: node plugins/whiteboard/dev/serve.mjs [path to .stpplugin]
// Default package: plugins/dist/<id>-<version>.stpplugin from plugins/whiteboard/plugin.json.

import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const devDir = path.dirname(fileURLToPath(import.meta.url));
const pluginDir = path.resolve(devDir, '..');
const repoRoot = path.resolve(pluginDir, '..', '..');
const manifest = JSON.parse(readFileSync(path.join(pluginDir, 'plugin.json'), 'utf8'));
const packagePath = process.argv[2]
  ? path.resolve(process.argv[2])
  : path.join(repoRoot, 'plugins', 'dist', `${manifest.id}-${manifest.version}.stpplugin`);
const PLUGIN_ORIGIN = 'http://127.0.0.1:5182';
const HARNESS_ORIGIN = 'http://127.0.0.1:5181';

const CSP = [
  "default-src 'none'",
  `script-src ${PLUGIN_ORIGIN}`,
  `style-src ${PLUGIN_ORIGIN} 'unsafe-inline'`,
  `img-src ${PLUGIN_ORIGIN} data: blob:`,
  `font-src ${PLUGIN_ORIGIN} data:`,
  "connect-src 'none'", "media-src 'none'", "object-src 'none'", "frame-src 'none'", "child-src 'none'",
  "worker-src 'none'", "manifest-src 'none'", "form-action 'none'", "base-uri 'none'",
  `frame-ancestors ${HARNESS_ORIGIN}`,
  'sandbox allow-scripts',
].join('; ');

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.txt': 'text/plain; charset=utf-8',
  '.md': 'text/markdown; charset=utf-8',
};

function loadPackage() {
  const pkg = JSON.parse(readFileSync(packagePath, 'utf8'));
  const files = new Map();
  for (const f of pkg.files) files.set(f.path.toLowerCase(), f.content);
  return { id: pkg.manifest.id, files };
}

createServer((req, res) => {
  const url = new URL(req.url ?? '/', PLUGIN_ORIGIN);
  const [, id, ...rest] = url.pathname.split('/');
  let pkg;
  try {
    pkg = loadPackage();
  } catch (err) {
    res.writeHead(500).end(String(err));
    return;
  }
  const file = rest.join('/').toLowerCase();
  const content = id === pkg.id ? pkg.files.get(file) : undefined;
  if (req.method !== 'GET' || content === undefined) {
    res.writeHead(404, { 'Cache-Control': 'no-store' }).end();
    return;
  }
  res.writeHead(200, {
    'Content-Type': MIME[path.posix.extname(file)] ?? 'application/octet-stream',
    'Content-Security-Policy': CSP,
    'X-Content-Type-Options': 'nosniff',
    'Referrer-Policy': 'no-referrer',
    'Cache-Control': 'no-store',
  });
  res.end(content);
}).listen(5182, '127.0.0.1');

createServer((req, res) => {
  const name = new URL(req.url ?? '/', HARNESS_ORIGIN).pathname === '/harness.js' ? 'harness.js' : 'harness.html';
  res.writeHead(200, {
    'Content-Type': name.endsWith('.js') ? 'text/javascript; charset=utf-8' : 'text/html; charset=utf-8',
    'Cache-Control': 'no-store',
  });
  res.end(readFileSync(path.join(devDir, name)));
}).listen(5181, '127.0.0.1');

console.log(`[whiteboard dev] package ${packagePath}`);
console.log(`[whiteboard dev] harness ${HARNESS_ORIGIN}/  plugin ${PLUGIN_ORIGIN}/${manifest.id}/index.html`);
