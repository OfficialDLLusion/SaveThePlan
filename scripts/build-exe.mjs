// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// SaveThePlan release build behind `npm run build:exe` (no dependencies, Node 18 or newer).
//
// Steps, with every path resolved relative to this script so the working directory is irrelevant:
//   1. npm --prefix frontend run build
//   2. cargo build --release --offline --locked --manifest-path backend/Cargo.toml
//   3. copy backend/target/release/savetheplan.exe to ./savetheplan.exe
//      (<CARGO_TARGET_DIR>/release/savetheplan.exe when CARGO_TARGET_DIR is set)
//   4. optional Authenticode signing of ./savetheplan.exe, see below
// Any failure (a tool that cannot be started, a non-zero exit code, a signal) stops the build with
// a non-zero exit code and a message. `node scripts/build-exe.mjs --dry-run` prints the planned
// commands and rustflags without running anything.
//
// Build path remapping: panic locations of dependencies would otherwise embed absolute build paths
// such as C:\Users\<name>\.cargo\registry\src\... in the exe. cargo therefore runs with
// --remap-path-prefix entries for CARGO_HOME (env CARGO_HOME, else %USERPROFILE%\.cargo),
// RUSTUP_HOME (env RUSTUP_HOME, else %USERPROFILE%\.rustup) and the project root. They are passed
// through CARGO_ENCODED_RUSTFLAGS (0x1f separated, so spaces in user names are safe), seeded from
// an existing CARGO_ENCODED_RUSTFLAGS, else from RUSTFLAGS split on whitespace. While either
// variable is set cargo ignores build.rustflags / target.<triple>.rustflags from .cargo/config.toml,
// so put additional flags into RUSTFLAGS. Changing the rustflags invalidates cargo's build cache
// once: the first build with this script (and after any RUSTFLAGS change) rebuilds every crate.
//
// Optional code signing, off by default because it needs the owner's certificate in the Windows
// certificate store. Set SAVETHEPLAN_SIGN_CERT_THUMBPRINT to the certificate's SHA-1 thumbprint to
// run, after the copy:
//   signtool sign /sha1 <thumbprint> /fd SHA256 /tr <timestamp url> /td SHA256 savetheplan.exe
// SAVETHEPLAN_SIGNTOOL selects the signtool executable (default: signtool from PATH) and
// SAVETHEPLAN_SIGN_TIMESTAMP_URL the RFC 3161 timestamp server (default:
// http://timestamp.digicert.com). The build fails when signing fails.

import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, realpathSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const ENCODED_FLAG_SEPARATOR = '\x1f';
const DEFAULT_TIMESTAMP_URL = 'http://timestamp.digicert.com';
const LOG_PREFIX = '[build:exe]';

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
  /* Tolerate a value pasted with surrounding quotes */
  return value.trim().replace(/^"(.*)"$/, '$1');
}

function tryRealpath(candidate) {
  try {
    return realpathSync.native(candidate);
  } catch {
    return null;
  }
}

/**
 * Builds the --remap-path-prefix flags. Every prefix is mapped as given and in its resolved real
 * form (long names, on-disk casing). The flags are ordered from the shortest to the longest prefix
 * because rustc applies the last matching mapping, so a nested prefix (for example a CARGO_HOME
 * inside the project folder) wins over its parent. Relative CARGO_HOME / RUSTUP_HOME values are
 * resolved against the project root, which is the working directory cargo runs in.
 */
export function buildRemapPathPrefixFlags({
  env = process.env,
  projectRoot,
  userHome = homedir(),
  pathModule = path,
  realpath = tryRealpath,
}) {
  const root = pathModule.resolve(projectRoot);
  const profileDir = isSet(env.USERPROFILE) ? envPath(env.USERPROFILE) : userHome;
  const cargoHome = isSet(env.CARGO_HOME)
    ? pathModule.resolve(root, envPath(env.CARGO_HOME))
    : pathModule.join(profileDir, '.cargo');
  const rustupHome = isSet(env.RUSTUP_HOME)
    ? pathModule.resolve(root, envPath(env.RUSTUP_HOME))
    : pathModule.join(profileDir, '.rustup');

  const mappings = [];
  const seen = new Set();
  for (const [prefix, replacement] of [
    [root, '/savetheplan'],
    [rustupHome, '/rustup'],
    [cargoHome, '/cargo'],
  ]) {
    for (const variant of [prefix, realpath(prefix)]) {
      if (variant && !seen.has(variant)) {
        seen.add(variant);
        mappings.push({ prefix: variant, replacement, order: mappings.length });
      }
    }
  }

  return mappings
    .sort((a, b) => a.prefix.length - b.prefix.length || a.order - b.order)
    .map(({ prefix, replacement }) => `--remap-path-prefix=${prefix}=${replacement}`);
}

/**
 * Returns the CARGO_ENCODED_RUSTFLAGS value: the existing CARGO_ENCODED_RUSTFLAGS (cargo treats a
 * set but empty value as "no flags"), else RUSTFLAGS split on whitespace, followed by extraFlags.
 */
export function buildEncodedRustflags(env, extraFlags) {
  let seed = [];
  if (typeof env.CARGO_ENCODED_RUSTFLAGS === 'string') {
    if (env.CARGO_ENCODED_RUSTFLAGS !== '') {
      seed = env.CARGO_ENCODED_RUSTFLAGS.split(ENCODED_FLAG_SEPARATOR);
    }
  } else if (typeof env.RUSTFLAGS === 'string') {
    seed = env.RUSTFLAGS.split(/\s+/).filter((flag) => flag !== '');
  }
  return [...seed, ...extraFlags].join(ENCODED_FLAG_SEPARATOR);
}

/** Quotes one argument for a cmd.exe command line (only needed for the npm.cmd fallback). */
export function quoteForCmd(arg) {
  if (/["%!\r\n]/.test(arg)) {
    throw new BuildError(
      `Cannot pass ${JSON.stringify(arg)} to npm.cmd safely; start the build with "npm run build:exe"`,
    );
  }
  return /^[A-Za-z0-9_\-.:\\/=+,@]+$/.test(arg) ? arg : `"${arg}"`;
}

/**
 * Decides how to start npm. Since Node's CVE-2024-27980 fix npm.cmd can only be spawned through a
 * shell, so npm's JavaScript entry point is run with this Node binary instead whenever possible:
 * the npm that started this script (npm_execpath), else the npm bundled next to node.exe. Only if
 * neither exists, npm.cmd is started through cmd.exe with quoted arguments.
 */
export function resolveNpmInvocation({
  env = process.env,
  platform = process.platform,
  nodePath = process.execPath,
  pathModule = path,
  exists = existsSync,
}) {
  const npmCli = isSet(env.npm_execpath) ? env.npm_execpath.trim() : '';
  if (npmCli && /^npm-cli\.[cm]?js$/i.test(pathModule.basename(npmCli)) && exists(npmCli)) {
    return { command: nodePath, prefixArgs: [npmCli], useShell: false };
  }
  if (platform === 'win32') {
    const nodeDir = pathModule.dirname(nodePath);
    const bundledCli = pathModule.join(nodeDir, 'node_modules', 'npm', 'bin', 'npm-cli.js');
    if (exists(bundledCli)) {
      return { command: nodePath, prefixArgs: [bundledCli], useShell: false };
    }
    return { command: 'npm.cmd', prefixArgs: [], useShell: true };
  }
  return { command: 'npm', prefixArgs: [], useShell: false };
}

/** Validates the SHA-1 thumbprint; spaces and the invisible marks certmgr copies are dropped. */
export function normalizeThumbprint(raw) {
  const cleaned = raw.replace(/[\s\u200e\u200f\ufeff]/g, '');
  if (!/^[0-9A-Fa-f]{40}$/.test(cleaned)) {
    throw new BuildError(
      'SAVETHEPLAN_SIGN_CERT_THUMBPRINT must be the 40 hex digit SHA-1 thumbprint of the certificate',
    );
  }
  return cleaned.toUpperCase();
}

/** Returns the signtool invocation, or null when signing was not requested. */
export function buildSignCommand(env, exePath) {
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

/** Plans every step without running anything; used by the build itself and by --dry-run. */
export function planBuild({ env = process.env, projectRoot, platform = process.platform }) {
  const frontendDir = path.join(projectRoot, 'frontend');
  const manifestPath = path.join(projectRoot, 'backend', 'Cargo.toml');
  const targetDir = isSet(env.CARGO_TARGET_DIR)
    ? path.resolve(projectRoot, envPath(env.CARGO_TARGET_DIR))
    : path.join(projectRoot, 'backend', 'target');
  const outputExe = path.join(projectRoot, 'savetheplan.exe');
  const npm = resolveNpmInvocation({ env, platform });

  return {
    projectRoot,
    frontend: {
      command: npm.command,
      args: [...npm.prefixArgs, '--prefix', frontendDir, 'run', 'build'],
      useShell: npm.useShell,
    },
    cargo: {
      command: 'cargo',
      args: ['build', '--release', '--offline', '--locked', '--manifest-path', manifestPath],
      encodedRustflags: buildEncodedRustflags(env, buildRemapPathPrefixFlags({ env, projectRoot })),
    },
    builtExe: path.join(targetDir, 'release', 'savetheplan.exe'),
    outputExe,
    sign: buildSignCommand(env, outputExe),
  };
}

function runStep(label, command, args, { useShell = false, cwd, env }) {
  console.log(`${LOG_PREFIX} ${label}`);
  const options = { cwd, env, stdio: 'inherit' };
  const result = useShell
    ? spawnSync([command, ...args.map(quoteForCmd)].join(' '), { ...options, shell: true })
    : spawnSync(command, args, options);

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

function main() {
  const projectRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
  const plan = planBuild({ env: process.env, projectRoot });

  if (process.argv.includes('--dry-run')) {
    console.log(JSON.stringify(plan, null, 2));
    return;
  }

  runStep('Building the frontend', plan.frontend.command, plan.frontend.args, {
    useShell: plan.frontend.useShell,
    cwd: projectRoot,
    env: process.env,
  });

  runStep('Building the release exe with remapped build paths', plan.cargo.command, plan.cargo.args, {
    cwd: projectRoot,
    env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: plan.cargo.encodedRustflags },
  });

  if (!existsSync(plan.builtExe)) {
    throw new BuildError(`cargo finished but ${plan.builtExe} does not exist`);
  }
  copyFileSync(plan.builtExe, plan.outputExe);
  console.log(`${LOG_PREFIX} Copied ${plan.builtExe} to ${plan.outputExe}`);

  if (plan.sign) {
    runStep(`Signing ${plan.outputExe}`, plan.sign.command, plan.sign.args, {
      cwd: projectRoot,
      env: process.env,
    });
  } else {
    console.log(`${LOG_PREFIX} SAVETHEPLAN_SIGN_CERT_THUMBPRINT is not set, the exe stays unsigned`);
  }
}

try {
  main();
} catch (err) {
  console.error(`${LOG_PREFIX} ${err instanceof Error ? err.message : String(err)}`);
  process.exit(err instanceof BuildError ? err.exitCode : 1);
}
