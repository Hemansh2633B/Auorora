# AI-assisted contribution policy

AI tools may be used as development aids on Aurora. They do not replace engineering judgment, testing, attribution or the responsibility of the person submitting a change.

This policy applies whenever AI-generated or AI-materially-modified code, tests, shell scripts, build configuration, packaging metadata or other executable project content is included in a contribution.

## Disclosure is required

Every pull request containing AI-generated or materially AI-modified code must disclose that use. Complete the **AI assistance** section of the pull request template and include:

- The tool or service used and the model name/version when known.
- The files or parts of the change that were generated or materially transformed.
- What the tool did: for example, initial implementation, refactoring, test generation, debugging or API migration.
- What the human contributor reviewed, changed and verified.
- The tests actually run and any known gaps.

If no AI-generated or materially AI-modified code is present, explicitly say **No AI-generated code** in the template. Minor spelling corrections or ordinary grammar suggestions in prose do not need a separate disclosure unless they materially change technical content.

Do not put a generic statement such as "AI was used" in place of the affected files and the review performed.

## You must understand the submitted code

The person submitting the contribution must be able to explain the entire submitted diff, including generated portions. At a minimum, they must understand:

- What each changed function, module, configuration entry and dependency does.
- How data flows through the change and what state it reads or modifies.
- Which processes, permissions, files, sockets, devices or system services it can access.
- How invalid input, missing providers, timeouts, cancellation and failure are handled.
- Which tests cover the behavior and which behaviors remain untested.
- Why the implementation fits Aurora's architecture and existing conventions.

If you cannot explain a generated block or safely maintain it, do not submit it yet. Learn the code, simplify it, replace it with a design you understand, or leave it out. Reviewers may ask for an explanation, a smaller patch, additional tests or revisions before accepting it.

## Required human verification

Before submission:

1. Read the complete diff, not only the summary supplied by the tool.
2. Verify identifiers, APIs, protocol versions and dependency features against their real source documentation or repository definitions.
3. Build and test the change using the project's locked dependencies and supported CI profiles.
4. Review boundary conditions, authorization, path handling, process execution, memory/resource bounds and cleanup paths relevant to the change.
5. Check for fabricated functions, unused code, accidental fallbacks, unrelated rewrites, hard-coded machine paths, secrets and copied text or code with incompatible licences.
6. Update tests and documentation to match the actual implementation.
7. Report failures and checks that could not be run. Never invent a test result or claim a tool validated code it did not execute.

For compositor, session, portal, input, packaging or device code, review the relevant security and ownership boundaries in [Architecture](ARCHITECTURE.md) and the [Security Model](SECURITY.md).

## Privacy, licensing and provenance

- Never provide an AI service with credentials, private keys, tokens, private user data or source code that you are not permitted to disclose.
- Check the licence and provenance of code or text suggested by an AI tool. Do not assume generated output is free of third-party restrictions.
- Preserve copyright and licence notices. Do not invent authorship, citations, test results or upstream approval.
- Disclose copied or adapted third-party code and follow its licence terms. AI assistance does not remove attribution obligations.
- Do not use generated output to bypass security review, project policy or a required human qualification step.

## Review standard

AI-assisted and manually written contributions are held to the same correctness, security, maintainability and documentation standards. Disclosure is not a penalty and is not a substitute for review. A contribution may be rejected when its author cannot explain it, its provenance is unclear, or its behavior has not been verified to the standard required by the affected subsystem.

The submitting human author remains accountable for the change.