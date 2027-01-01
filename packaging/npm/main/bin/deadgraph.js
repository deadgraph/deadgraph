#!/usr/bin/env node
'use strict';

// Launcher for the deadgraph binary. It finds the binary for this platform in the
// matching platform package and runs it with the same arguments, stdio, exit code
// and signals. It never downloads anything, and the package has no install script.

const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');

// Keys are `${process.platform}-${process.arch}`. Keep in step with packaging/platforms.json.
const PLATFORM_PACKAGES = {
  'linux-x64': 'deadgraph-linux-x64',
};

function fail(message, code = 3) {
  process.stderr.write(`deadgraph: ${message}\n`);
  process.exit(code);
}

function binaryPath() {
  const override = process.env.DEADGRAPH_BINARY;
  if (override) {
    if (!fs.existsSync(override)) {
      fail(`DEADGRAPH_BINARY is set to ${override}, which does not exist.`);
    }
    return override;
  }

  const key = `${process.platform}-${process.arch}`;
  const pkg = PLATFORM_PACKAGES[key];
  if (!pkg) {
    fail(
      `no deadgraph binary for ${key}. Supported: ${Object.keys(PLATFORM_PACKAGES).join(', ')}. ` +
        'Set DEADGRAPH_BINARY to a binary you built yourself.',
    );
  }

  let manifest;
  try {
    manifest = require.resolve(`${pkg}/package.json`);
  } catch {
    fail(
      `the platform package ${pkg} is not installed (platform ${key}). ` +
        'Usual causes: the install left out optional dependencies (--omit=optional or --no-optional), ' +
        'or the lockfile was made on another operating system. Fix: reinstall with optional dependencies, ' +
        'or delete the lockfile and run npm install on this machine. You can also set DEADGRAPH_BINARY.',
    );
  }

  const exe = process.platform === 'win32' ? 'deadgraph.exe' : 'deadgraph';
  const bin = path.join(path.dirname(manifest), 'bin', exe);
  if (!fs.existsSync(bin)) {
    fail(`${pkg} is installed but has no binary at ${bin}. Reinstall it.`);
  }
  try {
    fs.accessSync(bin, fs.constants.X_OK);
  } catch {
    fail(`${bin} is not executable. Run: chmod +x "${bin}"`);
  }
  return bin;
}

const child = spawn(binaryPath(), process.argv.slice(2), { stdio: 'inherit' });

for (const signal of ['SIGINT', 'SIGTERM']) {
  process.on(signal, () => {
    try {
      child.kill(signal);
    } catch {
      // The child has already exited.
    }
  });
}

child.on('error', (err) => fail(`cannot start the binary: ${err.message}`));

child.on('exit', (code, signal) => {
  if (signal) {
    // Re-raise the signal that ended the child, so that our own exit looks the same.
    process.removeAllListeners(signal);
    process.kill(process.pid, signal);
    return;
  }
  process.exitCode = code;
});
