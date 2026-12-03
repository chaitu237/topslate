# External storage and permissions: source review

Checked 2026-11-12. Scope: the links supplied in the conversation about macOS storage, developer tools, permissions, and Google Drive. This is a research record, not an instruction to change the system. The original broader studio research remains incomplete.

## Decisions supported by evidence

- Google Drive for desktop's streamed volume is cloud-backed, not a directly attached APFS SSD. It uses local cache and its consistency and offline behavior matter for active databases, Git repositories, build artifacts and large media. Prefer a locally attached APFS SSD for active developer workloads when one is available; use Drive for backups, distribution and archives, and validate restores. Google notes limitations of File Provider streaming: https://support.google.com/drive/answer/12178485 and https://support.google.com/drive/answer/13470231.
- No external physical disk appeared in `/Volumes` at the check. An APFS reformat erases data: identify the actual disk, filesystem, available capacity and backups before contemplating any format. Never format based on its name alone.
- Apple’s App Store setting is specifically for eligible App Store apps larger than 1 GB on an APFS external disk, not a general rule for arbitrary DMG packages: https://support.apple.com/en-mide/guide/app-store/fir06754f864/mac. Third-party apps may also store support data internally or have installer-specific requirements.
- Test actual access before granting broad Full Disk Access. macOS privacy controls, app sandbox/agent policies, disk permissions and cloud sync are distinct layers. A public bug report and its workaround do not prove this Mac has the same fault. Apple's privacy guidance: https://support.apple.com/en-gb/guide/mac-help/-mchlp1203/mac. Claude's own directory permissions are documented at https://code.claude.com/docs/en/permissions.
- For Docker Desktop, use the supported disk image location setting and follow Docker's procedure, rather than assuming an old symlink recipe is safe: https://docs.docker.com/desktop/troubleshoot-and-support/faqs/macfaqs/. Do not relocate Docker or Xcode files without a specific need, backup and version-specific instructions. Homebrew recommends its standard Apple Silicon prefix: https://docs.brew.sh/Installation.html.
- On this Mac, the Drive connector directly uploaded the Craft archives; that does not establish that desktop sync is healthy. The earlier Drive UI reported a backlog and errors. Recheck those diagnostics before relying on synced projects. As checked now, roughly 2.2 GiB remains available on the root volume; free space changes.

## Craft archive status

Folder: https://drive.google.com/drive/folders/1R_mBJeeGsymEmm1-nAwPnmJaga-HfkF6 . Guide: https://drive.google.com/file/d/13-ouC8OEUBnvCwBgHHMM_bRdxs2mmd26/view?usp=drivesdk . Original release downloads for 13 apps and their 13 CLI archives were checked locally against release SHA-256 values before upload. Connector limits required splitting some archives. A subsequent folder listing confirmed the names and sizes of all 41 archive objects, plus the guide. The uploaded bytes were not independently downloaded and rehashed; the GitHub release checksum is not a separately verified publisher signature. Reassemble split archives and verify their full hashes before use. This is an archive, not an installation or source clone; existing installed binaries were not updated.

## User-supplied link register

The statuses below describe what was actually accessible for this pass; accessible pages were used for relevant claims, not independently validated in every detail.

| URL | Status and relevance |
|---|---|
| https://support.apple.com/en-lk/guide/app-store/fir06754f864/mac | Rate limited; equivalent Apple page linked above was accessible. |
| https://support.apple.com/en-us/111336 | Rate limited; booting an entire operating system from a disk is a separate operation and unnecessary for archive storage. |
| https://www.macrumors.com/how-to/install-mac-apps-external-storage-macos/ | Accessible; secondary explanation of the App Store feature. |
| https://eshop.macsales.com/blog/96816-macos-now-lets-you-install-apps-to-an-external-ssd-heres-how-to-save-space-and-money-in-the-process/ | Accessible; secondary storage discussion. |
| https://www.makeuseof.com/how-to-run-apps-from-mac-external-drive/ | Returned 502; not reviewed. |
| https://www.switchingtomac.com/install-boot-and-run-mac-os-x-from-an-external-hard-drive/ | Accessible; bootable macOS procedure is distinct from storing applications or files. |
| https://www.moneycontrol.com/technology/install-apps-on-external-storage-on-mac-steps-to-follow-things-to-keep-in-mind-and-other-details-article-12871401.html | Accessible; secondary overview. |
| https://stackoverflow.com/questions/59159232/can-i-install-xcode-on-an-external-hard-drive-along-with-the-iphone-simulator-ap | Accessible community discussion; version-dependent, not authoritative migration instructions. |
| https://dev.to/felipebelluco/how-to-move-docker-data-to-an-external-drive-on-macos-4h79 | Accessible; its move/symlink approach should not override Docker’s current documented setting. |
| https://medium.com/@felipebelluco/how-to-move-docker-data-to-an-external-drive-on-macos-3ca2c35771a3 | Accessible; similar author and procedure, not independent corroboration. |
| https://yrol.blog/posts/moving-docker-data-to-an-external-drive-on-macos | Insufficient text returned; not reviewed in full. |
| https://discussions.apple.com/thread/256150567 | Accessible community discussion; user posts are not official Apple instructions. |
| https://code.claude.com/docs/en/permissions | Accessible first-party Claude Code permission documentation. |
| https://www.codex-docs.com/en/docs/permissions | Inaccessible and not verified as an official OpenAI domain; do not rely on the described profiles. |
| https://github.com/openai/codex/issues/34083 | Accessible user-reported issue; a possible diagnostic lead, not evidence that the same issue affects this machine or that Full Disk Access is universally needed. |
| https://www.reddit.com/r/ClaudeCode/comments/1rgesbf/did_you_know_that_claude_code_has_full_access_to/ | Accessible anecdote with a revised claim; not proof of universal Keychain access. |
| https://medium.com/macoclock/how-i-reclaimed-85gb-on-my-mac-with-codex-7f98c869c372 | Accessible anecdotal cleanup report; not an instruction to remove this user's files. |
| https://www.reddit.com/r/mac/comments/1gj3gha/buy_256_gb_storage_macs_because_you_can_install/ | Accessible community discussion; anecdotal. |
| https://apple.stackexchange.com/questions/117314/how-to-run-programs-from-an-external-hard-drive-on-macbook-pro | Accessible community discussion; verify app-specific and current macOS behavior. |
| https://www.reddit.com/r/apple/comments/1gu9pmq/install_mac_apps_on_external_storage_in_macos/ | Accessible community discussion; anecdotal. |
| https://www.reddit.com/r/MacOS/comments/y9yaxe/im_a_first_time_mac_buyer_can_we_install_apps_on/ | Accessible community discussion; anecdotal. |
| https://claudeblattman.com/downloads/cloud-storage-guide/ | Redirect only; could not assess its contents. |
| https://www.youtube.com/watch?v=xPfZyV20_RY&t=9 | Throttled; video not watched or transcribed. |
| https://www.youtube.com/watch?v=5WOyKYva_u4&t=17 | Throttled; video not watched or transcribed. |
| https://www.youtube.com/watch?v=UJupU7-GoaI&t=12 | Throttled; video not watched or transcribed. |
| https://www.youtube.com/watch?v=C7U8qEo8eTs&t=10 | Metadata only; video not watched or transcribed. |
| https://www.youtube.com/watch?v=OGn8uZ4OdGc | Throttled; video not watched or transcribed. |
| https://www.youtube.com/watch?v=GwG_bg9zjXI | Fetch failed; video not watched or transcribed. |
| https://www.youtube.com/watch?v=WpdPsdbXPTM&vl=en | Fetch failed; video not watched or transcribed. |

Some items in the user's prose were named without a distinct URL. Those names have not been treated as independently reviewed sources. No privacy settings, permissions, disk formats, symlinks or installed applications were changed as part of this review.
