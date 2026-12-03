# Ready-to-post text

Drafts for each channel in [`LAUNCH-PLAN.md`](LAUNCH-PLAN.md). Every figure here is in the ledger or
the bench results. Before posting: check the figures are still true, write in your own voice, and
follow each site's rules. These drafts were written with an AI assistant; some sites (This Week in
Rust, for one) ask you to say so.

Every line in a language other than English must be read by a native speaker before it is posted.

---

## Hacker News

**Title** (80 characters at most, no hype):

> Show HN: TopSlate – open-source AI video studio that prices every step before spending

**Link:** `https://github.com/chaitu237/topslate`

**First comment, posted straight away:**

> Hi HN. I built TopSlate because every AI video tool I tried billed me in credits I couldn't predict.
>
> You write a script as a plain text file. TopSlate makes the pictures, voice, music and word-by-word
> captions for each scene and joins them into a video. Before anything runs it shows the price in
> dollars, and it won't spend until you type an amount that covers it. Projects and days have
> spending limits. Three real runs of the 12-scene sample were billed exactly the estimate ($0.7808).
>
> A few things I cared about:
>
> - Change one sentence and only that scene is made again; the rest is reused for free.
> - Multilingual: write the script in your language. Captions are shaped and lit word by word in 12
>   writing systems (Latin, Greek, Cyrillic, nine Indian scripts). Arabic, Chinese and Japanese aren't
>   drawn yet; it refuses them before rendering rather than shipping empty boxes.
> - An MCP server with ten tools, so Claude, Codex or Gemini can make videos without being able to
>   overspend, delete anything or read your key. There's a threat model that says what it doesn't stop.
> - Any step can run locally: whisper.cpp for word timings, Indic Parler-TTS for the voice, any
>   OpenAI-compatible server for the script.
>
> It's one Rust program (no `unsafe`), Apache-2.0, macOS on Apple silicon only for now, and early.
> The desktop app is in progress. You can try the whole thing for free with `--stand-in`, which uses
> placeholder pictures and tones and calls nothing.
>
> I'd love to hear what breaks, and what you'd want from a tool like this.

Then stay for three to four hours and answer everything, including the critical comments.

---

## X (Twitter) thread

1. I built an open-source AI video studio that tells you the price **before** it spends anything.
   Script in → finished video out, in your language. 🧵
   *(attach `docs/media/demo-languages.gif`)*
2. Every step is priced in dollars first. Spending needs an amount you type, not a "yes" click.
   Three real runs of a 12-scene video: billed exactly the estimate, $0.7808 each.
   *(attach `docs/media/terminal.svg` as a screenshot)*
3. Change one sentence → only that scene is made again. Everything else is reused for free.
4. Multilingual from the first line: captions lit word by word in 12 writing systems, from English
   and Spanish to Russian, Hindi and Tamil. Native listeners checked English, Hindi and Marathi.
5. Your AI agent can drive it over MCP (Claude, Codex, Gemini), with limits it can't raise and no
   access to your keys.
6. One Rust program. Runs on your Mac. Apache-2.0. Early, and macOS only for now.
   Try it free: github.com/chaitu237/topslate

---

## LinkedIn

> I've been building something for creators who work in their own language, and who are tired of AI
> video tools that charge credits you can't predict.
>
> **TopSlate** turns a written script into a finished video, one scene at a time. Before anything
> runs, it shows the price in dollars, and it spends nothing until you approve the amount.
>
> What I measured along the way:
> → Three real runs of a 12-scene video were billed exactly what was estimated: $0.7808 each.
> → A 38-minute Marathi talk became five captioned vertical clips, on one Mac.
> → The editor plays 2,000 scenes at 60 frames a second.
>
> → Captions in 12 writing systems, from English and Spanish to Russian, Hindi and Tamil.
>
> It's open source (Apache-2.0), written in Rust, runs on a Mac, and it's early. I'd value feedback
> from creators and developers in every language, and native speakers' reports most of all.
>
> 🔗 github.com/chaitu237/topslate
>
> #OpenSource #AI #Rust #ContentCreation #Multilingual #CreatorEconomy

---

## Reddit

**r/rust** (title):

> TopSlate: a script-to-video tool in Rust: an FFmpeg helper process, integer time, a scene cache and an MCP server

Body: what you learned building it in Rust, not a sales pitch. Ideas: why time is integer "flicks"
(ADR 0003), why FFmpeg runs as a helper process (ADR 0002), how the scene cache makes a one-line
change cost one scene (ADR 0010), `#![forbid(unsafe_code)]` across 20 crates. Link the repository at
the end.

**r/LocalLLaMA** (title):

> A whole video with no cloud call: local script (Qwen3-8B), local Hindi voice (Indic Parler-TTS), local word timings (whisper.cpp)

Body: the table from `docs/guide/local-models.md` (memory, time and quality as measured), and the
honest caveat: the 8B model invents figures in Hindi and Marathi.

**A language community** (for example r/developersIndia, or a Spanish-speaking developers' subreddit), title:

> I built an open-source AI video tool that captions in your language word by word (and shows the price before spending)

Body: the problem for non-English creators (empty boxes instead of letters, mistimed captions), what
TopSlate does about it, the same video shown in that community's language, and an ask for native
speakers to test it.

---

## Product Hunt

- **Name:** TopSlate
- **Tagline** (60 characters at most): `Multilingual script-to-video, price before any spend`
- **Topics:** Open Source, Video, Artificial Intelligence, Developer Tools
- **Description:** Write a script in your language; TopSlate makes the pictures, voice, music and
  word-by-word captions, and joins them into a video. Every step is priced in dollars first, and
  nothing is spent until you approve the amount. Captions in 12 writing systems. Runs on your Mac.
  Open source.
- **Gallery, in order:** the social card, the 60-second app video, `demo-languages.gif`, the
  terminal, the four showcase videos with their costs.
- **Maker's first comment:** the Hacker News comment, shortened, plus what you want feedback on.

---

## The same post in other languages (for X, LinkedIn and WhatsApp groups)

Post each one in the language's own communities, with the showcase video in that language.

> ⚠️ Have a native speaker read these before posting.

**Hindi:**

> मैंने एक ओपन-सोर्स AI वीडियो टूल बनाया है, TopSlate। आप स्क्रिप्ट लिखिए, यह तस्वीरें, आवाज़, संगीत और
> शब्द-दर-शब्द हिंदी कैप्शन के साथ पूरा वीडियो बना देता है। खर्च से पहले हर क़दम की कीमत दिखाता है, और
> आपकी मंज़ूरी के बिना एक पैसा खर्च नहीं करता। मुफ़्त में आज़माइए: github.com/chaitu237/topslate

**Marathi:**

> मी TopSlate नावाचं एक ओपन-सोर्स AI व्हिडिओ टूल बनवलं आहे. तुम्ही स्क्रिप्ट लिहा; ते चित्रं, आवाज, संगीत
> आणि शब्दागणिक मराठी कॅप्शनसह पूर्ण व्हिडिओ तयार करतं. खर्च करण्याआधी प्रत्येक पायरीची किंमत दाखवतं, आणि
> तुमच्या होकाराशिवाय काहीही खर्च करत नाही. मोफत वापरून पाहा: github.com/chaitu237/topslate

**Spanish:**

> He creado TopSlate, un estudio de vídeo con IA de código abierto. Escribes un guion en tu idioma y
> TopSlate hace las imágenes, la voz, la música y los subtítulos palabra por palabra. Antes de gastar
> nada te muestra el precio de cada paso, y no gasta sin tu aprobación. Pruébalo gratis:
> github.com/chaitu237/topslate

---

## "Made with TopSlate" short: the ending card

Last two seconds of every short TopSlate makes for social media:

> **Made with TopSlate · this video cost $X.XX**
> github.com/chaitu237/topslate

Fill in the real figure from `topslate status` for that project.

---

## Launch article outline (dev.to, Hashnode, or a blog)

**Title:** *I built an AI video tool that shows the price before it spends a cent*

1. The problem: credits you can't predict, and Indian-language captions that break.
2. The idea: one money gate. Every step priced first; spending only with an amount typed. (ADR 0005)
3. What a run looks like (the terminal), and what it cost (the three $0.7808 runs).
4. One script, many languages: the same video in four writing systems.
5. Change one line, pay for one scene: the cache. (ADR 0010)
6. Languages: fonts for 12 writing systems, word timings, the native listening tests, and what still
   isn't good enough.
7. Letting an AI agent drive it safely: the MCP tools, the policy engine, the injection tests.
8. What's next, and how to help.
