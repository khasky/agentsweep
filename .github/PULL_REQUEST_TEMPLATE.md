<!-- Thanks for contributing to agentsweep! -->

## What does this PR do

<!-- A short summary of the change and why it's needed. Link any related issue
     with "Closes #123". -->

## Type of change

- [ ] Bug fix
- [ ] New cleanup rule / improvement
- [ ] Docs / chore

## Checklist

<!-- The PR title is what reaches `main` on a squash merge, so it must follow
     the commit convention — see CONTRIBUTING.md. -->

- [ ] PR title follows Conventional Commits (`fix(codex): …`)
- [ ] `cargo clippy --all-targets -- -D warnings` is clean
- [ ] `cargo test --all-targets` passes
- [ ] A new or changed rule is covered by a test that runs it on a temporary home folder
- [ ] A new rule only ever deletes inside the home folder, and anything a person may still want is marked `Risk::Review`
- [ ] No secret, token, or private path committed
