# Launch plan

How TopSlate goes from a public repository to people using it. Written 2026-12-03. Everything that
spends money, posts in the owner's name, creates an account or changes the live GitHub page is the
owner's step, or needs the owner's yes first (rule 3 and rule 4 of the master plan).

Ready-to-post text for every channel is in [`posts.md`](posts.md). The graphics are listed in
[Brand kit](#brand-kit) below.

## 1. What we are launching, in one line

> **TopSlate: an open-source, multilingual AI video studio that shows the price before it spends a cent.**

Three things nobody else puts together, and the order to say them in:

1. **Price first.** Every step is priced in dollars before it runs; spending needs an amount typed;
   limits per project and per day. Measured: three real runs billed exactly the estimate ($0.7808).
2. **Multilingual from the first line.** The script is written in the creator's own language; captions
   are shaped and lit word by word in 12 writing systems (Latin, Greek, Cyrillic and nine Indian
   scripts). Proof points: native listeners checked English, Hindi and Marathi; a local Indic voice was
   rated 4 of 5. Scripts it cannot draw yet (Arabic, Chinese, Japanese, Korean) are refused before the
   render, never shipped broken.
3. **Agent-ready.** Ten MCP tools behind a policy engine, so Claude, Codex or Gemini can make videos
   without being able to overspend, delete or read a key.

**Who it is for, first:** developers who make videos (Rust, AI and open-source people on Hacker
News, Reddit and X), and creators who work in a language other than English and are tired of paying
for credits they cannot predict. Hindi and Marathi creators are the best-tested group, so they are a
strong first community, not the whole audience.

**Closest open-source neighbours (know them before posting):** OpenCut AI (local-first video editor,
22 Indian languages, launched on Product Hunt in March 2026) and OpenChatCut (agent-driven editing over
MCP, AGPL, launched July 2026). Our honest differences: the money gate and exact estimates, per-scene
reuse, Apache-2.0 rather than AGPL, and one Rust program. Never criticise them; say what we do.

## 2. Before launch day (1 to 2 weeks)

| # | Step | Who | Why |
|---|---|---|---|
| 1 | Upload `assets/brand/social-preview.png` in **Settings → General → Social preview** | Owner (GitHub has no command for it) | Every shared link shows the card, not a blank |
| 2 | Set the description, website and topics (commands in [section 7](#7-github-settings)) | Owner's yes, then Claude can run them | Search on GitHub works by topics |
| 3 | Turn on **Discussions** and pin a "Show what you made" thread | Owner's yes | Gives visitors a place to talk that is not an issue |
| 4 | Write five **good first issues** (one each: a new language's captions, a preset, a doc fix, a test, a small screen polish) | Claude drafts, owner posts | First-time contributors look for these labels |
| 5 | Make **four showcase videos with a real provider**, the same script in four languages (for example English, Spanish, Hindi, Russian), about 60 s each. Put each one's real cost under it, and have a native speaker of each listen first | Owner's yes for the spend (about $0.80 each, about $3.20 in all) | "The same video in four languages, $0.80 each" is the strongest single image of what TopSlate does |
| 6 | Record a **60-second screen video** of the app: idea → price → yes → video | Owner | The single most shared thing on every channel |
| 7 | Tag **v0.1.0** and write release notes with the GIF and the three videos | Owner's yes (a release is a publication) | Releases show on the repository page and in followers' feeds |
| 8 | List the MCP server in the **official MCP registry** (a `server.json`, published with `mcp-publisher`) | Owner's yes | Directories copy from the official registry automatically |
| 9 | Write the launch article (draft in `posts.md`) | Claude drafts, owner edits and posts | Gives Hacker News and Reddit something to link besides the repository |

## 3. Launch day

Pick a **Tuesday or Wednesday**. Everything goes out within the same few hours, so the stars arrive
close together; that is what lifts a repository into GitHub's trending lists.

| Time (IST) | Time (US Eastern) | Where | What |
|---|---|---|---|
| 18:30 | 08:00 | **Hacker News, "Show HN"** | Plain title, link to the repository. Post the first comment at once (draft in `posts.md`). Then stay and answer every question for 3 to 4 hours |
| 19:00 | 08:30 | **X** | The thread from `posts.md`, with the GIF in the first post |
| 19:00 | 08:30 | **LinkedIn** | The post from `posts.md`, with the 60-second video |
| 20:00 | 09:30 | **Reddit r/rust** | Only if the subreddit's rules allow a project post that day; otherwise the weekly "What's everyone working on" thread |
| next day | | **r/LocalLLaMA** | The local-models angle: a whole video with no cloud call |
| next day | | **Language communities**: r/developersIndia and r/IndiaTech, plus one community in each showcase language (for example a Spanish-speaking developers' subreddit) | The multilingual angle: the same video in that community's language |
| day 3 | | **dev.to / Hashnode** | The article, cross-posted |

**Product Hunt goes on a separate day, one to two weeks later.** It needs its own gallery (the card,
the GIF, the three videos, the terminal) and a full day of replies; doing it on Show HN day splits
the owner's attention.

## 4. The first month

- **Week 1:** answer every issue and comment within a day; thank first-time contributors by name in
  the release notes.
- **Week 1:** submit to **This Week in Rust** (one project a week; the project must have an
  OSI-approved licence and a public issue tracker; **text written with an LLM must say so**).
- **Week 2:** pull requests to **awesome lists**: `awesome-rust` (applications → video), an
  `awesome-mcp-servers` list, an `awesome-video` list. One line each, factual.
- **Week 2:** **Product Hunt** launch (text in `posts.md`).
- **Weeks 2 to 4: "made with TopSlate" shorts.** One short video a week, made by TopSlate itself, for
  YouTube Shorts and Instagram Reels, ending on a card with the repository link and **what that video
  cost to make**. The cost line is the hook; nobody else shows it.
- **Weeks 2 to 4: creators in other languages.** Offer twenty small creators (5,000 to 50,000
  followers) who publish in a language other than English a free set-up call; ask for honest feedback,
  not posts. Start where the testing is strongest (Hindi and Marathi), then add a few in each showcase
  language. Ask local college tech clubs whether they want a 30-minute demo.
- **Ongoing: native-speaker reports.** Every language a native speaker has listened to and rated goes
  into the README's language table. A new rated language is a reason to post again.
- **Week 4: build in public.** A short weekly post: what shipped, one number measured, one thing that
  went wrong.

## 5. Ongoing content ideas

- **"What this video cost, line by line"**: the estimate, the bill, and the video side by side.
- **"Change one sentence, pay for one scene"**: a before and after with the cost of the change.
- **"An agent made this video and could not overspend"**: a recorded `topslate chat` session.
- **"One script, four languages"**: the same video side by side, with each language's cost.
- **"38 minutes of Marathi to five clips"**: the D10 run, with timings.
- **"Why Rust for a video tool"**: for the Rust audience; the decision records in `docs/adr/` are
  the outline.

## 6. What we never do

- **Never buy stars, followers or upvotes, and never swap them.** GitHub removes fake stars and can
  flag the account; Hacker News and Reddit ban vote rings.
- **Never ask for upvotes** on Hacker News or Reddit. Asking for a star at the end of the README is fine.
- **Never claim what was not measured.** Every number in a post must be in the ledger or the bench
  results. Say "early", "macOS only" and "unreleased" plainly; people forgive early, not overclaiming.
- **Never post the same text to many subreddits at once.** Write for each one, and follow its rules.
- **Never use someone else's footage, music, logo or face** in a showcase video.
- **Paid ads: not yet.** Ads before there are real users and real videos burn money. Revisit after
  the first month, with the owner's yes and a cap (rule 3).

## 7. GitHub settings

Run by the owner, or by Claude after the owner's yes. These change the live page.

```bash
gh repo edit chaitu237/topslate \
  --description "Open-source, multilingual AI video studio: script in, finished video out, with the price before any spend. Rust, MCP." \
  --add-topic video-generation --add-topic ai-video --add-topic rust --add-topic mcp \
  --add-topic model-context-protocol --add-topic multilingual --add-topic subtitles --add-topic i18n \
  --add-topic captions --add-topic text-to-video --add-topic ffmpeg --add-topic macos \
  --add-topic local-first --add-topic content-creation \
  --enable-discussions
```

GitHub allows at most 20 topics; these are 14. The social preview image is uploaded by hand
(Settings → General → Social preview).

## 8. What to measure

Once a week, from **Insights → Traffic** on GitHub, and written in a short table in this file:

| Week | Stars | Unique visitors | Clones | Top referrer | Issues from new people | Pull requests from new people |
|---|---|---|---|---|---|---|
| launch week | | | | | | |

Stars are the vanity number. **Issues and pull requests from new people** are the real one: they
mean someone installed it.

## Brand kit

| File | What | Use |
|---|---|---|
| `assets/brand/logo.svg` | The slate mark | Avatars, favicons, the app |
| `assets/brand/banner.svg` | Animated banner, 1280×360 | Top of the README |
| `assets/brand/social-preview.png` | Card, 1280×640, 187 KB, four languages | GitHub social preview; X, LinkedIn and WhatsApp link cards |
| `docs/media/demo-languages.gif` | 9.5 s loop: English, Spanish, Hindi and Russian captions | README, X, Product Hunt gallery |
| `docs/media/terminal.svg` | Animated terminal: price, approval, video | README, the launch article |

**Colours** (from `data/ui/theme.css`): background `#0f1015`, panel `#1a1c26`, text `#e9eaf2`,
muted `#9a9db0`, violet `#7b7bff`, amber `#ffb454`, green `#4ade80`. **Type:** Inter (bundled),
Noto Sans for Indian scripts.

**Making more GIFs from a video TopSlate made** (two 5-second pieces, 560 px wide, under 1 MB):

```bash
ffmpeg -ss 3 -t 5 -i first.mp4 -ss 3 -t 5 -i second.mp4 -filter_complex \
  "[0:v]fps=12,scale=560:-1:flags=lanczos[a];[1:v]fps=12,scale=560:-1:flags=lanczos[b];[a][b]concat=n=2:v=1:a=0,split[x][y];[x]palettegen=max_colors=128:stats_mode=diff[p];[y][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle" \
  -loop 0 out.gif
```

## Sources read for this plan (2026-12-03)

- GitHub Docs, [customizing your repository's social media preview](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/customizing-your-repositorys-social-media-preview): PNG, JPG or GIF under 1 MB, 1280×640 best.
- [This Week in Rust README](https://cdn.jsdelivr.net/gh/rust-lang/this-week-in-rust@main/README.md): submission rules, including disclosing LLM-written text.
- [MCP registry preview](https://blog.modelcontextprotocol.io/posts/2025-09-08-mcp-registry-preview/) and [about the registry](https://modelcontextprotocol.io/registry/about.md).
- Practitioner write-ups on launches (anecdotal; their star counts are not verified): [DEV: 10K stars in 18 months](https://dev.to/iris1031/github-star-growth-10k-stars-in-18-months-real-data-4d04), [Stride: distribution for open source](https://www.strideday.com/blog/distribution-for-open-source), [repo promotion guide](https://readme-svg.github.io/repo-promotion-guide/).
- Neighbours on Product Hunt: [OpenCut AI](https://www.producthunt.com/p/opencutai-video/free-ai-video-editor-opencutai), [best open-source launches of 2026](https://www.producthunt.com/p/github/best-open-source-products-launched-on-product-hunt-in-2026).
