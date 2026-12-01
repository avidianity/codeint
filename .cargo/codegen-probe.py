import os
from pathlib import Path
import re
import shlex
from statistics import median
import subprocess
import tempfile
import time


def cargo(*args, **options):
    return subprocess.run(["cargo", *args], check=True, **options)


def clean_workspace():
    cargo("clean", "--locked", "--workspace")
    cargo("build", "--locked", "--package", "xtask")


def compiler_settings(log):
    counts = {}
    for line in log.splitlines():
        if "Running `" not in line or " --test " not in line:
            continue
        package = re.search(r" CARGO_PKG_NAME=(codeint|codeint-report) ", line)
        if not package:
            continue
        command = shlex.split(line.split("Running `", 1)[1].rstrip("`"))
        options = [value for flag, value in zip(command, command[1:]) if flag == "-C"]
        options.extend(arg[2:] for arg in command if arg.startswith("-C") and len(arg) > 2)
        incremental = any(opt.startswith("incremental=") for opt in options)
        explicit = [opt.split("=", 1)[1] for opt in options if opt.startswith("codegen-units=")]
        count = int(explicit[-1]) if explicit else (256 if incremental else 16)
        counts.setdefault(package[1], set()).add(count)
        print(f"compiler {package[1]}: incremental={incremental} units={count} explicit={bool(explicit)}")
    if set(counts) != {"codeint", "codeint-report"} or len(set.union(*counts.values())) != 1:
        raise ValueError(f"Expected one common current count for both packages: {counts}")
    return next(iter(counts["codeint"]))


def build_duration(log):
    times = re.findall(r"Finished `test` profile .*? in ([\d.]+)s", log)
    if not times:
        raise ValueError("Missing Cargo test-build duration")
    return float(times[0])


def run():
    cargo("test", "--locked", "--workspace", "--no-run")
    clean_workspace()
    with tempfile.TemporaryFile(mode="w+") as output:
        cargo("test", "--locked", "--workspace", "--no-run", "-vv", stdout=output, stderr=output)
        output.seek(0)
        build_log = output.read()
    current = compiler_settings(build_log)
    calibration = build_duration(build_log)
    print(f"Workspace test-build calibration: {calibration:.2f}s", flush=True)
    if calibration < 39:
        print("Below slow-class build time; no settings compared.")
        return

    counts = {"current": current, "lower": current // 2, "higher": current * 2}
    runs = {setting: [] for setting in counts}
    manifest = Path("Cargo.toml")
    original = manifest.read_bytes()
    try:
        for setting in ("current", "lower", "higher", "lower", "higher", "current",
                        "higher", "current", "lower"):
            overrides = "".join(
                f"\n[profile.test.package.{name}]\ncodegen-units = {counts[setting]}\n"
                for name in ("codeint", "codeint-report")
            )
            manifest.write_bytes(original + (b"" if setting == "current" else overrides.encode()))
            clean_workspace()
            started = time.monotonic()
            result = cargo("xtask", "affected-tests", "--base", os.environ["BASE"],
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            elapsed = time.monotonic() - started
            successes = re.findall(r"(\d+) tests run: (\d+) passed, (\d+) skipped", result.stdout)
            if successes != [("1961", "1961", "0")]:
                raise ValueError(f"Unexpected full-workspace results: {successes}")
            runs[setting].append(elapsed)
            print(f"codegen {setting} units={counts[setting]} wall={elapsed:.3f} "
                  f"build={build_duration(result.stdout):.2f} passed=1961 skipped=0", flush=True)
    finally:
        manifest.write_bytes(original)
    for setting, times in runs.items():
        print(f"codegen median {setting} units={counts[setting]} wall={median(times):.3f}", flush=True)
    timings = [arg for elapsed in runs["current"] for arg in ("--seconds", str(elapsed))]
    cargo("xtask", "feedback-budget", "--loop", "relevant", *timings,
          "--github-output", os.environ["GITHUB_OUTPUT"])
    (Path(os.environ["RUNNER_TEMP"]) / "codegen.complete").touch()


if __name__ == "__main__":
    run()
