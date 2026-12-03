# Open-source, no-current-cost and FFmpeg decision audit

**Prepared:** 2026-11-12  
**Purpose:** Correct the Fable design/handoff where “product to sell” assumptions conflict with the owner's later open-source/no-current-cost direction. This is a research addendum; it does not silently rewrite the historical design or select a software licence.

## Conclusion

The codebase can remain local-first and be developed as an open-source project without building a trial, licence server, merchant-of-record integration, paid update service, or bundled AI credits. Fable's earlier commercial plan was reasonable under the then-recorded D-003 (“product to sell”), but it is no longer the right release baseline. Record the newer owner direction as superseding those commercial-only decisions. Keep signed updates, provider adapters and a future hosted service as optional later choices, each requiring a fresh decision and a funding plan.

“Open source” and “no cost” are separate requirements. An OSI-approved software licence permits commercial use; it does not make compute, storage, signed distribution, third-party models, APIs, stock media, or support free. A truly no-required-spend first workflow must work offline with user-owned/licensed media and manual script/caption input, and must export without an API key, account, watermark, quota or trial expiry. Local rendering still consumes the user's hardware, time and disk. Cloud AI must be optional, off until explicitly configured, and clearly described as potentially chargeable to that user.

## What in the transcript must change in the handoff

| Existing Fable record | Commercial assumption | Updated reading under current direction |
|---|---|---|
| D-003; design §7.12 | Product is to be sold | Superseded for current scope by owner clarification. Open-source project; no current paid release requirement. Do not erase the historical choice. |
| D-060 | Customer supplies their Gemini key | Retain as an optional integration policy, not a requirement. Gemini has provider charges/terms; it is not a zero-cost default. Preserve an offline path that needs no key. |
| D-061 | Merchant-of-record sale and offline signed licence | Remove from current milestones. No licence server or entitlement check for an unpriced open-source build. |
| D-062 | Full-feature trial | Remove trial expiry and paid unlocks from current milestones. A free/open-source build is the default product. |
| D-063 | Signed/notarised direct download and signed automatic updates | Keep source releases and reproducible build artifacts as the immediate distribution target. Treat Apple Developer ID signing/notarization and updater infrastructure as optional release engineering. Apple's current Developer Program page lists a USD 99 annual fee, so a notarized binary release is not automatically a zero-cost path; confirm regional pricing/waivers if this option is revisited. [Apple enrollment](https://developer.apple.com/help/account/membership/program-enrollment) |
| D-064 | Legal checks before first sale | Reframe as pre-release checks before redistributing binaries or enabling an AI/media integration: software/dependency licence compatibility, codec patent exposure by jurisdiction/use, provider terms/output rights, and trademark/name clearance. No sale is needed for these checks to matter. |
| D-065 | Test five creators' willingness to pay | Replace the immediate test with open-source user research: first-run completion, successful no-key export, project recovery, accessibility, install friction, contribution/maintenance needs. Monetization is an optional future study only if the owner reopens it. |
| D-020 / D-079 and phase 7 | “Ready to sell” is a phase | Rename the future gate in planning to “ready for public open-source release” (or keep the old label only as historical). Gates become licence/NOTICE/SBOM, reproducible source build, docs, accessibility, security response, release integrity and support expectations. |
| D-035 / D-112–114 | Spend gates and price estimates around Gemini | Preserve the durable job, estimate, approval, cancellation and logging design. Generalize from monetary spend to a resource/cost policy: zero-cost stand-ins/local mode, provider quota/cost when configured, storage, time, model terms, and uncertainty after timeouts. Never imply a provider estimate guarantees its invoice. |
| D-049 | Add an AI aggregator earlier | Reconsider: a provider aggregator can increase cost, account exposure, data egress and terms complexity. First build a provider-neutral capability interface and a real local/offline route; add an aggregator only after a user need and its fee/data terms are verified. |
| D-059 | Free stock APIs via user's own key | Not a no-cost guarantee. Stock APIs may impose authentication, quotas, attribution, asset-specific licences and provider changes. Start with user-imported media; make stock integrations optional and preserve per-asset provenance/terms. |

The phase-1 plan currently has an explicit paid-step approval and $5 cap from the former $20 Gemini development budget. The owner has now said no current costing. The current implementation should therefore default to stand-ins/offline and not make a live provider request without a new explicit owner instruction. Retain budget/cap mechanisms as dormant safeguards, not as evidence that the product has a paid model.

## FFmpeg: corrected rationale and decision

### What the record verifies

Fable's local build note reports that the checked-in recipe builds FFmpeg 8.0.1 with GPL and `nonfree` disabled, uses Apple's VideoToolbox/AudioToolbox, reports LGPL 2.1-or-later, passed the listed format exercises, and measured about 8.4× real-time 1080p H.264 on this M4. The source archive was pinned by SHA-256, but its release signature was not verified. The binary outputs were not committed. These are the recorded local experiment results, not an independent rerun in this review.

### Corrections to claims in the earlier record

1. **“The Homebrew GPL FFmpeg cannot be shipped in a sold closed-source product” is too categorical.** FFmpeg's selected licence governs the FFmpeg program and distribution obligations. Whether a separately invoked FFmpeg executable and a host app are separate works/aggregate or one combined work depends on the actual coupling and applicable law. GNU's own FAQ says simple `fork`/`exec` command-line programs can be separate, while intimate/complex communication can change the analysis. The current app is intended to invoke FFmpeg as a helper, but that alone is not a legal conclusion. [GNU GPL FAQ](https://www.gnu.org/licenses/gpl-faq.en.html)
2. **“LGPL means safe to ship” is also too categorical.** FFmpeg says its base is LGPL 2.1-or-later, optional GPL components switch the FFmpeg build to GPL, and `--enable-nonfree` builds are not redistributable. Its published LGPL checklist is specifically framed for linking the libraries; this project uses a helper executable. Exact obligations must be checked against the built binary, enabled components, delivery method and selected project licence. Keep the exact source, patches, configure line, notices and build recipe available. [FFmpeg legal page](https://ffmpeg.org/legal.html)
3. **The present no-GPL/no-nonfree LGPL build is a conservative engineering choice, not a requirement of open source or free distribution.** A GPL build may be acceptable to an appropriately GPL-compatible open-source product; a more permissive project may prefer LGPL or a system/user-provided FFmpeg. Decide after the project's own licence and the complete dependency/codec inventory are chosen. Do not change the proven helper boundary just to satisfy an obsolete commercial assumption.
4. **Software copyright licences do not settle codec patent rights.** H.264, HEVC and AAC patent exposure can depend on codec, jurisdiction, encoding/decoding, distribution, and the relevant patent pools or exceptions. Hardware encoding through VideoToolbox does not by itself establish that the overall product/distribution has no patent obligations. Obtain jurisdiction-specific advice before distributing binaries that enable these codecs.
5. **The source-signature gap remains.** A checksum copied from another package recipe establishes consistency with that record, not independent authenticity. A public release pipeline should verify the upstream signing key/signature or document a stronger independent provenance path, pin the source revision, and publish build inputs and binary hashes.

### Recommendation for current scope

- Keep FFmpeg as an optional, replaceable subprocess backend and keep the LGPL build recipe as the **current candidate** because it has a successful local benchmark and avoids GPL-only components. Do not describe it as legally cleared or release-ready.
- Do not spend effort on sale-specific bundle placement, licence screens, EULA language, or automatic update service now. Do spend effort on source provenance, third-party notices, a machine-readable SBOM, reproducible build inputs, exact feature/configuration checks and tests that run against the intended distribution build.
- For a source-only developer workflow, users may install a compatible FFmpeg themselves; make the executable path explicit and report detected capabilities. Never silently fall back to an unknown system build for a public release test.
- For a packaged public build, compare three options using the same acceptance fixture: (A) bundle the project-built LGPL helper; (B) require users to install FFmpeg; (C) offer separately downloadable GPL helper/source under its own terms. Compare install friction, support burden, feature parity, binary size, provenance and legal review. No option is chosen here.
- Keep patent and licence review distinct: LGPL/GPL compliance does not grant codec patent licences; a codec patent licence does not satisfy FFmpeg source/notice obligations.

## Open-source product model for the design

| Concern | Recommended default | Explicitly optional later |
|---|---|---|
| Software access | Source available under an owner-selected OSI-approved licence; no trial, key, account or expiry | Hosted builds/services, sponsorship, support contracts, paid convenience only after separate decision |
| Core workflow | Local project, import user media, script/storyboard, edit, captions, mix, render and export offline | Cloud research/generation/transcription/publishing adapters |
| AI | No provider configured by default; test and demo path uses deterministic stand-ins | BYO-key APIs, local models, hosted credits. Each needs terms, data flow, licensing, cost/quota and quality disclosure. |
| Models/assets | Treat model weights, model code, fonts, templates, sample media, plugins and outputs as separate rights/provenance items | Downloadable model packs only after licence, size, security and hardware QA |
| Distribution | Reproducible source build and documented install; checksums/signatures where available | Signed/notarized macOS binaries, auto-updater, app-store distribution, if funded and desired |
| Governance | CONTRIBUTING, code of conduct, security reporting, supported-platform matrix, version policy, changelog and maintainer expectations before broad adoption | Foundation, fiscal host, company or other governance if project scale demands it |
| Cost controls | Show “offline/local”, “provider may charge”, quota/unknown outcome; approval and cancellation | Service-side billing is out of scope until explicitly reopened |

Do not promise an “open-source AI model” simply because the model is downloadable or source code is on GitHub. Record model weights, inference code, training-data disclosure/rights, output terms and commercial-use restrictions separately; use [OSI's Open Source AI Definition](https://opensource.org/ai/open-source-ai-definition) and each model's exact licence as current research inputs.

## What research is still required

Prioritize by release risk, not by an arbitrary 2,000-source count:

1. **Project licensing:** compare MIT, Apache-2.0, GPLv3, MPL-2.0 and any desired dual-licence model against the project's goals, contributor ownership, patents, plugin ecosystem and dependency constraints. Inspect every workspace crate, transitive/build/dev dependency, generated code and prototype asset. Have a qualified reviewer validate compatibility before adding `LICENSE` or claiming OSI compliance.
2. **Media/codec redistribution:** inventory FFmpeg source/configuration, all enabled codecs/filters, system frameworks, bundled fonts, sample media, icons/templates and Craft-derived assets. Verify each exact licence and jurisdictional patent questions; identify what can be bundled in a no-cost public build.
3. **AI cost/rights:** compare optional local and provider routes for language, image, speech, music and video. For each: current official terms, API price/quota, commercial and attribution rules, retention/training, region, output rights, model deprecation, cancellation/refund behavior and fallback. Test quality on a small rights-cleared English/Marathi fixture before committing to a default.
4. **No-cost install and first-run:** test a fresh machine from source, offline and with no secrets. Measure successful project creation through export, setup friction, docs, memory/disk use and recovery. Distinguish “free software” from “zero-cost compute/API.”
5. **Open-source sustainability:** interview potential maintainers/users; define governance, supported platforms, security response, release cadence, contribution review and optional non-gating funding. No subscriptions/paywalls should be introduced by implication.
6. **Competitive comparisons:** revise the feature map around workflows and ownership costs, not only paid tiers or price points. For each alternative, mark source/date and observed workflow. Count fully reviewed primary sources separately from search results, source discovery and forum anecdotes. The prior 26-page competitive review and recovered fetch attempts do not establish 500–2,000 verified source reads.

## Decision update to carry forward

The owner has clarified that the project may be open source and has no current paid/costing model. Record that clarification as a new owner decision that supersedes D-003 and the current commercial implementation of D-060–D-065; do not delete those historical decisions. The legal project licence remains unselected. This addendum recommends changing the release milestone and keeping all paid APIs optional, but those recommendations do not authorize publication or licensing.

## Primary sources checked for this addendum

- FFmpeg, [License and Legal Considerations](https://ffmpeg.org/legal.html): base licence, GPL/nonfree build switches, distribution guidance.
- GNU/FSF, [GPL FAQ](https://www.gnu.org/licenses/gpl-faq.en.html): separate processes vs combined works, GPL distribution, LGPL static/dynamic obligations.
- Open Source Initiative, [Frequently Answered Questions](https://opensource.org/faq) and [approved licences](https://opensource.org/licenses): open source can be used commercially; “free of charge” is not the definition.
- Apple Developer, [Program enrollment and fees](https://developer.apple.com/help/account/membership/program-enrollment): current annual Developer Program fee information relevant to optional signed/notarized macOS distribution.

The repository inventory at review time found no `LICENSE`, `COPYING` or `NOTICE` file, so no project-wide reuse terms are currently declared in those standard files. This is a release blocker for a project claiming open-source status, not a reason to infer a default licence.  

These sources support licence principles, not a legal opinion on this repository's combination or codec patent position. Repository-level licensing and binary-distribution advice remain open.
