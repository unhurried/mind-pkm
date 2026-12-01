# Proposal

## Why

In the map's search panel, a newer page that mentions the keywords in its body can appear above the page the user is looking for by file name. With a long result list, that page can fall outside the displayed results.

## What Changes

- Show pages whose file names match every search keyword first in either sort order.
- Apply the selected order within the prioritized pages and within the remaining results, then apply the result limit.

## Capabilities

### New Capabilities

### Modified Capabilities

- `document-search` gives pages with all keywords in their file names priority in the result list.

## Impact

The map search ranking and its regression coverage change. Existing search indexes can be reused.
