"use strict";

const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");

test("launcher executes a cached binary when PHONE_CLI_CACHE_DIR is the current directory", {
  skip: process.platform === "win32",
}, (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "phone-cli-cache-test-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));

  // Isolate the launcher so an existing Rust build cannot bypass the cache.
  const launcherDir = path.join(dir, "package", "bin");
  fs.mkdirSync(launcherDir, { recursive: true });
  const launcher = path.join(launcherDir, "phone.js");
  fs.copyFileSync(path.join(__dirname, "phone.js"), launcher);

  const bin = path.join(dir, "phone");
  fs.writeFileSync(bin, '#!/bin/sh\nprintf "cached binary: %s\\n" "$1"\n', { mode: 0o755 });

  const result = spawnSync(process.execPath, [launcher, "--version"], {
    cwd: dir,
    encoding: "utf8",
    env: {
      ...process.env,
      PHONE_CLI_BIN: "",
      PHONE_CLI_CACHE_DIR: ".",
      PATH: path.join(dir, "missing-path"),
    },
  });

  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout, "cached binary: --version\n");
});
