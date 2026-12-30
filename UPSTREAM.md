# Local branch: what it carries

`local` = herdrdev/herdr-app v0.1.21 + the changes below. Builds use its `v<base>-local<NN>` tags.

| Branch / commit | What | Upstream PR status |
|---|---|---|
| `herdr/abort-controller` | AbortController and AbortSignal globals for mods. | not submitted |
| `feature/oslog` | Optional macOS unified logging (`oslog` cargo feature). | not submitted |
| `5f1ef7f`, `8b3ef3a` | macOS control for the core's launchd domain. | not submitted |
| `feat/macports-core-discovery` | Find a MacPorts-installed herdr-core. MacPorts-only. | n/a |
| `topic/replace-missing-space-folder` | Replace a missing space folder. | not submitted |
| `topic/zig-017` | Build with Zig 0.17, Ghostty at its Zig 0.17 merge. Drop when a release supports Zig 0.17. | not submitted |
| `topic/space-groups` | Fold, hide and filter the sidebar's Spaces and Agents lists; SpaceGroups (one identity for spaces on different machines). App-core part not yet put to upstream's maintainer. | not submitted; soaking here first |
