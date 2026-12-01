# Examples

Examples demonstrate supported public workflows and should compile as part of normal workspace validation.

Run the model-to-scene example:

~~~bash
cargo run --example native_model_scene
~~~

Examples should:

- Use only public Candela APIs.
- Prefer complete, realistic workflows over isolated implementation details.
- Explain the host renderer boundary.
- Avoid application-specific dependencies.
- Be kept in sync with API changes.