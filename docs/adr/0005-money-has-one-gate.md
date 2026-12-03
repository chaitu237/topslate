# ADR 0005: Money has one gate

- **Status:** Accepted; built.
- **Sources:** D-035, D-112, D-113, D-114, D-016, D-038

## Context

A paid product must not lose paid work or surprise anyone with a bill. Measured: three real runs of the sample script billed exactly the estimate, `$0.7808`.

## Decision

Every paid or slow action is a durable job. The estimate is shown first, never lower than the spend (fractions round up; announced price rises are used); a project cap and a day cap hold whatever is approved; a finished identical job is reused for free; a run that stops at a cap has spent nothing yet. An agent cannot approve more than the server's `--max-approve`, cannot change a cap, and has no tool that reads the key.

## Consequences

Known gap (D-112): a call that completes in the instant before a crash could be paid for twice. Nothing is paid for a model that is not in the provider's list, because the list is checked first (task C4).
