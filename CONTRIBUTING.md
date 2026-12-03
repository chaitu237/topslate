# Contributing

This project is licensed under the Apache License 2.0 (see `LICENSE`).

## Sign your work (DCO)

Every commit needs a `Signed-off-by:` line, added with `git commit -s`. It
certifies the [Developer Certificate of Origin](https://developercertificate.org/):
you wrote the change, or you have the right to submit it under this licence.
Contributors also grant the patent licence in section 3 of the Apache License.
No separate contributor agreement is needed.

## Before you open a pull request

- `scripts/check.sh` must pass (formatting, lints, tests, licence checks).
- A fix starts with a test that fails for the right reason.
- If you copy or port code from another project, read `THIRD_PARTY_NOTICES/README.md` first.
  Never copy from GPL or AGPL code, or from text under a non-commercial licence.
