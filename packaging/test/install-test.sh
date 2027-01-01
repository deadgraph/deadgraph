#!/usr/bin/env bash
# Installs the packed tarballs into a fresh project and runs the result.
# Usage: packaging/test/install-test.sh   (after packaging/build.js)
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
tarballs="$root/target/npm/tarballs"
work="$root/target/npm-install-test"
fixture="$root/fixtures/nest-chain"

rm -rf "$work"
mkdir -p "$work"
cd "$work"
npm init -y >/dev/null

main_tgz="$(ls "$tarballs"/deadgraph-[0-9]*.tgz)"
platform_tgz="$(ls "$tarballs"/deadgraph-linux-x64-*.tgz)"
npm install --no-audit --no-fund "$platform_tgz" "$main_tgz" >/dev/null

bin="$work/node_modules/.bin/deadgraph"
echo "== version"
"$bin" --version

echo "== agent output on fixtures/nest-chain (expects exit 1: error-level issues)"
set +e
out="$("$bin" --format agent --max-tokens 0 "$fixture")"
code=$?
set -e
echo "$out" | head -3
test "$code" -eq 1 || { echo "exit was $code, expected 1"; exit 1; }
echo "$out" | head -1 | grep -q '^deadgraph/1 ' || { echo "header missing"; exit 1; }

echo "== package has no install script"
node -e '
  const p = require(process.argv[1] + "/node_modules/deadgraph/package.json");
  const bad = Object.keys(p.scripts || {}).filter((k) => /^(pre|post)?install$/.test(k));
  if (bad.length) { console.error("install scripts found:", bad); process.exit(1); }
  console.log("no install scripts");
' "$work"

echo "== DEADGRAPH_BINARY override"
DEADGRAPH_BINARY="$work/node_modules/deadgraph-linux-x64/bin/deadgraph" "$bin" --version

echo "== missing platform package gives a clear error"
mv "$work/node_modules/deadgraph-linux-x64" "$work/moved-aside"
set +e
msg="$("$bin" --version 2>&1)"
code=$?
set -e
mv "$work/moved-aside" "$work/node_modules/deadgraph-linux-x64"
echo "$msg"
test "$code" -eq 3 || { echo "exit was $code, expected 3"; exit 1; }
echo "$msg" | grep -q "platform package deadgraph-linux-x64 is not installed" || { echo "message wrong"; exit 1; }

echo "== binary is executable after install"
test -x "$work/node_modules/deadgraph-linux-x64/bin/deadgraph"

echo "install test passed"
