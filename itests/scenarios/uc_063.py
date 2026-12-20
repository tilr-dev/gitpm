"""UC-063: CLI usage errors, help and output modes (P1).

gitpm usage errors: non-zero exit, a message on stderr naming the problem, and no change to
the fixture (workspace with an installed package, catalog, author repositories — the
whole /fx tree incl. Git internals). Also flag order, `info` truncation at 40 entries,
`check` colouring on a TTY vs a pipe, NO_COLOR and TERM=dumb, and help coverage.
`disable --force` is valid (owner decision) and is not tested as an error here.
"""

import json
import uuid

from gitpmtest import T, case

ID = "3dce1568-569c-5b53-9321-37185e751947"
REPO = "/fx/repos/3dce1568-569c-5b53-9321-37185e751947"
OPT = "cli/option-validation"
# Every leaf command and its expected usage after the command name.
COMMANDS = {
    "install": "<SOURCE> [ID]",
    "install-catalog": "<ID>",
    "link": "<LOCAL_PACKAGE_PATH>",
    "download": "<SOURCE> [ID]",
    "download-catalog": "<ID>",
    "list": "",
    "check": "",
    "update": "<ID>",
    "rollback": "<ID>",
    "enable": "<ID>",
    "disable": "<ID>",
    "forget": "<ID>",
    "restore": "<ID>",
    "uninstall": "<ID>",
    "fork": "<ID> [ID...] --into <DIR>",
    "packages": "<DIR>",
    "dependency add": "<PACKAGE> <DEPENDENCY> <REQUIREMENT>",
    "dependency update": "<PACKAGE> <OLD> <NEW> <REQUIREMENT>",
    "dependency remove": "<PACKAGE> <DEPENDENCY>",
    "replace": "<ORIGINAL> --with <PROVIDER>",
    "replace-check": "<ORIGINAL> --with <PROVIDER>",
    "replace-resolve": "<ORIGINAL> --with <PROVIDER>",
    "sync-dist": "",
    "init": "<NAME> --into <DIR>",
    "commit": "<REPO> <VERSION>",
    "remote": "<REPO> <URL>",
    "auth": "check <GIT_URL>",
    "catalog show": "",
    "catalog links": "",
    "catalog update": "",
    "catalog register": "<SOURCE> --ref <REF>",
}
ESC = "\x1b["


def listed(command: str, text: str) -> bool:
    """A usage line starts with COMMAND, or names it after `|` (`enable ID | disable ID`)."""
    return any(line.split()[:len(command.split())] == command.split() or f"| {command} " in line for line in text.splitlines())


def usage_case(name: str, doc: str, argv, needle: str, spec: str):
    def fn(t: T):
        before = t.snap(t.root, git=True)
        r = t.gitpm(*argv)
        t.ok(r.code != 0, f"refused (exit {r.code})")
        t.has(r.err, needle)
        t.eq(r.out, "", "stdout")
        t.same(before, "fixture (workspace, catalog, repositories)")
    fn.__name__, fn.__doc__, fn.__module__ = name, doc, __name__
    case(fixture="g1_ws_catalog", spec=[spec])(fn)


for _name, _doc, _argv, _needle, _spec in [
    # 1. flags on the wrong command
    ("ref_with_fork", "1. --ref with fork", ["fork", ID, "--into", "/fx/forked", "--ref", f"v0.1.0"],
     "--ref is not valid for fork", f"{OPT}#misplaced-flag"),
    ("version_with_install", "1. --version with install", ["install", REPO, "--version", "0.1.0"],
     "--version is not valid for install", f"{OPT}#misplaced-flag"),
    ("sources_with_check", "1. --sources with check", ["check", "--sources", "/fx/sources.txt"],
     "--sources requires catalog update", f"{OPT}#misplaced-flag"),
    ("dry_run_with_catalog_update", "1. --dry-run with catalog-update", ["catalog-update", "--dry-run"],
     "--dry-run requires update all or sync-dist", f"{OPT}#misplaced-flag"),
    ("force_with_update", "1. --force with update", ["update", ID, "--force"],
     "--force is only valid with uninstall/disable/enable/install/install-catalog/forget", f"{OPT}#misplaced-flag"),
    ("force_with_list", "1. --force with list", ["list", "--force"],
     "--force is only valid with uninstall/disable/enable/install/install-catalog/forget", f"{OPT}#misplaced-flag"),
    ("with_without_replace", "1. --with outside replace", ["update", ID, "--with", "95d14dc8-6dfc-5022-9fd1-7146ee6aee58"],
     "--with requires replace/replace-check/replace-resolve", f"{OPT}#misplaced-flag"),
    ("multi_with_install", "1. --multi outside init", ["install", REPO, "--multi"],
     "--multi/--no-release require init", f"{OPT}#misplaced-flag"),
    ("package_with_init", "1. --package with init", ["init", "6d082077-2279-5cc6-b47f-b78cd35cec24", "--into", "/fx/x", "--package", "6d082077-2279-5cc6-b47f-b78cd35cec24"],
     "--package requires install/download/commit/catalog register", f"{OPT}#misplaced-flag"),
    # 2. repeated / missing / unknown
    ("repeated_ref", "2. --ref a --ref b", ["update", ID, "--ref", "a", "--ref", "b"], "--ref given more than once", OPT),
    ("repeated_force", "2. --force twice", ["uninstall", ID, "--force", "--force"], "--force given more than once", OPT),
    ("missing_ref_value", "2. --ref at the end", ["update", ID, "--ref"], "--ref requires a value", OPT),
    ("unknown_flag", "2. an unknown flag", ["list", "--bogus"], "unknown option: --bogus; use --help", OPT),
    ("namespace_flag_is_unknown", "2. --namespace (removed in 0.4) is an unknown option",
     ["install", REPO, "--namespace", "dan"], "unknown option: --namespace; use --help", OPT),
    ("unknown_command", "2. an unknown command", ["upgrade", ID], "unknown command: upgrade; use --help",
     "cli/command-set#removed-command"),
    ("removed_namespace_command", "2. the removed namespace command", ["namespace", "dan"],
     "unknown command: namespace; use --help", "cli/command-set#removed-command"),
    ("removed_sync_command", "2. the removed sync command", ["sync", "--dry-run"],
     "unknown command: sync; use --help", "cli/command-set#removed-command"),
    ("unknown_auth_subcommand", "2. an unknown auth subcommand", ["auth", "login", REPO],
     "use: gitpm auth check GIT_URL", "cli/command-set"),
    # 5. --ref, --dev and --release exclude each other as usage errors; --channel is gone (uc_012).
    ("replace_needs_one_mode", "3. replace without --with", ["replace", ID], "replace needs --with PROVIDER", OPT),
    ("fork_removed_ns", "3. fork with removed --ns", ["fork", ID, "--ns", "mine"], "unknown option: --ns; use --help", OPT),
]:
    usage_case(_name, _doc, _argv, _needle, _spec)


@case(fixture="g1_ws_catalog", spec=[OPT])
def wrong_argument_count(t: T):
    """3. Every command with too few (where required) and too many positional arguments."""
    before = t.snap(t.root, git=True)
    failures = []
    for command, usage in COMMANDS.items():
        required = usage.partition(" --")[0].partition(" [")[0].split()
        mode = ["--with", "661cc659-e3a3-507d-a04b-14fc4ecd8037"] if "--with" in usage else []
        attempts = list(range(len(required)))
        if "[ID...]" not in usage:
            attempts.append(len(required) + (2 if "[ID]" in usage else 1))
        for n in attempts:
            args = [f"arg{i}" for i in range(n)]
            if command == "auth" and args:
                args[0] = "check"
            r = t.gitpm(*command.split(), *args, *mode)
            if n < len(required):
                problem = f"missing required argument '{required[n]}'"
            else:
                problem = f"unexpected argument '{args[-1]}' found"
            synopsis = f"gitpm {command} {usage}".rstrip()
            expected = f"error: {problem}\n\nUsage: {synopsis}\n\nFor more information, try '--help'.\n"
            if r.code != 1 or r.out or r.err != expected:
                failures.append(f"gitpm {command} {args}: exit {r.code}, stdout {r.out!r}, "
                                f"stderr {r.err!r}, expected {expected!r}")
    t.same(before, "fixture")
    t.eq(failures, [], "argument-count failures")


@case(fixture="hello", spec=[OPT, "install-uninstall/uninstall-is-planned-and-confirmed", "cli/option-validation#flag-position"])
def uninstall_flag_order_is_irrelevant(t: T):
    """4. `uninstall ID --force` and `uninstall --force ID` both remove a dirty clone the same way."""
    results = []
    for argv in (["uninstall", ID, "--force"], ["uninstall", "--force", ID]):
        t.gitpm_ok("install", t.repo(ID))
        (t.worktree(ID) / "dist/index.js").write_text("local edit\n")
        r = t.gitpm(*argv)
        t.eq(r.code, 0, f"exit of gitpm {' '.join(argv)}")
        t.not_installed(ID)
        results.append((r.code, r.out, r.err))
    t.eq(results[0], results[1], "same outcome for both orders")


def v2_catalog(t: T, name: str, n: int):
    """A catalog tree packages/dan/pNN with n package folders: n + 2 overview entries."""
    root = t.root / name
    ns = root / "packages/dan"
    ns.mkdir(parents=True)
    (root / "catalog.json").write_text(json.dumps({"schema": 1, "directories": {"packages": "packages/"}}))
    (root / "packages/catalog.json").write_text(json.dumps({"schema": 1, "directories": {"dan": "dan/"}}))
    dirs = {}
    for i in range(n):
        name = f"p{i:02}"
        dirs[name] = f"{name}/"
        (ns / name).mkdir()
        (ns / name / "plugin.json").write_text(json.dumps(
            {"schema": 1, "id": str(uuid.UUID(int=i + 1)), "source": f"https://example.invalid/{name}.git", "versions": {}}))
    (ns / "catalog.json").write_text(json.dumps({"schema": 1, "directories": dirs}))
    return root


@case(spec=["catalog/bounded-overview"])
def info_below_the_limit_has_no_hint(t: T):
    """6. A catalog with 39 entries (2 directories, 37 packages) lists all, without the hint."""
    out = t.gitpm_ok("--catalog", v2_catalog(t, "v2-39", 37), "info").out
    t.has(out, str(uuid.UUID(int=1)), str(uuid.UUID(int=37)))
    t.lacks(out, "Overview limit")


@case(spec=["catalog/bounded-overview"])
def info_at_the_limit_shows_hint(t: T):
    """6. 40 entries (38 packages) reach the limit: all 40 shown plus the truncation hint."""
    out = t.gitpm_ok("--catalog", v2_catalog(t, "v2-40", 38), "info").out
    t.has(out, str(uuid.UUID(int=1)), str(uuid.UUID(int=38)), "Overview limit: 40 entries", "gitpm --catalog <branch location> catalog show")


@case(spec=["catalog/bounded-overview"])
def info_v2_more_than_40_entries(t: T):
    """6. A catalog tree with 45 package folders is truncated with the hint."""
    out = t.gitpm_ok("--catalog", v2_catalog(t, "v2", 45), "info").out
    t.has(out, str(uuid.UUID(int=1)), "Overview limit: 40 entries")
    t.lacks(out, str(uuid.UUID(int=45)))


def tty(t: T, cmd: str, env: dict):
    return t.run("script", "-qec", cmd, "/dev/null", env=env, input="")


@case(fixture="g1_ws_catalog", spec=["catalog/check-compares-installed-packages-with-their-catalog-or-origin"])
def check_pipe_has_no_colour(t: T):
    """7. check into a pipe: no ANSI codes, update listed, exit 0."""
    r = t.gitpm("check", env={"TERM": "xterm-256color"})
    t.eq(r.code, 0, "exit with an update available")
    t.has(r.out, "update available", "Available updates:")
    t.lacks(r.out + r.err, ESC)


@case(fixture="g1_ws_catalog", spec=["catalog/check-compares-installed-packages-with-their-catalog-or-origin"])
def check_tty_is_coloured(t: T):
    """7. check on a TTY: the update is green; exit 0 and stable across runs."""
    codes = []
    for _ in range(2):
        r = tty(t, "gitpm check", {"TERM": "xterm-256color"})
        codes.append(r.code)
        t.has(r.out, "update available", f"{ESC}32m")
    t.eq(codes, [0, 0], "exit codes with an update available")


@case(fixture="g1_ws_catalog", spec=["catalog/check-compares-installed-packages-with-their-catalog-or-origin"])
def check_tty_no_color(t: T):
    """7. NO_COLOR=1 on a TTY: no ANSI codes."""
    r = tty(t, "gitpm check", {"TERM": "xterm-256color", "NO_COLOR": "1"})
    t.eq(r.code, 0, "exit")
    t.has(r.out, "update available")
    t.lacks(r.out, ESC)


@case(fixture="g1_ws_catalog", spec=["catalog/check-compares-installed-packages-with-their-catalog-or-origin"])
def check_tty_term_dumb(t: T):
    """7. TERM=dumb on a TTY: no ANSI codes."""
    r = tty(t, "gitpm check", {"TERM": "dumb"})
    t.eq(r.code, 0, "exit")
    t.has(r.out, "update available")
    t.lacks(r.out, ESC)


@case(fixture="g1_ws_catalog", spec=["catalog/check-compares-installed-packages-with-their-catalog-or-origin", "catalog/check-compares-installed-packages-with-their-catalog-or-origin#exit-status"])
def check_exit_code_without_updates(t: T):
    """7. The exit code is 0 with and without updates (README: updates do not change it)."""
    t.eq(t.gitpm("check").code, 0, "with an update")
    t.gitpm_ok("update", ID, "--ref", f"v0.2.0")
    r = t.gitpm("check")
    t.eq(r.code, 0, "without updates")
    t.has(r.out, "Updates: 0.")


@case(spec=["cli/help", "cli/command-set#every-command-documented"])
def help_lists_every_command(t: T):
    """8. --help, -h, help and no arguments print one text listing every command."""
    texts = [t.gitpm_ok(*argv).out for argv in (["--help"], ["-h"], ["help"], [])]
    t.eq(len(set(texts)), 1, "distinct help texts")
    for command in COMMANDS:
        t.ok(listed(command, texts[0]), f"help lists {command}")


@case(spec=["cli/help#command-help"])
def command_help_prints_only_that_command(t: T):
    """8. COMMAND --help and -h print only that command's usage block, exit 0."""
    full = t.gitpm_ok("--help").out
    for command in COMMANDS:
        texts = [t.gitpm_ok(*command.split(), flag).out for flag in ("--help", "-h")]
        t.eq(texts[0], texts[1], f"{command} --help == -h")
        t.ok(texts[0].strip() and len(texts[0]) < len(full), f"{command} help is a part of the full help")
        t.ok(listed(command, texts[0]), f"{command} help names {command}")
