# Craft suite reverse-engineering status

Checked 2026-11-12. This status reconciles the request to inspect all Craft tools in Drive with the research already completed. No apps were installed or executed during this review.

## What is verified

The Drive folder contains release archives for 13 desktop apps and 13 CLI tools (26 archives represented by 41 files/parts), plus the checksum/reassembly guide. Locally downloaded release artifacts matched SHA-256 values recorded in GitHub release metadata before upload. The Drive folder listing matches expected archive names and sizes. The source commits, release tags, MIT OR Apache-2.0 declarations, upstream documentation, several MCP/CLI interfaces, and the specific architectural/security notes are recorded in `05-craft-family-research.md`. Those were source/API inspections at pinned default-branch commits; they did not establish that a release binary behaves identically to current main.

The 13 relevant source repositories are:

| App | Repository | Latest archived tag |
|---|---|---:|
| FilmCraft | https://github.com/storytold/filmcraft | 0.20.1 |
| SoundCraft | https://github.com/storytold/soundcraft | 0.20.1 |
| EffectCraft | https://github.com/storytold/effectcraft | 0.24.1 |
| PhotoCraft | https://github.com/storytold/photocraft | 0.23.1 |
| VectorCraft | https://github.com/storytold/vectorcraft | 0.24.1 |
| LightCraft | https://github.com/storytold/lightcraft | 0.21.1 |
| DesignCraft | https://github.com/storytold/designcraft | 0.20.1 |
| FigCraft | https://github.com/storytold/figcraft | 0.18.1 |
| PdfCraft | https://github.com/storytold/pdfcraft | 0.21.1 |
| WordCraft | https://github.com/storytold/wordcraft | 0.18.1 |
| DeckCraft | https://github.com/storytold/deckcraft | 0.18.1 |
| GridCraft | https://github.com/storytold/gridcraft | 0.19.1 |
| CADCraft | https://github.com/storytold/cadcraft | 0.20.1 |

## What “reverse engineered” still does not mean

The downloaded archives are release distributions, not automatically inspectable source trees. In this pass the Drive archives were not downloaded back, split files were not reassembled from Drive, and DMGs were not mounted or examined. CLI ZIP contents were not extracted and binaries were not executed. No Mach-O dependency/signature/notarization inspection, SBOM generation, static scan, runtime behavior check, network tracing, crash/fuzz testing, licence inventory of bundled components, or release-tag-versus-binary provenance comparison was performed. No conclusion about safety, privacy, performance, support or full product capability should be drawn from archive presence or upstream claims.

The existing local ArtCraft workspace is 6.1 GB and contains research/runtime material, but `find` found only its own repository under `.git` at the workspace root; it is not a checkout of the 13 upstream product repositories. Its existing installed versions and earlier hands-on checks are useful historical evidence, but they are not tests of the newly archived releases.

## Remaining research / evidence plan

1. Verify each Drive object can be downloaded, reassemble split archives in scratch storage, and recompute the full archive SHA-256 against the local manifest. This is needed before trusting the cloud copy; do not unpack files into the active project.
2. For every CLI ZIP: list paths before extraction, extract into isolated scratch, record binary names, architectures, embedded resources, licenses/notices and build identifiers. Check signatures, entitlements, hardened runtime, notarization and linked libraries where available.
3. For every DMG: inspect its filesystem read-only and inventory app bundle metadata, code signature, entitlements, embedded frameworks, helper tools and licence notices. Do not copy over existing installs.
4. Match release tag to source commit and build metadata. Review each repository’s build/release workflow, dependency manifests, SBOM/provenance/signing, update mechanism and permission/network behavior. Treat missing provenance as unknown, not proof of compromise.
5. Compare actual binary CLI/MCP help/schema against pinned docs, using a disposable directory and no network credentials. Test path escape, symlink, overwrite, cancellation and malformed-media boundaries before integrating any tool.
6. Run only isolated, no-credential smoke tests with representative media after binary trust review. Record resource use, output quality and limitations separately from features claimed in READMEs.
7. Perform a separate licence/attribution review for every binary and redistributed component, including codec and media/model assets. The repositories’ top-level MIT OR Apache-2.0 declaration does not settle release bundle terms or trademarks.

## Storage constraint

At the last observed check, only about 2.2 GiB remained free on the Mac's internal volume and no external physical disk was mounted. Reassembling and extracting multiple release bundles locally could consume substantial additional space. The next safe evidence step is small: download one small CLI ZIP to a temporary directory, verify it against its SHA-256, inventory it without executing it, then estimate storage needs from actual compressed/uncompressed sizes. Do not attempt all 26 bundles at once.

## Decision

Source-level research is substantially started and summarized; binary-level reverse engineering of the Drive archives is still outstanding. The user’s “research only” instruction covers inspection and documentation, but not installation, permission changes, or destructive storage operations. The next work should remain read-only and incremental, with every claim tagged as source-inspected, archive-inspected, or runtime-tested.
