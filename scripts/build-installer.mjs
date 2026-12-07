// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// SaveThePlan Windows NSIS installer build behind `npm run build:installer` (Node 18+).
//
// Steps, with every path resolved relative to this script so the working directory is irrelevant:
//   1. Unless `--skip-exe-build` is passed, run `node scripts/build-exe.mjs`
//   2. Compile `scripts/installer.nsi` with `makensis.exe` into `./SaveThePlanSetup.exe`
//   3. Optional Authenticode signing of `./SaveThePlanSetup.exe` when
//      `SAVETHEPLAN_SIGN_CERT_THUMBPRINT` is set
//   4. Print file size and SHA-256 checksum of `./SaveThePlanSetup.exe`
//
// `node scripts/build-installer.mjs --dry-run` prints the planned steps without running anything.

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const DEFAULT_TIMESTAMP_URL = 'http://timestamp.digicert.com';
const LOG_PREFIX = '[build:installer]';

class BuildError extends Error {
  constructor(message, exitCode = 1) {
    super(message);
    this.exitCode = exitCode;
  }
}

function isSet(value) {
  return typeof value === 'string' && value.trim() !== '';
}

function envPath(value) {
  return value.trim().replace(/^"(.*)"$/, '$1');
}

/** Validates the SHA-1 thumbprint; spaces and invisible marks copied from certmgr are stripped. */
function normalizeThumbprint(raw) {
  const cleaned = raw.replace(/[\s\u200e\u200f\ufeff]/g, '');
  if (!/^[0-9A-Fa-f]{40}$/.test(cleaned)) {
    throw new BuildError(
      'SAVETHEPLAN_SIGN_CERT_THUMBPRINT must be the 40 hex digit SHA-1 thumbprint of the certificate',
    );
  }
  return cleaned.toUpperCase();
}

function buildSignCommand(env, exePath) {
  if (!isSet(env.SAVETHEPLAN_SIGN_CERT_THUMBPRINT)) {
    return null;
  }
  const thumbprint = normalizeThumbprint(env.SAVETHEPLAN_SIGN_CERT_THUMBPRINT);
  const timestampUrl = isSet(env.SAVETHEPLAN_SIGN_TIMESTAMP_URL)
    ? env.SAVETHEPLAN_SIGN_TIMESTAMP_URL.trim()
    : DEFAULT_TIMESTAMP_URL;
  const signtool = isSet(env.SAVETHEPLAN_SIGNTOOL) ? envPath(env.SAVETHEPLAN_SIGNTOOL) : 'signtool';
  return {
    command: signtool,
    args: ['sign', '/sha1', thumbprint, '/fd', 'SHA256', '/tr', timestampUrl, '/td', 'SHA256', exePath],
  };
}

function readAppVersion(tauriConfPath) {
  if (!existsSync(tauriConfPath)) {
    throw new BuildError(`Missing Tauri config: ${tauriConfPath}`);
  }
  const parsed = JSON.parse(readFileSync(tauriConfPath, 'utf8'));
  const version = parsed?.version;
  if (typeof version !== 'string' || !/^\d+\.\d+\.\d+$/.test(version)) {
    throw new BuildError(`Expected X.Y.Z version in ${tauriConfPath}, got ${JSON.stringify(version)}`);
  }
  return version;
}

function findOnPath(executableName) {
  const locator = process.platform === 'win32' ? 'where.exe' : 'which';
  const result = spawnSync(locator, [executableName], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
  if (result.status !== 0 || typeof result.stdout !== 'string') {
    return null;
  }
  const firstLine = result.stdout
    .split(/\r?\n/)
    .map((line) => line.trim())
    .find((line) => line.length > 0 && existsSync(line));
  return firstLine ?? null;
}

/** Resolves makensis.exe from override env var, PATH, Tauri's local NSIS cache, or Program Files. */
function resolveMakensis(env) {
  if (isSet(env.SAVETHEPLAN_MAKENSIS)) {
    const custom = envPath(env.SAVETHEPLAN_MAKENSIS);
    if (!existsSync(custom)) {
      throw new BuildError(`SAVETHEPLAN_MAKENSIS points to a missing file: ${custom}`);
    }
    return custom;
  }

  const fromPath = findOnPath('makensis');
  if (fromPath) {
    return fromPath;
  }

  const candidates = [];
  if (isSet(env.LOCALAPPDATA)) {
    candidates.push(path.join(envPath(env.LOCALAPPDATA), 'tauri', 'NSIS', 'makensis.exe'));
  }
  candidates.push('C:\\Program Files (x86)\\NSIS\\makensis.exe');
  candidates.push('C:\\Program Files\\NSIS\\makensis.exe');

  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return candidate;
    }
  }

  throw new BuildError(
    'Could not locate makensis.exe. Install NSIS or set SAVETHEPLAN_MAKENSIS to makensis.exe.',
  );
}

function runStep(label, command, args, { cwd, env }) {
  console.log(`${LOG_PREFIX} ${label}`);
  const result = spawnSync(command, args, { cwd, env, stdio: 'inherit' });
  if (result.error) {
    throw new BuildError(`${label}: could not start ${command}: ${result.error.message}`);
  }
  if (result.signal) {
    throw new BuildError(`${label}: ${command} was terminated by signal ${result.signal}`);
  }
  if (result.status !== 0) {
    const exitCode = Number.isInteger(result.status) && result.status !== 0 ? result.status : 1;
    throw new BuildError(`${label}: ${command} failed with exit code ${result.status}`, exitCode);
  }
}

function sha256File(filePath) {
  const hash = createHash('sha256');
  hash.update(readFileSync(filePath));
  return hash.digest('hex').toUpperCase();
}

function planInstallerBuild({ env = process.env, projectRoot, skipExeBuild = false }) {
  const tauriConfPath = path.join(projectRoot, 'backend', 'tauri.conf.json');
  const version = readAppVersion(tauriConfPath);
  const exePath = path.join(projectRoot, 'savetheplan.exe');
  const iconPath = path.join(projectRoot, 'backend', 'icons', 'icon.ico');
  const licensePath = path.join(projectRoot, 'LICENSE');
  const noticePath = path.join(projectRoot, 'NOTICE');
  const nsiScript = path.join(projectRoot, 'scripts', 'installer.nsi');
  const buildExeScript = path.join(projectRoot, 'scripts', 'build-exe.mjs');
  const outFile = path.join(projectRoot, 'SaveThePlanSetup.exe');
  const makensis = resolveMakensis(env);

  return {
    projectRoot,
    version,
    skipExeBuild,
    exeBuild: skipExeBuild
      ? null
      : {
          command: process.execPath,
          args: [buildExeScript],
        },
    requiredAssets: [iconPath, licensePath, noticePath, nsiScript],
    exePath,
    outFile,
    nsis: {
      command: makensis,
      args: [
        '/V2',
        // installer.nsi is UTF-8 without BOM; without this flag makensis reads it as ANSI
        // and German umlauts render as mojibake (e.g. "VerknÃ¼pfung").
        '/INPUTCHARSET',
        'UTF8',
        `/DAPP_VERSION=${version}`,
        `/DEXE_PATH=${exePath}`,
        `/DICON_PATH=${iconPath}`,
        `/DLICENSE_PATH=${licensePath}`,
        `/DNOTICE_PATH=${noticePath}`,
        `/DOUT_FILE=${outFile}`,
        nsiScript,
      ],
    },
    sign: buildSignCommand(env, outFile),
  };
}

function main() {
  const args = new Set(process.argv.slice(2));
  const dryRun = args.has('--dry-run');
  const skipExeBuild = args.has('--skip-exe-build');
  const projectRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

  const plan = planInstallerBuild({ env: process.env, projectRoot, skipExeBuild });

  if (dryRun) {
    console.log(JSON.stringify(plan, null, 2));
    return;
  }

  if (plan.exeBuild) {
    runStep('Building savetheplan.exe via scripts/build-exe.mjs', plan.exeBuild.command, plan.exeBuild.args, {
      cwd: projectRoot,
      env: process.env,
    });
  }

  for (const requiredFile of [plan.exePath, ...plan.requiredAssets]) {
    if (!existsSync(requiredFile)) {
      throw new BuildError(`Required file does not exist: ${requiredFile}`);
    }
  }

  runStep(`Compiling NSIS installer v${plan.version}`, plan.nsis.command, plan.nsis.args, {
    cwd: projectRoot,
    env: process.env,
  });

  if (!existsSync(plan.outFile)) {
    throw new BuildError(`makensis finished but ${plan.outFile} does not exist`);
  }

  if (plan.sign) {
    runStep(`Signing ${plan.outFile}`, plan.sign.command, plan.sign.args, {
      cwd: projectRoot,
      env: process.env,
    });
  } else {
    console.log(`${LOG_PREFIX} SAVETHEPLAN_SIGN_CERT_THUMBPRINT is not set, installer stays unsigned`);
  }

  const sizeBytes = statSync(plan.outFile).size;
  const sizeMb = (sizeBytes / (1024 * 1024)).toFixed(2);
  const sha256 = sha256File(plan.outFile);

  console.log(`${LOG_PREFIX} Built ${plan.outFile} (${sizeBytes} bytes / ${sizeMb} MB)`);
  console.log(`${LOG_PREFIX} SHA-256: ${sha256}`);
}

try {
  main();
} catch (err) {
  console.error(`${LOG_PREFIX} ${err instanceof Error ? err.message : String(err)}`);
  process.exit(err instanceof BuildError ? err.exitCode : 1);
}
