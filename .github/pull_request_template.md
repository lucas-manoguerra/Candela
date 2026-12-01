## Summary

Describe what this PR changes and why.

## Motivation and context

Link related issues or design discussions.

## Changes

- Describe the change and affected behavior.
## Validation

- [ ] cargo fmt --all -- --check
- [ ] cargo deny check
- [ ] cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
- [ ] cargo test --workspace --all-features --locked
- [ ] Documentation updated where needed
- [ ] Public API changes are documented

## Compatibility

- [ ] No public API change
- [ ] Backward-compatible public API change
- [ ] Breaking change (explain and link prior discussion)

## Checklist

- [ ] Tests cover the behavior change
- [ ] No unrelated changes are included
- [ ] Known limitations and follow-up work are documented

## Review context

- [ ] The linked issue's acceptance criteria are met.
- [ ] The diff is focused; unrelated changes are split into separate PRs.
- [ ] Relevant callers, state transitions, and compatibility impact are considered.
- [ ] Edge cases and regression tests are included.
- [ ] Public API and architecture documentation are updated where needed.
- [ ] Known limitations and residual risks are stated.

## Reviewer notes

- **Behavioral contract / invariants affected:**
- **Important edge cases reviewed:**
- **Parity reference and version (if applicable):**
- **Known risks / follow-up issues:**

Reviewers should follow [the Candela code review policy](../docs/development/code-review.md). AI-assisted reviews should use the [ChatGPT review prompt](../docs/development/chatgpt-code-review-prompt.md) and record the exact head SHA.
