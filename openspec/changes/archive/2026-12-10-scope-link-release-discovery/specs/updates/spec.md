## ADDED Requirements

### Requirement: Updates scope link availability discovery
**ID**: updates-scope-link-availability-discovery

Updating a linked package SHALL discover availability only for the targeted link. Joint updates SHALL restrict link availability discovery to linked records. If an update cannot find an availability row for a link it is processing, it SHALL return a `workspace` error.

#### Scenario: An unrelated source is unreachable
- **WHEN** a single linked package is updated in a workspace with an unrelated package whose source is unreachable
- **THEN** the update reports the targeted link's availability without querying the unrelated source

#### Scenario: Joint update includes managed packages
- **WHEN** a joint update processes both managed and linked records
- **THEN** discovery for link availability does not repeat lookups for managed records
