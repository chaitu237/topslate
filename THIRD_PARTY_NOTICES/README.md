# Third-party notices

One file per source that is **copied or ported** into this repository, named
`<project>.md`. Each file records:

- the source repository, the path, and the commit it was taken from;
- its licence (SPDX identifier) and the full copyright and licence text, unchanged;
- what we changed, and where the result lives in this repository.

Rules (not legal advice):

1. MIT, BSD and Apache-2.0 code may be copied with its notice kept. Apache-2.0
   sources also need their `NOTICE` text carried into the root `NOTICE`, and a
   "modified" mark on each changed file.
2. A file that is ported carries a header:
   `Derived from <repo> (<licence>), <path>, commit <sha>. Modified.`
3. GPL, AGPL, CC BY-NC prose, and repositories without a licence file are
   **idea-only**: re-implement from the behaviour, copy nothing. Say so in a
   comment: `Idea from <repo>; no code copied.`
4. LGPL and MPL-2.0 code is used only as an unmodified dependency.
5. Model weights and fonts are never committed unless their licence allows it.
   Weights are downloaded at run time, pinned by revision and SHA-256.

Sources copied so far: none.
