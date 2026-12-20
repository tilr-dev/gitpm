## Why

Running `gitpm install a b c` reported that the command expected one argument.
The count check displayed the minimum even though `install` accepts a source
and an optional ID. It gave no indication which argument to remove.

## What Changes

- Name the first extra value or missing positional argument for each command.
- Print the command signature and a short help hint, preserving exit status 1.

## Capabilities

### Modified Capabilities

- `cli` covers the new argument diagnostics and their lowercase error prefix.

## Impact

The CLI, its README, lifecycle tests and Dagger scenarios share the new format.

## Out of scope

- Changes to accepted arguments, other usage errors or full help.
- Library, FFI and host-specific changes.
