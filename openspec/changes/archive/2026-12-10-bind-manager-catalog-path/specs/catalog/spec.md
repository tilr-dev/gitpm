## ADDED Requirements

### Requirement: Relative manager catalog paths are fixed at open
**ID**: relative-manager-catalog-paths-are-fixed-at-open

`Manager::open_with` SHALL resolve a relative local `Options.catalog` folder or JSON file against the process working directory when the manager opens. Subsequent operations on that manager SHALL use the resolved location.

#### Scenario: Host changes working directory after opening a manager
- **WHEN** a host opens a manager with a relative local catalog location and then changes the process working directory
- **THEN** browsing and installing from the configured catalog still use the catalog resolved at open
