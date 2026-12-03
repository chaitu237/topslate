Frozen spec files, one set per format version. They must open for as long as the program exists:
`tests/versions.rs` opens each one and checks the digests that approvals depend on. Never edit or
delete a file here to make a test pass; add a file for a new version beside them.
