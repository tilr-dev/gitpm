# Scope linked package release discovery

## Why

Looking up link availability during updates can contact unrelated sources or repeat managed release discovery.

## What Changes

- Scope availability discovery to the link being updated or to the linked records of a joint update.
- Return a workspace error if a linked package has no availability row.
