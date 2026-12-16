# 0.8 development qualification

**Historical baseline.** These results and design notes refer to the revisions discussed below. For current behavior and test evidence see [architecture](ARCHITECTURE.md) and [0.9 qualification](QUALIFICATION_0.9.md).

## Starting revision (not candidate results)

`b4991fbfb4603da05b7733652300cd0f1e0be3b3` is the merge of PR #12 into main. The source tree matches `f5b507f`, but these are independent post-merge push jobs. The earlier failures and final **pre-merge** installed and performance measurements are in [the 0.5 ledger](QUALIFICATION_0.5.md). No 0.5 timing, screenshot or test outcome counts as a 0.8 result.

| Post-merge job | Outcome |
|---|---|
| [Rust](https://github.com/Hemansh2633B/Auorora/actions/runs/49667411962/job/152982091760) | PASS |
| [Native build, tests, no-seat diagnostics](https://github.com/Hemansh2633B/Auorora/actions/runs/49667411919/job/152982091935) | PASS |
| [Portal](https://github.com/Hemansh2633B/Auorora/actions/runs/49667411849/job/152982091834), [document grant](https://github.com/Hemansh2633B/Auorora/actions/runs/49667411849/job/152982092502) | PASS |
| [RPM](https://github.com/Hemansh2633B/Auorora/actions/runs/49667411877/job/152982092016), [installed](https://github.com/Hemansh2633B/Auorora/actions/runs/49667411877/job/152987713514), [upgrade from 0.4](https://github.com/Hemansh2633B/Auorora/actions/runs/49667411877/job/152987713594) | PASS |
| [Short](https://github.com/Hemansh2633B/Auorora/actions/runs/49667411942/job/152982093207), [matched 1800s](https://github.com/Hemansh2633B/Auorora/actions/runs/49667411942/job/152982093699), [GTK 1800s](https://github.com/Hemansh2633B/Auorora/actions/runs/49667411942/job/152982093868) | PASS |

## Candidate boundaries

The card owner is experimental. Release requires independent evidence for the exact head and installed RPM set. `0.8.0-dev.1` is not an RC. With no seat, physical connector, VT or input device here, the following are **NOT RUN**: physical KMS commit/rollback, multi-monitor pixels and timing, input turnover, VT and suspend/resume. Manual Orca: **NOT RUN**. Do not convert a kernel event, nested image, accessibility-tree assertion, or a hardware inventory report to an operator PASS.

The implementation passed the hosted [native build/Clippy/tests at `952d9b1`](https://github.com/Hemansh2633B/Auorora/actions/runs/49673878073/job/153004951667) and the [suspend-policy and native editor tests at `f7eb114`](https://github.com/Hemansh2633B/Auorora/actions/runs/49674197445/job/153006111396). These intermediate checks are not a release sign-off. Final-head CI and artifact links belong on [draft PR #13](https://github.com/Hemansh2633B/Auorora/pull/13) so updating the evidence need not cause a rebuild of a different revision.
