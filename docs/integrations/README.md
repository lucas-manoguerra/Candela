# Integrating Candela

Candela is a renderer-neutral chart core. Applications add a renderer adapter appropriate to their UI and graphics stack.

## Git dependency during pre-1.0 development

Until the crate is published to crates.io, a host application can depend on the public Git repository:

~~~toml
[dependencies]
candela-chart = { git = "https://github.com/lucas-manoguerra/Candela", branch = "main" }
~~~

Cargo.lock records the resolved Git revision. Commit the lockfile for reproducible application builds.

For a deployment that must remain pinned to a specific reviewed revision, use a full Git commit:

~~~toml
[dependencies]
candela-chart = { git = "https://github.com/lucas-manoguerra/Candela", rev = "FULL_COMMIT_SHA" }
~~~

Replace the placeholder with a real commit hash; do not copy an unreviewed branch head into a production release.

## Local development

When Candela and a host application are checked out as sibling directories, a local path dependency can be used temporarily:

~~~toml
[dependencies]
candela-chart = { path = "../Candela" }
~~~

Do not commit machine-specific absolute paths. Before opening an application PR, restore the Git dependency or use a documented workspace-level patch that is valid in CI.

## Renderer boundary

The host application owns the renderer and platform integration. Candela owns chart data, scales, transforms, interaction semantics, hit-test contracts, and renderer-neutral scene geometry.

See the [renderer contract](../architecture/renderer-contract.md) before implementing an adapter.