// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// Floating note plugin build behind `npm run build:plugin` (Node 18 or newer, no new dependencies:
// TypeScript and Vite come from frontend/node_modules).
//
// Usage: node scripts/build-plugin.mjs [name...] [--dry-run]
//   Without names every folder below plugins/ that has a plugin.json is built.
// Steps for each plugin, with every path resolved relative to this script:
//   1. read and validate plugins/<name>/plugin.json (plugin API v1, section 2)
//   2. type-check: tsc -p plugins/<name>/tsconfig.json --noEmit
//   3. bundle plugins/<name>/src/main.ts into one minified IIFE plugin.js with Vite's JS API
//      (output in plugins/<name>/.build/, deleted afterwards)
//   4. assemble index.html, styles.css, plugin.js (+ LICENSE.txt / NOTICE.txt from the
//      repository root when the size limits allow) and validate them (section 1)
//   5. write plugins/dist/<id>-<version>.stpplugin (compact JSON) and print path, size, SHA-256
// The app applies the same rules again when the file is installed.

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath, pathToFileURL } from 'node:url';

const LOG_PREFIX = '[build:plugin]';
const MAX_FILES = 32;
const MAX_FILE_BYTES = 4 * 1024 * 1024;
const MAX_CONTENT_BYTES = 8 * 1024 * 1024;
const MAX_PACKAGE_BYTES = 12 * 1024 * 1024;
const ALLOWED_EXTENSIONS = ['.html', '.js', '.css', '.json', '.svg', '.txt', '.md'];
const RESERVED_IDS = ['stp', 'savetheplan', 'core', 'app', 'system', 'workbench', 'canvas'];
const VIEW_ICONS = ['board', 'canvas', 'list', 'grid', 'chart', 'pen'];
const RESERVED_DEVICE_NAMES = /^(con|prn|aux|nul|com[0-9]|lpt[0-9])$/i;
const MANIFEST_KEYS = ['id', 'name', 'version', 'apiVersion', 'minAppVersion', 'author', 'license', 'description', 'entry', 'contributes'];

class BuildError extends Error {
  constructor(message, exitCode = 1) {
    super(message);
    this.exitCode = exitCode;
  }
}

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const projectRoot = path.resolve(scriptDir, '..');
const pluginsRoot = path.join(projectRoot, 'plugins');
const distDir = path.join(pluginsRoot, 'dist');
const frontendModules = path.join(projectRoot, 'frontend', 'node_modules');

function fail(message) {
  throw new BuildError(message);
}

function isObject(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function checkLocalized(map, label, maxChars) {
  if (!isObject(map)) fail(`${label} must be an object of locale -> text`);
  const keys = Object.keys(map);
  if (keys.length < 1 || keys.length > 16) fail(`${label} needs 1 to 16 entries`);
  if (!('en' in map)) fail(`${label} must contain "en"`);
  for (const key of keys) {
    if (!/^[a-z]{2}$/.test(key)) fail(`${label} has an invalid locale key "${key}"`);
    const value = map[key];
    if (typeof value !== 'string' || value.trim().length < 1 || [...value].length > maxChars) {
      fail(`${label}.${key} must be 1 to ${maxChars} characters`);
    }
  }
}

export function validateManifest(m) {
  if (!isObject(m)) fail('plugin.json must be a JSON object');
  for (const key of Object.keys(m)) {
    if (!MANIFEST_KEYS.includes(key)) fail(`plugin.json has the unknown key "${key}"`);
  }
  if (typeof m.id !== 'string' || !/^[a-z][a-z0-9-]{1,39}$/.test(m.id) || RESERVED_IDS.includes(m.id)) fail('manifest id is invalid or reserved');
  if (typeof m.name !== 'string' || m.name.trim().length < 1 || [...m.name.trim()].length > 60) fail('manifest name must be 1 to 60 characters');
  for (const key of ['version', 'minAppVersion']) {
    if (typeof m[key] !== 'string' || !/^\d{1,4}\.\d{1,4}\.\d{1,4}$/.test(m[key])) fail(`manifest ${key} must look like 1.2.3`);
  }
  if (m.apiVersion !== 1) fail('manifest apiVersion must be 1');
  if (m.author !== undefined && (typeof m.author !== 'string' || [...m.author].length > 120)) fail('manifest author is at most 120 characters');
  if (m.license !== undefined && (typeof m.license !== 'string' || [...m.license].length > 80)) fail('manifest license is at most 80 characters');
  checkLocalized(m.description, 'description', 300);
  if (typeof m.entry !== 'string' || !m.entry.endsWith('.html')) fail('manifest entry must be an .html file');
  if (!isObject(m.contributes) || !Array.isArray(m.contributes.floatNoteViews)) fail('manifest contributes.floatNoteViews is missing');
  const views = m.contributes.floatNoteViews;
  if (views.length < 1 || views.length > 4) fail('a plugin contributes 1 to 4 views');
  const seen = new Set();
  for (const view of views) {
    if (!isObject(view) || typeof view.id !== 'string' || !/^[a-z][a-z0-9-]{0,31}$/.test(view.id) || seen.has(view.id)) fail('a view id is invalid or duplicated');
    seen.add(view.id);
    if (!VIEW_ICONS.includes(view.icon)) fail(`view ${view.id} has an unknown icon`);
    checkLocalized(view.title, `view ${view.id} title`, 40);
  }
}

export function validatePackagePath(p) {
  if (typeof p !== 'string' || p.includes('\\')) return false;
  const segments = p.split('/');
  if (segments.length < 1 || segments.length > 4) return false;
  for (const seg of segments) {
    if (!/^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/.test(seg) || seg.endsWith('.')) return false;
    if (RESERVED_DEVICE_NAMES.test(seg.split('.')[0])) return false;
  }
  return ALLOWED_EXTENSIONS.includes(path.posix.extname(p).toLowerCase());
}

export function validateFiles(files, entry) {
  if (files.length < 1 || files.length > MAX_FILES) fail(`a package holds 1 to ${MAX_FILES} files`);
  const seen = new Set();
  let total = 0;
  for (const f of files) {
    if (!validatePackagePath(f.path)) fail(`file path "${f.path}" is not allowed`);
    const key = f.path.toLowerCase();
    if (seen.has(key)) fail(`file path "${f.path}" appears twice`);
    seen.add(key);
    const bytes = Buffer.byteLength(f.content, 'utf8');
    if (bytes > MAX_FILE_BYTES) fail(`${f.path} is larger than 4 MiB`);
    total += bytes;
  }
  if (total > MAX_CONTENT_BYTES) fail('all files together are larger than 8 MiB');
  if (!seen.has(entry.toLowerCase())) fail(`the entry ${entry} is not part of the package`);
}

function run(command, args, cwd) {
  const result = spawnSync(command, args, { cwd, stdio: 'inherit', shell: false });
  if (result.error) fail(`${command} could not be started: ${result.error.message}`);
  if (result.status !== 0) fail(`${path.basename(args[0] ?? command)} failed with exit code ${result.status}`);
}

function listPlugins(names) {
  if (names.length > 0) return names;
  if (!existsSync(pluginsRoot)) return [];
  return readdirSync(pluginsRoot).filter((n) => n !== 'dist' && existsSync(path.join(pluginsRoot, n, 'plugin.json')));
}

async function bundle(pluginDir, outDir) {
  const viteEntry = path.join(frontendModules, 'vite', 'dist', 'node', 'index.js');
  if (!existsSync(viteEntry)) fail('Vite was not found; run npm --prefix frontend install first');
  const vite = await import(pathToFileURL(viteEntry).href);
  await vite.build({
    configFile: false,
    root: pluginDir,
    publicDir: false,
    logLevel: 'warn',
    build: {
      outDir,
      emptyOutDir: true,
      target: 'es2020',
      minify: true,
      sourcemap: false,
      copyPublicDir: false,
      lib: {
        entry: path.join(pluginDir, 'src', 'main.ts'),
        formats: ['iife'],
        name: 'StpPlugin',
        fileName: () => 'plugin.js',
      },
    },
  });
  const out = path.join(outDir, 'plugin.js');
  if (!existsSync(out)) fail('the bundle did not produce plugin.js');
  return readFileSync(out, 'utf8');
}

async function buildOne(name, dryRun) {
  if (!/^[a-z][a-z0-9-]{1,39}$/.test(name)) fail(`"${name}" is not a plugin folder name`);
  const pluginDir = path.join(pluginsRoot, name);
  const manifestPath = path.join(pluginDir, 'plugin.json');
  if (!existsSync(manifestPath)) fail(`${manifestPath} does not exist`);
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  validateManifest(manifest);
  const outFile = path.join(distDir, `${manifest.id}-${manifest.version}.stpplugin`);
  const buildDir = path.join(pluginDir, '.build');
  const tsc = path.join(frontendModules, 'typescript', 'bin', 'tsc');
  if (dryRun) {
    console.log(`${LOG_PREFIX} ${name}: tsc -p ${path.join(pluginDir, 'tsconfig.json')} --noEmit`);
    console.log(`${LOG_PREFIX} ${name}: vite build ${path.join(pluginDir, 'src', 'main.ts')} -> ${buildDir}`);
    console.log(`${LOG_PREFIX} ${name}: write ${outFile}`);
    return;
  }
  if (!existsSync(tsc)) fail('TypeScript was not found; run npm --prefix frontend install first');
  console.log(`${LOG_PREFIX} ${name}: type check`);
  run(process.execPath, [tsc, '-p', path.join(pluginDir, 'tsconfig.json'), '--noEmit'], projectRoot);
  console.log(`${LOG_PREFIX} ${name}: bundle`);
  let pluginJs;
  try {
    pluginJs = await bundle(pluginDir, buildDir);
  } finally {
    rmSync(buildDir, { recursive: true, force: true });
  }
  const files = [
    { path: 'index.html', content: readFileSync(path.join(pluginDir, 'index.html'), 'utf8') },
    { path: 'styles.css', content: readFileSync(path.join(pluginDir, 'styles.css'), 'utf8') },
    { path: 'plugin.js', content: pluginJs },
  ];
  for (const [source, target] of [['LICENSE', 'LICENSE.txt'], ['NOTICE', 'NOTICE.txt']]) {
    const p = path.join(projectRoot, source);
    if (existsSync(p) && statSync(p).isFile()) {
      const candidate = [...files, { path: target, content: readFileSync(p, 'utf8') }];
      try {
        validateFiles(candidate, manifest.entry);
        files.push(candidate[candidate.length - 1]);
      } catch {
        console.log(`${LOG_PREFIX} ${name}: ${target} left out, the package would exceed its limits`);
      }
    }
  }
  validateFiles(files, manifest.entry);
  const pkg = JSON.stringify({ format: 'savetheplan-plugin', formatVersion: 1, manifest, files });
  const bytes = Buffer.from(pkg, 'utf8');
  if (bytes.length > MAX_PACKAGE_BYTES) fail('the package is larger than 12 MiB');
  mkdirSync(distDir, { recursive: true });
  writeFileSync(outFile, bytes);
  const sha = createHash('sha256').update(bytes).digest('hex');
  console.log(`${LOG_PREFIX} ${name}: wrote ${path.relative(projectRoot, outFile)} (${bytes.length} bytes)`);
  console.log(`${LOG_PREFIX} ${name}: SHA-256 ${sha}`);
}

async function main() {
  const args = process.argv.slice(2);
  const dryRun = args.includes('--dry-run');
  const names = listPlugins(args.filter((a) => !a.startsWith('--')));
  if (names.length === 0) fail('no plugin with a plugin.json was found below plugins/');
  for (const name of names) {
    await buildOne(name, dryRun);
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((err) => {
    console.error(`${LOG_PREFIX} ${err instanceof Error ? err.message : String(err)}`);
    process.exit(err instanceof BuildError ? err.exitCode : 1);
  });
}
