import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import {
  CodeintError,
  agentInstall,
  agentStatus,
  baselineUpdate,
  check,
  churn,
  config,
  coupling,
  diff,
  doctor,
  guard,
  impact,
  init,
  pluginTest,
  ratchetUpdate,
  report,
  resolveBinary,
  schema,
  stateCheck,
  trace,
  trend,
} from "../lib/index.mjs";

const binaryPath = process.env.CODEINT_BIN;

function git(cwd, args) {
  execFileSync("git", args, {
    cwd,
    stdio: "ignore",
    env: { ...process.env, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1" },
  });
}

function withTempDir(prefix, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), prefix));
  return Promise.resolve()
    .then(() => fn(dir))
    .finally(() => {
      fs.rmSync(dir, { recursive: true, force: true });
    });
}

function makeRepo(prefix = "codeint-js-sdk-") {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), prefix));
  git(dir, ["init", "-b", "main"]);
  git(dir, ["config", "user.email", "dev@example.com"]);
  git(dir, ["config", "user.name", "Dev"]);
  fs.mkdirSync(path.join(dir, "src"), { recursive: true });
  fs.writeFileSync(
    path.join(dir, "src/leaf.ts"),
    "export function value(x: boolean): boolean {\n  return x;\n}\n"
  );
  fs.writeFileSync(
    path.join(dir, "src/app.ts"),
    "import { value } from './leaf';\nexport function ok(x: boolean): boolean {\n  return value(x);\n}\n"
  );
  git(dir, ["add", "."]);
  git(dir, ["commit", "-m", "initial"]);
  return dir;
}

function makeRepoWithCommits(commitCount, prefix = "codeint-js-sdk-trend-") {
  const dir = makeRepo(prefix);
  for (let i = 2; i <= commitCount; i += 1) {
    fs.writeFileSync(
      path.join(dir, "src/leaf.ts"),
      `export function value(x: boolean): boolean {\n  return x && ${i} > 0;\n}\n`
    );
    git(dir, ["add", "src/leaf.ts"]);
    git(dir, ["commit", "-m", `commit ${i}`]);
  }
  return dir;
}

function withRepo(fn, prefix) {
  const repo = makeRepo(prefix);
  return Promise.resolve()
    .then(() => fn(repo))
    .finally(() => {
      fs.rmSync(repo, { recursive: true, force: true });
    });
}

test("check, diff, trend, report, ratchetUpdate, baselineUpdate, and operational exit 2", async () => {
  assert.ok(binaryPath, "CODEINT_BIN must point to built codeint binary");
  assert.equal(resolveBinary(), path.resolve(binaryPath));

  await withRepo(async (repo) => {
    const okCheck = await check({ cwd: repo, binaryPath });
    assert.equal(okCheck.passed, true);
    assert.equal(okCheck.exitCode, 0);
    assert.equal(okCheck.report.files, 2);
    assert.ok(okCheck.report.source_sets.production);
    assert.equal(typeof okCheck.report.source_sets.production.erosion.metric_version, "number");

    const savedReport = path.join(repo, "saved-report.json");
    await check({ cwd: repo, binaryPath, output: savedReport });
    const markdown = await report(savedReport, { cwd: repo, binaryPath, format: "markdown", all: true });
    assert.ok(markdown.includes("codeint"));
    fs.rmSync(savedReport);

    const ratchet = await ratchetUpdate({ cwd: repo, binaryPath, reset: false });
    assert.equal(ratchet.created, true);
    assert.ok(ratchet.total_entries >= 1);

    const baseline = await baselineUpdate({ cwd: repo, binaryPath, reset: false });
    assert.equal(baseline.created, true);

    fs.writeFileSync(
      path.join(repo, "codeint.jsonc"),
      JSON.stringify({ budgets: { production: { verbosity: 0 } } })
    );
    fs.writeFileSync(
      path.join(repo, "src/app.ts"),
      "import { value } from './leaf';\nexport function bad(x: boolean): boolean {\n  if (value(x)) {\n    return true;\n  } else {\n    return false;\n  }\n}\n"
    );

    const failedCheck = await check({ cwd: repo, binaryPath, ignoreBaseline: true, all: true });
    assert.equal(failedCheck.passed, false);
    assert.equal(failedCheck.exitCode, 1);
    assert.ok(failedCheck.failures.length >= 1);

    const cacheDir = path.join(repo, ".cache");
    const failedDiff = await diff("HEAD", { cwd: repo, binaryPath, resultCache: cacheDir, all: true });
    assert.equal(failedDiff.passed, false);
    assert.equal(failedDiff.exitCode, 1);
    assert.ok(failedDiff.failures.length >= 1);

    const history = await trend({ cwd: repo, binaryPath, resultCache: cacheDir });
    assert.equal(history.commits, 1);
    assert.ok(history.source_sets.production);
  });

  await withTempDir("codeint-non-git-", async (outside) => {
    await assert.rejects(
      () => check({ cwd: outside, binaryPath }),
      (err) => err instanceof CodeintError && err.exitCode === 2
    );
  });
});

test("check parses the File size section only when a limit is configured", async () => {
  await withRepo(async (repo) => {
    const unlimited = await check({ cwd: repo, binaryPath });
    assert.equal(unlimited.report.source_sets.production.file_size, undefined);

    fs.writeFileSync(
      path.join(repo, "codeint.json"),
      JSON.stringify({ file_size: { max_source_lines: 2 } })
    );
    const limited = await check({ cwd: repo, binaryPath });
    const fileSize = limited.report.source_sets.production.file_size;
    assert.equal(fileSize.max_source_lines, 2);
    assert.equal(fileSize.metric_version, 1);
    assert.equal(fileSize.source_lines, 7);
    assert.equal(fileSize.excess_lines, 3);
    assert.deepEqual(
      fileSize.findings.map(({ path: file, source_lines, excess_lines }) => [file, source_lines, excess_lines]),
      [
        ["src/app.ts", 4, 2],
        ["src/leaf.ts", 3, 1],
      ]
    );
  }, "codeint-js-sdk-file-size-");
});

test("init supports jsonc, json, toml, yaml, and adopt without hardcoded fallback", async () => {
  const cases = [
    ["jsonc", "codeint.jsonc"],
    ["json", "codeint.json"],
    ["toml", "codeint.toml"],
    ["yaml", "codeint.yaml"],
  ];
  for (const [format, expectedName] of cases) {
    await withRepo(async (repo) => {
      const initialized = await init({ cwd: repo, binaryPath, format });
      assert.ok(initialized.configPath.endsWith(expectedName));
      assert.equal(fs.existsSync(initialized.configPath), true);
      assert.equal(initialized.adopted, undefined);
    });
  }

  for (const prefix of ["codeint-js-sdk-", "codeint-dir (123 copy)-"]) {
    await withRepo(async (repo) => {
      const adopted = await init({ cwd: repo, binaryPath, format: "yaml", adopt: true });
      assert.ok(adopted.configPath.endsWith("codeint.yaml"));
      assert.ok(adopted.adopted);
      assert.ok(adopted.adopted.ratchetPath.endsWith("ratchet.json"));
      assert.ok(adopted.adopted.baselinePath.endsWith("baseline.json"));
      assert.equal(fs.existsSync(adopted.adopted.ratchetPath), true);
      assert.equal(fs.existsSync(adopted.adopted.baselinePath), true);
      if (prefix.includes("(123 copy)")) {
        assert.ok(adopted.adopted.ratchetPath.includes("(123 copy)"));
        assert.ok(adopted.adopted.baselinePath.includes("(123 copy)"));
      }
    }, prefix);
  }
});

test("CodeintError preserves cause on direct and wrapped errors", async () => {
  const root = new Error("root failure");
  const wrapped = new CodeintError("wrapped failure", 2, "stderr", { cause: root });
  assert.equal(wrapped.cause, root);

  await withTempDir("codeint-missing-bin-", async (dir) => {
    await assert.rejects(
      () => check({ cwd: dir, binaryPath: path.join(dir, "missing-codeint") }),
      (err) => err instanceof CodeintError && err.exitCode === 2 && err.cause instanceof Error
    );
  });
});

test("impact, trace, guard, schema, config, doctor, churn, and coupling", async () => {
  await withRepo(async (repo) => {
    const blasted = await impact({ cwd: repo, binaryPath, paths: ["src/leaf.ts"], depth: 2 });
    assert.equal(blasted.targets.length, 1);
    assert.equal(blasted.summary.direct_dependents, 1);

    const traced = await trace("src/app.ts", "src/leaf.ts", { cwd: repo, binaryPath, all: true, maxPaths: 5 });
    assert.equal(traced.connected, true);
    assert.equal(traced.shortest_distance, 1);

    const guarded = await guard("src/app.ts", { cwd: repo, binaryPath });
    assert.equal(guarded.path, "src/app.ts");
    assert.equal(guarded.exists, true);

    const manifest = await schema({ cwd: repo, binaryPath });
    assert.equal(manifest.name, "codeint");
    assert.equal(manifest.metrics.length, 27);

    const resolved = await config({
      cwd: repo,
      binaryPath,
      pluginMemoryMb: 128,
      pluginTimeoutMs: 5000,
      budgets: ["production.erosion=0.2"],
    });
    assert.equal(resolved.config_file_present, false);
    assert.ok(resolved.settings.some((entry) => entry.key === "plugin_limits.memory_mb"));

    const healthyDoctor = await doctor({ cwd: repo, binaryPath });
    assert.equal(healthyDoctor.passed, true);
    assert.equal(healthyDoctor.exitCode, 0);
    assert.equal(healthyDoctor.report.summary.errors, 0);

    const churnReport = await churn({ cwd: repo, binaryPath, commits: 5, all: true });
    assert.equal(churnReport.commits_analyzed, 1);

    const couplingReport = await coupling({
      cwd: repo,
      binaryPath,
      commits: 5,
      maxCommitFiles: 50,
      minCoChanges: 1,
      minRatio: 0.1,
      includeTests: true,
    });
    assert.equal(couplingReport.commits_analyzed, 1);
    assert.equal(couplingReport.min_co_changes, 1);
  });

  await withTempDir("codeint-doctor-fail-", async (outside) => {
    fs.writeFileSync(path.join(outside, "codeint.json"), "{ invalid json");
    const brokenDoctor = await doctor({ cwd: outside, binaryPath });
    assert.equal(brokenDoctor.passed, false);
    assert.equal(brokenDoctor.exitCode, 1);
    assert.ok(brokenDoctor.report.summary.errors >= 1);
  });
});

test("agentStatus, agentInstall, and pluginTest gated exit 1 vs exit 2", async () => {
  await withTempDir("codeint-agent-home-", async (configRoot) => {
    const status = await agentStatus({ binaryPath, configRoot, client: "codex" });
    assert.equal(status.agents.length, 1);
    assert.equal(status.agents[0].client, "codex");

    const preview = await agentInstall({ binaryPath, configRoot, client: "codex", dryRun: true });
    assert.equal(preview.dry_run, true);
    assert.equal(preview.results.length, 1);
    assert.equal(preview.results[0].written, false);
  });

  await withTempDir("codeint-plugin-test-", async (dir) => {
    const emptyWasm = path.join(dir, "empty.wasm");
    fs.writeFileSync(emptyWasm, Buffer.from([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]));
    const failedPlugin = await pluginTest(emptyWasm, {
      binaryPath,
      kind: "language",
      pluginMemoryMb: 64,
      pluginTimeoutMs: 2000,
    });
    assert.equal(failedPlugin.passed, false);
    assert.equal(failedPlugin.exitCode, 1);
    assert.equal(failedPlugin.report.kind, "language");
    assert.ok(failedPlugin.report.summary.failed >= 1);

    await assert.rejects(
      () => pluginTest(path.join(dir, "missing.wasm"), { binaryPath }),
      (err) => err instanceof CodeintError && err.exitCode === 2
    );
  });
});

test("trend forwards commits option across below, at, and above 20 and rejects invalid combinations", async () => {
  const repo = makeRepoWithCommits(25);
  try {
    const five = await trend({ cwd: repo, binaryPath, commits: 5 });
    assert.equal(five.commits, 5);
    assert.equal(five.source_sets.production.length, 5);

    const twenty = await trend({ cwd: repo, binaryPath, commits: 20 });
    assert.equal(twenty.commits, 20);
    assert.equal(twenty.source_sets.production.length, 20);

    const twentyFive = await trend({ cwd: repo, binaryPath, commits: 25 });
    assert.equal(twentyFive.commits, 25);
    assert.equal(twentyFive.source_sets.production.length, 25);

    await assert.rejects(
      () => trend({ cwd: repo, binaryPath, commits: 0 }),
      (err) => err instanceof CodeintError && err.exitCode === 2
    );

    await assert.rejects(
      () => trend({ cwd: repo, binaryPath, since: "2020-01-01", commits: 5 }),
      (err) => err instanceof CodeintError && err.exitCode === 2
    );
  } finally {
    fs.rmSync(repo, { recursive: true, force: true });
  }
});

test("binary resolution failures throw and asynchronously reject with CodeintError exitCode 2 and cause", async () => {
  await withTempDir("codeint-bin-res-", async (dir) => {
    const missingOverride = path.join(dir, "missing-codeint");
    assert.throws(
      () => resolveBinary(missingOverride),
      (err) => err instanceof CodeintError && err.exitCode === 2 && err.cause instanceof Error
    );

    const overridePromise = check({ cwd: dir, binaryPath: missingOverride });
    assert.ok(overridePromise instanceof Promise);
    await assert.rejects(
      () => overridePromise,
      (err) => err instanceof CodeintError && err.exitCode === 2 && err.cause instanceof Error
    );

    const savedEnv = process.env.CODEINT_BIN;
    delete process.env.CODEINT_BIN;
    try {
      assert.throws(
        () => resolveBinary(),
        (err) => err instanceof CodeintError && err.exitCode === 2 && err.cause instanceof Error
      );

      for (const invoke of [
        () => check({ cwd: dir }),
        () => init({ cwd: dir }),
        () => trend({ cwd: dir }),
        () => report("missing.json", { cwd: dir }),
      ]) {
        const promise = invoke();
        assert.ok(promise instanceof Promise);
        await assert.rejects(
          () => promise,
          (err) => err instanceof CodeintError && err.exitCode === 2 && err.cause instanceof Error
        );
      }

      const originalPlatform = Object.getOwnPropertyDescriptor(process, "platform");
      Object.defineProperty(process, "platform", { value: "freebsd", configurable: true });
      try {
        assert.throws(
          () => resolveBinary(),
          (err) => err instanceof CodeintError && err.exitCode === 2
        );

        const unsupportedPromise = check({ cwd: dir });
        assert.ok(unsupportedPromise instanceof Promise);
        await assert.rejects(
          () => unsupportedPromise,
          (err) => err instanceof CodeintError && err.exitCode === 2
        );
      } finally {
        Object.defineProperty(process, "platform", originalPlatform);
      }
    } finally {
      if (savedEnv !== undefined) {
        process.env.CODEINT_BIN = savedEnv;
      }
    }

    const platformPkg = `@avidian/codeint-${process.platform}-${process.arch}`;
    const fakeNodeModules = path.join(dir, "node_modules");
    const fakePkgDir = path.join(fakeNodeModules, ...platformPkg.split("/"));
    fs.mkdirSync(fakePkgDir, { recursive: true });
    fs.writeFileSync(
      path.join(fakePkgDir, "package.json"),
      JSON.stringify({ name: platformPkg, version: "0.9.0" })
    );

    const sdkEntry = path.resolve(path.dirname(new URL(import.meta.url).pathname), "../lib/index.cjs");
    const childEnv = { ...process.env, NODE_PATH: fakeNodeModules };
    delete childEnv.CODEINT_BIN;
    const probeScript = [
      `const assert = require("node:assert/strict");`,
      `const { CodeintError, check, resolveBinary } = require(${JSON.stringify(sdkEntry)});`,
      `assert.throws(() => resolveBinary(), (err) => err instanceof CodeintError && err.exitCode === 2 && err.cause instanceof Error);`,
      `const p = check({ cwd: ${JSON.stringify(dir)} });`,
      `assert.ok(p instanceof Promise);`,
      `p.then(() => { process.exit(1); }, (err) => { assert.ok(err instanceof CodeintError && err.exitCode === 2 && err.cause instanceof Error); });`,
    ].join("\n");
    execFileSync(process.execPath, ["-e", probeScript], { env: childEnv, stdio: "pipe" });
  });
});

test("diff format renders all 6 formats with typed report, supports output, and omits rendered when format is absent", async () => {
  await withRepo(async (repo) => {
    const cleanDiff = await diff("HEAD", { cwd: repo, binaryPath });
    assert.equal(cleanDiff.passed, true);
    assert.equal(cleanDiff.exitCode, 0);
    assert.equal(cleanDiff.rendered, undefined);

    fs.writeFileSync(
      path.join(repo, "codeint.jsonc"),
      JSON.stringify({ budgets: { production: { verbosity: 0 } } })
    );
    fs.writeFileSync(
      path.join(repo, "src/app.ts"),
      "import { value } from './leaf';\nexport function bad(x: boolean): boolean {\n  if (value(x)) {\n    return true;\n  } else {\n    return false;\n  }\n}\n"
    );

    const unformatted = await diff("HEAD", { cwd: repo, binaryPath, all: true });
    assert.equal(unformatted.passed, false);
    assert.equal(unformatted.exitCode, 1);
    assert.equal(unformatted.rendered, undefined);

    for (const format of ["toon", "text", "json", "sarif", "markdown", "codeclimate"]) {
      const formatted = await diff("HEAD", { cwd: repo, binaryPath, format, all: true });
      assert.equal(formatted.passed, false);
      assert.equal(formatted.exitCode, 1);
      assert.ok(formatted.failures.length >= 1);
      assert.equal(formatted.report.base.ref, "HEAD");
      assert.equal(typeof formatted.rendered, "string");
      assert.ok(formatted.rendered.trim().length > 0);
      if (format === "json") {
        const parsed = JSON.parse(formatted.rendered);
        assert.equal(parsed.base.ref, "HEAD");
      } else if (format === "sarif") {
        const sarif = JSON.parse(formatted.rendered);
        assert.equal(sarif.version, "2.1.0");
      } else if (format === "markdown") {
        assert.ok(formatted.rendered.includes("#") || formatted.rendered.includes("|"));
      } else if (format === "codeclimate") {
        const issues = JSON.parse(formatted.rendered);
        assert.ok(Array.isArray(issues));
        assert.ok(issues.length >= 1);
      }
    }

    const written = await diff("HEAD", {
      cwd: repo,
      binaryPath,
      format: "markdown",
      output: "diff-report.md",
      all: true,
    });
    assert.equal(written.passed, false);
    assert.equal(written.exitCode, 1);
    assert.equal(written.report.base.ref, "HEAD");
    assert.equal(written.rendered, fs.readFileSync(path.join(repo, "diff-report.md"), "utf8"));
  });
});

test("diff forwards renameThreshold to match or split renamed files", async () => {
  await withRepo(async (repo) => {
    fs.writeFileSync(
      path.join(repo, "src/legacy.ts"),
      [
        "export function legacyCheck(a: boolean, b: boolean): boolean {",
        "  if (a) {",
        "    return true;",
        "  } else {",
        "    return false;",
        "  }",
        "}",
        "export function helperOne(x: number): number {",
        "  return x + 1;",
        "}",
        "export function helperTwo(x: number): number {",
        "  return x + 2;",
        "}",
      ].join("\n") + "\n"
    );
    git(repo, ["add", "src/legacy.ts"]);
    git(repo, ["commit", "-m", "add legacy file"]);

    fs.renameSync(path.join(repo, "src/legacy.ts"), path.join(repo, "src/renamed.ts"));

    const matched = await diff("HEAD", { cwd: repo, binaryPath, renameThreshold: 50, all: true });
    const matchedVerbosity = matched.report.source_sets.production.verbosity;
    assert.equal(matchedVerbosity.new.length, 0);
    assert.equal(matchedVerbosity.resolved.length, 0);
    assert.ok(matchedVerbosity.unchanged >= 1);

    const disabled = await diff("HEAD", { cwd: repo, binaryPath, renameThreshold: 0, all: true });
    const disabledVerbosity = disabled.report.source_sets.production.verbosity;
    assert.ok(disabledVerbosity.new.length >= 1);
    assert.ok(disabledVerbosity.resolved.length >= 1);
  });
});

test("stateCheck passes, detects violations, supports headRef, renameThreshold, output, and rejects exit 2", async () => {
  await withRepo(async (repo) => {
    const branches = Array.from({ length: 12 }, (_, i) => `  if (n === ${i}) return ${i + 1};`);
    fs.writeFileSync(
      path.join(repo, "src/legacy.ts"),
      `export function legacyEroded(n: number): number {\n${branches.join("\n")}\n  return 0;\n}\n`
    );
    git(repo, ["add", "src/legacy.ts"]);
    git(repo, ["commit", "-m", "add legacy"]);

    await ratchetUpdate({ cwd: repo, binaryPath });
    fs.writeFileSync(
      path.join(repo, ".codeint/baseline.json"),
      JSON.stringify(
        {
          schema_version: 2,
          source_sets: {
            production: {
              erosion: {
                metric_version: 1,
                findings: [{ id: "src/legacy.ts:1:legacyEroded", content: "0000000000001111", line: 1 }],
              },
            },
          },
        },
        null,
        2
      )
    );
    git(repo, ["add", ".codeint"]);
    git(repo, ["commit", "-m", "commit state"]);

    const clean = await stateCheck("main", { cwd: repo, binaryPath });
    assert.equal(clean.passed, true);
    assert.equal(clean.exitCode, 0);
    assert.equal(clean.report.passed, true);
    assert.equal(clean.report.base.ref, "main");
    assert.equal(clean.report.head.kind, "working_tree");
    assert.equal(clean.report.violations.length, 0);

    const saved = await stateCheck("main", {
      cwd: repo,
      binaryPath,
      output: "state-check.json",
    });
    assert.equal(saved.passed, true);
    assert.equal(JSON.parse(fs.readFileSync(path.join(repo, "state-check.json"), "utf8")).passed, true);

    fs.renameSync(path.join(repo, "src/legacy.ts"), path.join(repo, "src/legacy-renamed.ts"));
    fs.writeFileSync(
      path.join(repo, ".codeint/baseline.json"),
      JSON.stringify(
        {
          schema_version: 2,
          source_sets: {
            production: {
              erosion: {
                metric_version: 1,
                findings: [
                  { id: "src/legacy-renamed.ts:1:legacyEroded", content: "0000000000002222", line: 1 },
                ],
              },
            },
          },
        },
        null,
        2
      )
    );

    const renameMatched = await stateCheck("main", { cwd: repo, binaryPath, renameThreshold: 50 });
    assert.equal(renameMatched.passed, true);
    assert.equal(renameMatched.exitCode, 0);

    const renameDisabled = await stateCheck("main", { cwd: repo, binaryPath, renameThreshold: 0 });
    assert.equal(renameDisabled.passed, false);
    assert.equal(renameDisabled.exitCode, 1);
    assert.ok(renameDisabled.report.violations.some((v) => v.kind === "baseline_findings_added"));

    const ratchetFile = path.join(repo, ".codeint/ratchet.json");
    const ratchetData = JSON.parse(fs.readFileSync(ratchetFile, "utf8"));
    ratchetData.source_sets.production.erosion.ceiling = 1;
    fs.writeFileSync(ratchetFile, JSON.stringify(ratchetData, null, 2));
    git(repo, ["add", "-A"]);
    git(repo, ["commit", "-m", "weaken ratchet"]);

    const weakened = await stateCheck("HEAD~1", {
      cwd: repo,
      binaryPath,
      headRef: "HEAD",
      renameThreshold: 50,
    });
    assert.equal(weakened.passed, false);
    assert.equal(weakened.exitCode, 1);
    assert.equal(weakened.report.passed, false);
    assert.equal(weakened.report.head.kind, "commit");
    assert.equal(weakened.report.head.ref, "HEAD");
    assert.ok(weakened.report.violations.some((v) => v.kind === "ratchet_ceiling_raised"));

    await assert.rejects(
      () => stateCheck("nonexistent-ref-for-state-check", { cwd: repo, binaryPath }),
      (err) => err instanceof CodeintError && err.exitCode === 2
    );
  });
});
