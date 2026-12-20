"""Controlled Cargo freshness regression, run on the same engine as the suite."""

import asyncio
import dataclasses
import json
import uuid

from dagger import dag

# A vendored crate stands in for an external dependency without network access.
ZERO = "0" * 64
LOCK = f'''version = 4
[[package]]
name = "gitpm-cli"
version = "0.1.0"
dependencies = ["regdep"]
[[package]]
name = "gitpm"
version = "0.1.0"
dependencies = ["regdep"]
[[package]]
name = "regdep"
version = "0.1.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "{ZERO}"
'''


async def check(runner):
    # Equal-sized sources and old, identical mtimes deliberately defeat Cargo's
    # mtime-based freshness check when two snapshots share a target directory.
    # The sources are fixed, so the run reuses two target volumes; the nonce only
    # forces each exec, and GITPMT_RESEED restarts a volume from the dependency layer.
    nonce = uuid.uuid4().hex
    dep = '[dependencies]\nregdep = "0.1"\n'
    common = (dag.directory()
              .with_new_file("Cargo.toml", '[workspace]\nmembers = ["crates/*"]\nresolver = "2"\n')
              .with_new_file("Cargo.lock", LOCK)
              .with_new_file(".cargo/config.toml", '[source.crates-io]\nreplace-with = "vendored"\n'
                             '[source.vendored]\ndirectory = "vendor"\n')
              .with_new_file("vendor/regdep/Cargo.toml", '[package]\nname = "regdep"\nversion = "0.1.0"\nedition = "2021"\n')
              .with_new_file("vendor/regdep/src/lib.rs", 'pub fn marker(m: &str) -> &str { m }\n')
              .with_new_file("vendor/regdep/.cargo-checksum.json", '{"files":{},"package":"%s"}' % ZERO)
              .with_new_file("crates/cli/Cargo.toml", '[package]\nname = "gitpm-cli"\nversion = "0.1.0"\nedition = "2021"\n'
                             '[[bin]]\nname = "gitpm"\npath = "src/main.rs"\n' + dep)
              .with_new_file("crates/api/Cargo.toml", '[package]\nname = "gitpm"\nversion = "0.1.0"\nedition = "2021"\n' + dep)
              .with_new_file("crates/api/src/lib.rs", "\n"))

    def source(marker):
        code = f'fn main() {{ println!("{{}}", regdep::marker("{marker}")); }}\n#[test] fn source_{marker}() {{}}\n'
        return (common.with_new_file("crates/cli/src/main.rs", code)
                .with_new_file("crates/api/examples/api-parity.rs", code))

    async def build(marker, phase, reseed=False):
        # Spec edits must not invalidate the build source namespace.
        tree = source(marker).with_new_file("openspec/specs/probe/spec.md", phase)
        own = dataclasses.replace(runner, source=tree)
        ctr = (await own._rust("gitpm-itests-cache-regression", ["gitpmt-build"]))
        if reseed:
            ctr = ctr.with_env_variable("GITPMT_RESEED", "1")
        ctr = (ctr.with_env_variable("REGRESSION_RUN", f"{nonce}-{phase}")
               .with_exec(["sh", "-ec", "find /src/gitpm -type f -exec touch -d @1 {} +"])
               .with_exec(["gitpmt-cargo", "gitpmt-build"]))
        layer = await ctr.with_exec(["ls", "/deps-target/debug/.fingerprint"]).stdout()
        assert all(f.startswith("regdep-") for f in layer.split()), f"{phase}: workspace outputs in the dependency layer: {layer}"
        log = await ctr.stderr()
        assert "Compiling regdep" not in log, f"{phase}: dependency compiled again instead of reused: {log}"
        out = ctr.directory("/out")
        runtime = runner.runtime().with_directory("/out", out)
        for binary in ("gitpm", "gitpm-api"):
            got = (await runtime.with_exec(["/out/bin/" + binary]).stdout()).strip()
            assert got == marker, f"{phase}: {binary}: expected {marker}, got {got}"
        suites = json.loads(await out.file("manifest.json").contents())
        cli = next(s for s in suites if s["suite"] == "cli/bin")
        assert cli["tests"] == ["source_" + marker], f"{phase}: stale test executable: {cli}"
        await runtime.with_exec([cli["exe"]]).sync()
        return log

    await build("a", "seed", reseed=True)
    await build("b", "replace", reseed=True)
    await asyncio.gather(build("a", "parallel"), build("b", "parallel"))
    # A new exec (not a Dagger layer hit) on the warm volume of the same snapshot.
    log = await build("b", "reuse")
    assert "Compiling " not in log, f"unchanged sources did not reuse compilation: {log}"
    return "source-owned CLI, API and Rust tests: sequential, parallel, warm cache, shared dependencies OK"
