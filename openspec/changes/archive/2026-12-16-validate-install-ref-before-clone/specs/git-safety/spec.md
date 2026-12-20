## MODIFIED Requirements

### Requirement: No option injection
**ID**: git-safety-no-option-injection
Single source for option-like input: ID components starting with `-` SHALL be refused with `invalid_id` before any git call, and user refs starting with `-` with `invalid_argument` ("invalid git ref") before they reach git; user refs (install, update, register) SHALL be resolved with `rev-parse --verify --end-of-options`, and positional names (sources, tags, paths) SHALL be passed after `--`. Verified by `identity::valid_part_accepts_1_to_80_safe_ascii_characters`.

#### Scenario: Option-like install ref
- **WHEN** the user runs `install SOURCE --ref --upload-pack=x`
- **THEN** the library refuses the ref with `invalid_argument` before cloning the source or making any network request, and the workspace is unchanged
- **AND** this is covered by `install_rejects_option_like_ref_before_clone`

#### Scenario: Unknown install ref
- **WHEN** the user runs `install SOURCE --ref missing` and the origin has no tag or branch named `missing`
- **THEN** gitpm clones the source before reporting `invalid_argument` for the unknown ref

#### Scenario: Malicious source name
- **WHEN** a source or tag value is `--upload-pack=touch /tmp/x`
- **THEN** it is refused or passed after `--`, and no option is interpreted by git
