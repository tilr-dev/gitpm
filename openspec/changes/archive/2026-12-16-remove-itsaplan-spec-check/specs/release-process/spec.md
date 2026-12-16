## REMOVED Requirements

### Requirement: Specification change authorization on main
**ID**: release-process-specification-change-authorization-on-main
**Reason**: The task tracker enforces specification permissions without the itsaplan workflow.
**Migration**: Request permission on the task when changing existing requirements.

### Requirement: Specification merge readiness diagnostics on main
**ID**: release-process-specification-merge-readiness-diagnostics-on-main
**Reason**: The retired checker no longer needs to fetch a candidate merge.
**Migration**: Use GitHub's pull request merge status to check for conflicts.

### Requirement: Specification authorization respects requirement boundaries
**ID**: release-process-specification-authorization-respects-requirement-boundaries
**Reason**: The repository no longer supplies the shared authorization checker.
**Migration**: Use the task tracker's specification checks.
