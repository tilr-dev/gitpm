## MODIFIED Requirements

### Requirement: Option validation
**ID**: cli-option-validation
Before calling the library the CLI SHALL reject unknown, repeated, misplaced or conflicting options, invalid fixed-set values and wrong argument counts. For the latter it SHALL name the first extra or missing argument, show one usage line and suggest `--help`, without counts. Usage errors SHALL omit `Error kind`. Other usage errors end with `; use --help` where applicable. The library SHALL check domain combinations. Verified by `usage_errors_name_the_problem_and_create_nothing`.

#### Scenario: Extra argument after the optional install ID
- **WHEN** the user runs `gitpm install a b c`
- **THEN** stderr prints `error: unexpected argument 'c' found`, `Usage: gitpm install <SOURCE> [ID]` and `For more information, try '--help'.` on separate lines with one blank line between them
- **AND** the command exits with status 1 and creates nothing

#### Scenario: Missing required argument
- **WHEN** the user runs `gitpm install`
- **THEN** stderr prints `error: missing required argument '<SOURCE>'`, a blank line, `Usage: gitpm install <SOURCE> [ID]`, a blank line and `For more information, try '--help'.`
- **AND** the command exits with status 1 and creates nothing

#### Scenario: Ref, dev and release
- **WHEN** the user runs `gitpm install SOURCE --ref x --dev`, `gitpm update ID --dev --release`, or passes `--channel`
- **THEN** it fails with `--dev conflicts with --ref` (or `--release conflicts with --dev`), or `unknown option: --channel; use --help`, exit status 1, and creates nothing
- **AND** `--version` outside `install-catalog`/`download-catalog` is refused by the CLI as a misplaced option

#### Scenario: Misplaced flag
- **WHEN** the user runs `gitpm list --force`
- **THEN** it fails with `--force is only valid with uninstall/disable/enable/install/install-catalog/forget/replace`

#### Scenario: Flag position
- **WHEN** the user runs `gitpm uninstall ID --force` or `gitpm uninstall --force ID`
- **THEN** both behave the same: options may come before or after the positional arguments

#### Scenario: Removed fork options have no side effects
- **WHEN** `fork` receives `--ns NAMESPACE`, `--replace`, `--version V` or `--force`
- **THEN** it fails as a usage error before opening the workspace or creating the destination

#### Scenario: Fork from source options
- **WHEN** `fork ID --from SOURCE --into DIR --ref REF` is run
- **THEN** the options are accepted without opening a workspace; `--ref` without `--from` is refused before side effects
- **AND** `--from` outside `fork`, and `--dry-run` outside `update all`/`sync-dist`, are refused as misplaced options

### Requirement: Errors and exit codes
**ID**: cli-errors-and-exit-codes
Failures SHALL print `Error: MESSAGE` to stderr (`error:` for wrong argument counts). Library errors add `Error kind: KIND` (and one `  - item` line per lost item of `local_changes` outside update and rollback, or `has_dependents`) and, where a gitpm command helps, one `Hint: …` line naming it. Exit status SHALL be 1 on failure, 0 on success. Verified by `uninstall_without_tty_refuses_and_lists_lost_work_including_stash`, `update_all_local_work_prints_the_library_message_unchanged`.

#### Scenario: Unknown ID
- **WHEN** the user runs `gitpm update 918a06b8-4971-5358-8ae7-82d0218459ec`
- **THEN** stderr has `Error: package 918a06b8-4971-5358-8ae7-82d0218459ec is not installed` and `Error kind: not_installed`, and the exit status is 1

#### Scenario: Lost work in the update message
- **WHEN** `gitpm update all` is refused because the clone of `d135a7cf-1c63-549a-93cb-8f89656b2ced` holds an unpublished tag `local-only`
- **THEN** stderr has `Error: d135a7cf-1c63-549a-93cb-8f89656b2ced: unpublished local work blocks update all; unpublished tag: local-only` and `Error kind: local_changes`, with no `  - item` line

#### Scenario: Command hint
- **WHEN** the user installs `d135a7cf-1c63-549a-93cb-8f89656b2ced` again after forgetting it while its clone is retained
- **THEN** stderr has the neutral library message, `Error kind: already_installed` and a `Hint:` line naming `gitpm restore d135a7cf-1c63-549a-93cb-8f89656b2ced` and `gitpm uninstall d135a7cf-1c63-549a-93cb-8f89656b2ced`

#### Scenario: One refusal tells everything
- **WHEN** `gitpm uninstall lib` is refused because `app` depends on `lib` and the clone also has a modified file
- **THEN** stderr names `app`, lists the modified file as `  - …` and prints `Error kind: has_dependents`, from the one library error
