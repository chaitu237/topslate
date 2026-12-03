# Future scope: where this can go after the plan is finished

Written 2026-11-12. This is direction, not a task list. **Nothing here starts before Phase H's exit test passes** (`MASTER-PLAN.md`). It exists so that every earlier decision points the same way.

Honest framing first: nobody can promise a hit. What a plan can do is put the project where luck is most likely to find it, make each step useful even if the next one fails, and avoid the mistakes that kill most open-source projects. That is what this document tries to do.

## 0. Before anything public: your employment

You said you work at a large professional-services firm and may not register a company. Open source can still be covered by an employer's rules on outside activities, intellectual property and conflicts of interest, even when it is unpaid and done in your own time. I am not a lawyer and I do not know your contract.

**Do this before the repository goes public, before any sponsorship, and before speaking about it publicly:**

1. Read your employment contract and the firm's policies on outside activities, IP ownership and independence.
2. Ask the right internal contact (often risk, legal or ethics) for **written** approval to maintain a personal open-source project, naming it and stating: own time, own equipment, no client data, no firm resources, no competing service.
3. Keep the project clean of anything from work: no client names, data, code, prompts, or ideas developed on firm time.
4. Ask specifically whether you may accept donations or sponsorship personally. If not, section 6 lists ways the project can be funded without money reaching you.

**Update, 2026-11-12:** the owner has confirmed there is no blocker from the employer's side. The points above remain good practice, especially keeping the project free of anything from work and re-checking before accepting money.

## 1. What "standing beside them" can honestly mean

The names you gave are different kinds of thing:

| Kind | Examples | Can a solo open-source project stand there? |
|---|---|---|
| Model labs | OpenAI, Anthropic, xAI | No. Billions in compute. Not our game |
| Funded AI video products | Higgsfield, Runway, HeyGen | Not on features or marketing. Yes on trust, openness and control |
| Open-source projects that became standards | FFmpeg, Blender, Remotion, ComfyUI, OpenMontage | **Yes. This is the league.** These started with one or a few people |

So the ambition, stated precisely: **become the open, trusted engine that people and agents use to turn scripts and footage into finished video, whichever model company is ahead that month.** Model labs are our suppliers, not our rivals. Every time one of them ships a better model, a well-built engine on top becomes more valuable, not less.

The measured base for this claim: we already match the best open Rust editor's render speed at under half its memory, the estimate equals the bill to the cent, and an edit costs 33 s and 5 cents. Nothing compared does all three.

## 2. The five things that could make it matter

Ranked by how hard they are for others to copy.

1. **The video build system.** Change one thing, rebuild only that, know the cost first. This is architecture, not a feature; competitors built on prompts or browser rendering cannot bolt it on.
2. **An open spec format.** `video.spec.md` is a plain file a person or an agent can write. If other tools read and write it, the format outlives any one program. Publish it as a small, versioned standard with a validator and examples (after Phase C, when it has proved stable).
3. **An open benchmark for AI video pipelines.** No one measures these tools on the same task. A public, reproducible benchmark (cost per finished minute, time to first video, time and cost of a one-line edit, caption accuracy, loudness compliance, memory, Indian-language accuracy) would be cited by everyone, including the tools that lose. **This is where your profession is an advantage:** evaluation design is data science. We already have the first rows (our numbers and FilmCraft's on the same machine).
4. **Indian languages done properly.** Shaping, reading time, caption accuracy, voices. Hundreds of millions of creators, and every compared tool treats it as an afterthought.
5. **Agent-native and safe.** An agent can drive everything, and cannot overspend or leave the project folder. As agents do more of the work, the safe engine is the one enterprises and cautious creators allow.

## 3. Horizons after Phase H

Each has a goal, a signal that it is working, and a signal to stop or change.

### Horizon 1. Launch well (first 3 months after H)

- **Do:** one-line install; a gallery of 10 finished videos with their spec files and exact costs; a 60-second demo of "change one line"; Hindi and Marathi READMEs and demos; `SKILL.md` so Claude Code, Codex and others can use it in one line; release notes every two weeks.
- **Working if:** 1,000 stars and 20 outside issues in 90 days; at least 5 people post videos they made; one outside contributor merges a change. (Comparison, verified today: OpenMontage reached about 80,000 stars in 7 months, Lemo-Opuscar 15,000, FilmCraft 18,000 in 6 weeks. Those are outliers; 1,000 is a healthy start.)
- **Change course if:** under 200 stars and no outside videos after 90 days. Then the message or the first-run is wrong, not the engine. Interview the people who tried it.

### Horizon 2. Become the reference (months 3 to 12)

- **Do:** publish the spec as a standard with a validator; publish the benchmark with a leaderboard anyone can reproduce; write it up as a short paper or technical report; add the two or three providers users ask for most; ship the desktop app's second version from real feedback; a plugin registry where a voice, style or preset is one small file.
- **Working if:** another tool reads or writes the spec; the benchmark is cited by another project or an article; 10 regular contributors; the app is used weekly by people you have never spoken to.
- **Change course if:** nobody adopts the spec. Then keep it as our format and put the effort into the benchmark and the app.

### Horizon 3. Platform (year 2)

- **Do:** stable public Rust API and a C-compatible layer so other apps embed the engine; Windows and Linux at the same quality; real-time preview; collaboration through plain files and git rather than a server; verifiable provenance on export (content credentials) so platforms and viewers can trust what was made how; a long-form mode (courses, documentaries) on top of the segment cache.
- **Working if:** two other products ship with the engine inside; a company or a university team contributes engineers' time.
- **Change course if:** embedding requests do not come. Then stay a great application.

### Horizon 4. Institution (year 3 and beyond)

- **Do:** move the project to neutral governance (a foundation or a fiscal host), with a steering group and documented decision-making, so it does not depend on one person; a security response process; long-term-support releases.
- **Working if:** the project would survive you taking six months off.

## 4. What would make it a hit, and what would kill it

**Makes it more likely:**

- The first five minutes are delightful: install, one command, a real video, no key needed.
- The demo is one idea, shown in under a minute, that people have felt the lack of (the Adobe survey: creators abandon AI projects because one part cannot be changed without redoing the rest).
- Every claim is backed by a number anyone can reproduce. Trust compounds; hype does not.
- Contribution is a small file, not a code change.
- You show up consistently: a changelog every two weeks beats a big launch.

**Kills it:**

| Risk | Guard |
|---|---|
| Widening before the core is excellent | The master plan's order and scope list |
| One provider | Second provider in Phase C; capability data checked at start |
| A legal problem (licences, patents, platform rules, employer) | Section 0; `THIRD_PARTY_NOTICES`; lawyer review in Phase H |
| Burnout of a single maintainer | Small tasks, the ledger, any agent can continue; say no to scope |
| A larger project copies the idea | It will be copied if it is good. The benchmark, the spec and the community are what cannot be copied quickly |
| Being wrong about what creators want | Horizon 1's interviews; kill criteria above |
| Slop: a tool that mass-produces low-quality video | We never build autopilot posting; originality and source checks are part of the product |

## 5. What this can do for you personally

None of this needs a company, and all of it is yours to keep:

- **A public record of engineering judgement:** a tested engine, a plan others can follow, measured results. This is what senior roles and collaborators look for.
- **Authorship of a benchmark and a spec.** Evaluation work travels well in data science: reports, talks, possibly a paper.
- **A maintainer's network.** Contributors, users and other maintainers become collaborators and references.
- **Invitations.** Meetups, conference talks, podcasts and guest lectures come to people with a working project and numbers, especially for Indian-language AI.
- **Options later.** If your situation changes, a respected open-source project is the strongest starting point for a role at an AI company, a research position, a grant, or a company of your own. None of that has to be decided now.

All of it is subject to section 0.

## 6. Sustaining it without a company

Options that do not require you to own a business. **Check each against your employer's rules first.**

| Option | How it works | Money reaches you? |
|---|---|---|
| No money at all | Volunteer project; costs are your own API tests (about $10 so far in the plan) | No |
| Fiscal host (for example Open Collective, Software Freedom Conservancy, NumFOCUS-style hosts) | The host holds funds and pays project expenses (infrastructure, contractors) | No, unless you choose to be paid and are allowed to |
| Grants to the project | Open-source and public-interest technology funds, language-technology funds | To the host |
| Cloud and API credits | Providers give credits to open-source projects | No cash |
| A foundation later | Neutral ownership of the name and repository | No |

What to avoid without advice: personal sponsorship payments, consulting around the project, or anything that looks like a business.

## 7. Things to do early because they are cheap now and expensive later

These are small and fit inside existing tasks; they are already consistent with the master plan.

1. **Keep every measurement** in `docs/phases/` with the machine, date and method. They become the benchmark's first rows.
2. **Keep the spec format stable and documented.** Every change to it gets a version and a migration.
3. **Keep a public-quality changelog** from now (`CHANGELOG.md` at Phase A exit).
4. **Save the best outputs** with their spec and cost for the gallery (`samples/`, with your approval for each).
5. **Choose the real name before going public** and check it is free on GitHub, crates.io and as a domain. `brand.toml` makes the change one line.
6. **Keep the code free of anything from work.** Always.

## 8. The one-page summary

- We are not competing with model labs; we are the open engine above them.
- The league is FFmpeg, Blender, ComfyUI, Remotion: tools that became standards.
- Five bets: the build system, an open spec, an open benchmark, Indian languages, agent-safe design.
- Four horizons after release: launch, reference, platform, institution, each with numbers and a stop rule.
- For you: reputation, authorship, network and options, with no company needed.
- First, get your employer's written approval.
