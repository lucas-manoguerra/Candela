# Benchmarking policy

Criterion benchmarks are maintained to measure chart operations under representative workloads.

Do not use benchmark results to justify optimizing behavior that is not yet correct or at parity with the declared reference scope. Before comparing results, record the Rust toolchain, target, CPU, workload shape, and benchmark configuration.

CI should initially compile benchmark targets without enforcing narrow timing thresholds. Stable baselines and regression budgets can be introduced after variance is characterized.