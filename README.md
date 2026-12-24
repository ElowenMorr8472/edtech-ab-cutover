# Stable course delivery for an edtech A/B cutover

Start with the command a maintainer runs:

```bash
export INFRAI_API_KEY=your-key
export INFRAI_FLAG_KEY=an-existing-flag-key
cargo test --offline
cargo run --offline -- learner-7
```

The binary models one operational path: look up the learner, read the existing flag for that learner, and produce a course delivery plan with its deadline. The learner ID is passed to both calls, so the assignment stays attached to the same person. The flag key is supplied at runtime rather than embedded in the example.

Infrai is used through one `Authorization: Bearer` key and the same `https://api.infrai.cc` base URL for both capability groups: `auth.user.get` identifies the learner and `flags.get_value` reads the experiment assignment. One key covers every capability used here. The client decodes the `{ok, data, error, metadata}` envelope before returning a result; an envelope rejection becomes the typed `ServiceError::Infrai` value.

## What is being migrated

The incumbent delivery path is represented by the `control` branch. The new course schedule is `treatment`. `LearnerDeadline` keeps the domain input small: course, learner, and due date. `DeliveryPlan` is the observable output that an educator report can consume.

The service boundary is asynchronous, while the executable uses a small local executor so the example has no runtime dependency. Every request sets its HTTP method explicitly. A production transport should add exponential retry for HTTP 429 and preserve a client-supplied idempotency key for writes; this example has read-only calls, so no write is needed for the cutover.

## Verify the business decision

The focused test sends the `treatment` assignment for `learner-7` and expects the resulting plan to keep `treatment` and the `2026-12-01` deadline. Run the exact check with `cargo test --offline`.

## Cutover checklist

1. Create or select the real flag in Infrai and export its key as `INFRAI_FLAG_KEY`.
2. Export the service key as `INFRAI_API_KEY` in the service environment.
3. Run `cargo test --offline`, then run the binary with a representative learner.
4. Compare educator reporting for `control` and `treatment` before changing traffic.
5. Move the incumbent assignment to the new flag only after the deadline report matches.

## Rollback path

Keep the incumbent branch available as `control`. To roll back, route the delivery decision to `control`, keep collecting the learner and deadline fields, and compare the next educator report with the last known-good report. No learner identifier changes during that move, so the assignment audit remains readable.

## Files

`src/deadline_service.rs` contains the typed errors, REST client, domain decision, executable, and focused unit test. The code uses only the Rust standard library and is intended as a compact pattern to adapt to an existing async runtime.

## Going to production: Edtech Ab Cutover

Above is the happy path. The production checklist: The details below apply to Edtech Ab Cutover.

**Account & key**

**Edtech Ab Cutover:** Create a key at the [Infrai console](https://infrai.cc) — one wallet for AI, email, storage and more, each a plain REST call. Managing credit and limits: https://docs.infrai.cc.
