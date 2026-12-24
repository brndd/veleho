# VELEHO 2.0

A single-player arcane card game built in **Rust** with the **Bevy 0.20.1** engine. You are the *Wanhin Wiisain* — the oldest and wisest wizard — facing three CPU rivals (Morvan, Selene and Azrael) in a duel of hidden hands, guesses, Fireballs and shifting fortunes.

The rules are the Finnish **VELEHO 2.0** drinking game, translated into English and adapted so that **shots and fireballs cost hit points instead of alcohol** on a lean 5-HP scale. Every card, spell, status and ending condition from the original rules is implemented, and a full game is a **best-of-five match of rounds** — first wizard to three round wins takes the match.

![VELEHO 2.0 board](docs/shots/03_board_showcase.png)

More screenshots — menu, rules, target selection, black magic, Joker spells, Jack's guess, a Queen's Gaze reveal, Narri's revenge, the Ten's return, live CPU-turn pop-ups, the full chronicle and the final results — are in [`docs/shots/`](docs/shots/).

---

## Play it

```bash
# from the project root
cargo run
# or
./scripts/run.sh
# optimised build (compiles the release profile from scratch):
cargo run --release
```

On this development laptop the dev build is already compiled and runnable immediately without invoking Cargo:

```bash
./target/debug/veleho
```

The window opens at 1440×900 and can be resized freely. The 1600×1000 logical board scales to fit any window or screen aspect ratio; the interface is tuned for legibility on HiDPI laptop screens and landscape tablets.

### Controls

Everything is played with a mouse or touch:

1. **Click a card in your hand** to select it. Its spell and legal actions appear in the action panel on the right.
2. **Click a glowing opponent panel** (or one of the target buttons) to choose the target of a spell.
3. Follow the prompts — guess a hidden card, choose two cards to return to the bottom of the deck, or continue after a secret peek.
4. CPU wizards think for a moment, then their turns are replayed beat by beat with pop-ups, flying cards, sounds and animated HP bars (see below).
5. When a round ends, the **ROUND COMPLETE** scoreboard appears — click **NEXT ROUND** for a fresh deal (everyone back to 5 HP, wards cleared). The match ends when someone reaches 3 round wins; after Round 5, the highest round-win total takes it (ties share the match). The top strip under the title shows the current round and every wizard's round wins.
6. `Esc` cancels a selection, closes an overlay, pauses an unfolding CPU turn, or opens/closes the pause menu. The pause menu also has a **SOUND EFFECTS · ON/OFF** toggle.

### Feedback: sound, pop-ups and CPU turn replays

CPU turns used to happen invisibly between frames. Now the board walks through each turn in real time:

- **Turn banner** — a banner announces `MORVAN'S TURN` (or `YOUR TURN`) with a turn chime. Each rival has a slightly different thinking pause — bold Morvan acts quickly, patient Selene takes her time, Azrael is unpredictable — while the active wizard's dot pulses and the medallion shows animated `Scheming...` dots.
- **Beat-by-beat replay** — the engine records a snapshot after every log entry. The UI then replays each beat in order: the played card flies from the actor to the discard pile, a toast card explains the action, the sound effect fires, and the board updates only up to that beat. HP bars glide to their new values. Beats are paced at **155%** of the base hold time (`PACE = 1.55`), with a generous **0.32 s** breath between beats (`BEAT_GAP`), a 0.30 s opening beat, 0.24–0.32 s fades and slower thinking pauses (roughly 2.0–2.6 s per rival).
- **Vertical floating toasts** — the interface was rearranged to reserve a clear right-side area for action toasts (Morvan and Azrael now flank the arena on the left; the small round log in the centre was removed). There is **no backdrop panel** behind them: up to **four rounded toast cards** simply float over the board in that area, newest at the **bottom** (`TOAST_TTL = 8.5 s`):
  - each toast is a real card with its own opaque tone-coloured background, rounded border, numbered kicker (`STEP 3/6 · FIRE DAMAGE · SELENE`) and a three-line message (up to 150 characters — long enough for almost every engine log line without truncation);
  - a new toast slides **up into the bottom row** and shifts older toasts one row upward; when a fifth arrives, the top one is pushed off the top and fades;
  - older toasts stay **fully opaque and readable** for up to 8.5 seconds (or until four newer beats push them out);
  - the feed is driven by replay snapshots during CPU turns, so cards appear exactly when each beat resolves; the full round transcript remains in **CHRONICLE**.
- **Step-by-step clarity** — the bottom-right panel shows `CPU TURN · STEP 3 OF 6` with a pip for every beat, and soft pulsing rings mark the **actor in gold** and the **target in red** for the whole beat. Earlier beats remain readable in the feed beside the arena.
- **Discard pile viewer** — the discard pile and its counter are a button labelled `DISCARD · VIEW`. Clicking either opens a paged gallery of every discarded card, newest first, with card thumbnails, full names, pile position (`#15 · NEWEST`) and page controls. It pauses any unfolding CPU replay and reads the replay state, so it also works mid-turn.
- **Impact effects** — Fireballs visibly arc from caster to target before the damage beat lands. Damage produces a floating `-1 HP` / `-2 HP` number, an expanding impact ring and a screen tint; eliminations add `ELIMINATED`, a crimson flash and a gong. New wards get a cyan/hued ring and label; card draws, peeks, swaps, guesses, Tulikilpi deflections and resurrections of the Jacks all have their own pop-up title, tone and sound.
- **Your own actions** use the same feedback, sequenced quickly (pop-ups never stack on top of each other), while keeping the UI responsive. Input is only locked during a CPU replay; clicking a card then simply plays a soft "deny" tick.
- **Pausing** with `Esc`, **MENU**, **RULES** or **CHRONICLE** freezes the replay and the thinking timer exactly where they are. Pair/guess prompts and the end screen wait until the last beat has finished.
- **22 procedural sound effects** cover clicks, page turns, card plays, draws, shuffles, spells, wards, fireballs, impacts, guesses, eliminations, the Joker, swaps, peeks, turn bells and victory/defeat fanfares. All are synthesised from scratch by `tools/generate_sounds.py` — no sample packs. Mute them from the pause menu at any time (the setting lasts for the session).

On the web build, browsers block audio until the first user interaction; the first click on **BEGIN THE RITUAL** unlocks it.

### Readability: bigger type, fewer words

The first prototype tried to fit too much small print onto the board. The interface has had a full readability pass aimed at HiDPI laptop displays and smaller screens:

- **Larger type everywhere** — `readable_size()` lifts the whole UI hierarchy: micro-labels from ~9–11 px to ~14–16 px, body copy from ~15–16 px to ~18–20 px, button labels and headers by 2.4–3.4 px, and pop-up/banner text to ~22–34 px (logical board pixels). The useful side effect is that text stays legible when the board is scaled down.
- **Less reading** — every rules section was rewritten to short two-to-four-line cards (36 sections → ~130–190 characters each), card descriptions and pair blurbs cut to one or two sentences, action-panel prompts reduced to a single instruction, and tutorial paragraphs replaced by a few words. Rules body copy is now 20.6 px on the 1600×1000 board (about 18.5 px in a 1440×900 window, versus ~15.8 px before).
- **Calmer board furniture** — the tracker strip uses bigger pills and includes the live round/score; the right-side toast area replaces the cramped centre ticker and shows up to four full, readable floating toast cards at a time with no panel behind them (the full log stays in **CHRONICLE**); opponent names, HP labels, status chips, target ribbons, hand labels and the action panel all grew with their hit targets.
- **Modal re-layout** — spell choosers, Jack's Guess (bigger buttons), the chronicle (8 entries per page), pause menu, round summary and match summary have taller modals and larger buttons; the human panel, hand badges and tooltips were re-spaced so nothing clips.
- **Mobile note** — the reflow above makes a landscape tablet usable and every control is a large tap target, but the board is still a fixed 1600×1000 landscape canvas. Phone-portrait play will need a dedicated narrow/reflowed layout (stacked panels and a card carousel), which is intentionally left for a later mobile pass.

Useful visual aids:

- A card you have secretly seen (**Q**, Queen's Gaze, or a card you handed over in a swap) is shown face-up on that opponent's panel with a cyan **SEEN** badge until their hand changes.
- The tracker under the title shows the current round and every wizard's round wins, then Jacks recycled / played, Aces in the discard pile, Jokers in the discard pile, and where Pata Q is.
- The **floating toast cards** on the right keep the last four events visible (newest at the bottom; older ones scroll upward and off the top), so a message never vanishes before you have time to read it; the full current-round history is in **CHRONICLE**.
- Clicking the discard pile (or its `DISCARD · VIEW` counter) opens the complete discard list, newest first, 15 cards per page.
- Blue/cyan outlines mark selected targets; a crimson **TO BOTTOM** badge marks cards chosen for the Ten's return. During CPU turns, a gold ring marks the acting wizard and a red ring marks their target.

---

## What is implemented

- **Best-of-five match**: every game is a series of up to five rounds. Each round deals a fresh 54-card deck and restores all wizards to 5 HP with no wards; the first wizard to 3 round wins claims the match, with round-by-round scores, a between-rounds summary and a final series scoreboard. Tied round winners each earn a round win; rounds where everyone falls award none; after five rounds the highest round-win total wins (ties share the match).
- **Complete 54-card deck**: 52 standard cards + 2 Jokers, shuffled fresh for every round.
- **Every card rule**:
  - **2** — secret hand comparison; lower card drops; ties and Jokers leave both wizards safe; Pata Q counts highest. Only the two comparing wizards learn each other's cards (and remember them as SEEN / AI memory); if neither is you, the chronicle records only that a secret comparison happened — never the cards or whether it was a tie.
  - **3–7** — black magic (spades/clubs) and protection magic (hearts/diamonds) pairs, with a Joker allowed as the second card. Pip-sum self-damage is bucketed for the 5-HP scale: 6–8 pips → 1 HP, 9–11 → 2 HP, 12–13 → 3 HP (a Joker counts as 3 pips).
    - *Kirottu Fireball*, *Pikkupaha*, *Veijariheitto* (Rogue's Switch).
    - *Tulikilpi*, *Bubble Shield*, *Hovin turva*.
  - **8** — Octet Ward: immune to all opponent spells until the start of your next turn.
  - **9** — mandatory if your hand also holds a literal 3–7 card.
  - **10** — draw two cards, then choose two from your hand to place on the bottom of the deck. Returning Pata Q this way is safe.
  - **J** — Jack's Guess; no Jack guesses. Pata Q and Joker each need their own specific guess; *Tulikilpi* deflects the next Jack aimed at its owner.
  - **Q** — Queen's Gaze (secret peek, remembered as SEEN).
  - **Pata Q (Q♠)** — highest card; playing it eliminates you, and Pikkupaha or Musta surma can force it out. Returning it to the bottom of the deck with a 10 is safe.
  - **K** — swap your remaining hand card with the target's hand card.
  - **A** — Fireball, with all six response types: 2–10, J (*Narrin kosto*), Q (*Kuningattaren katse*), Pata Q (*Musta surma*), K (*Kruunun kilpi*), A/Joker (*Wastapallo*).
  - **Joker** — substitutes for a 3–7 in pair magic, or copies 2 / 8 / 10 / J / Q / K / A when unlocked by two discarded Aces or by holding Pata Q; immune to card comparisons; beats Kings, loses to Pata Q; in a Jack guess it only falls to a specific "Joker" guess.
- **All four ending conditions handled**:
  1. Only one wizard alive.
  2. Deck empty after the current action.
  3. All four physical Aces and both Jokers in the discard pile at the same time.
  4. (Edge case) Everyone falls — ends with no winner rather than hanging.
  - Final hands are compared; ties count as victories for everyone tied; surviving losers take the 2-HP shot (and can be knocked out by it, forfeiting their hand card).
- **Jacks recycle once per round** when all four have entered the discard pile; *Wastapallo* returns every physical Ace in the discard pile to the deck.
- **Three CPU rivals** with distinct personas (bold Morvan, patient Selene, unpredictable Azrael), imperfect information, memory of cards they have genuinely seen, and heuristic scoring for every legal play.
- **Built-in rules**: six pages of illustrated, English rules with the original Finnish spell names kept as flavour.
- **Procedural art and audio**: board, 54 card faces, card back and four portraits are generated by `tools/generate_assets.py`; all 22 sound effects are synthesised by `tools/generate_sounds.py` — no external art or sample packs.
- **Presentation layer**: animated pop-ups, card flights, projectiles, impact rings, floating damage, HP-bar tweening, round/turn banners, and a beat-by-beat CPU turn replay with configurable pauses.
- **Match scoreboard UI**: a live round/score pill in the tracker, a round-complete summary with per-wizard pips and round history, and a final match summary with series score, rounds-won lists and a NEW MATCH button.

| Menu | Rules |
| --- | --- |
| ![Menu](docs/shots/01_menu.png) | ![Rules](docs/shots/08_rules_pair_magic.png) |
| **Targeting a Fireball** | **Black magic choices** |
| ![Targeting](docs/shots/04_board_targeting.png) | ![Black magic](docs/shots/05_black_magic_choices.png) |
| **Joker spell chooser** | **Jack's Guess** |
| ![Joker](docs/shots/06_joker_spells.png) | ![Guess](docs/shots/07_jacks_guess.png) |
| **Ten's return** | **Round complete** |
| ![Ten](docs/shots/13_ten_return.png) | ![Round complete](docs/shots/20_round_complete.png) |
| **CPU turn: Fireball cast** | **CPU turn: Fireball impact** |
| ![CPU cast](docs/shots/18_cpu_fireball_cast.png) | ![CPU impact](docs/shots/19_cpu_fireball_impact.png) |
| **Best-of-five match victory** | **A fresh round banner** |
| ![Match victory](docs/shots/11_end_summary.png) | ![Round 1](docs/shots/17_fresh_game.png) |
| **Discard pile viewer** | **Secret comparison in the chronicle** |
| ![Discard pile](docs/shots/21_discard_pile.png) | ![Secret comparison](docs/shots/22_secret_comparison.png) |

---

## From drinking game to hit points

The original game is a drinking game. This version keeps every card effect, but replaces drinks with **5 HP** per wizard — low enough that a Fireball is a real threat and a round is a tense sprint:

| Original rule | Video-game adaptation (5-HP scale) |
| --- | --- |
| Drink a Fireball | Take **1 fire damage** (1 HP). |
| Drink two Fireballs | Take **2 fire damage** (2 HP). |
| Kirottu Fireball caster drinks a Fireball | Caster takes **1 damage**, then both Fireballs resolve. |
| Pikkupaha / Veijariheitto: drink the pip sum | Caster takes **1–3 fire damage** from the pair's pip sum: 6–8 pips → 1 HP, 9–11 → 2 HP, 12–13 → 3 HP. A Joker substituting in a pair counts as **3 pips**. Dark magic stays risky without being automatic suicide at 5 HP. |
| Reach 0 HP | Burned out — eliminated immediately. |
| Losers drink a shot at the end | Each surviving loser takes a **2-HP shot** after the final hand comparison. A loser at 1–2 HP collapses and is out cold. |
| Card eliminations (wrong guess, Pata Q, 2 comparison, Wastapallo, Musta surma, etc.) | Unchanged — they eliminate regardless of HP. |

Damage in a Fireball response is applied before its follow-up (revenge guess, gaze, Crown's Shield gift). If the damage knocks the target out, the follow-up does not happen. Self-damage from a black-magic spell happens first, but a spell already paid for still finishes resolving even if the caster collapses. A wizard knocked out by the loser's shot at the end of a round forfeits their hand card too (it moves to the discard pile), so fallen wizards never hold cards.

### Match format

- **Rounds**: each round is one complete ritual (fresh 54-card shuffle, 5 HP for everyone, no wards, one starting card each, You go first). Round winners are recorded; **first to 3 round wins** claims the best-of-five match.
- **Tied round winners**: if deck exhaustion or ritual completion produces a tie for the highest surviving hand card, every tied wizard earns a round win. If multiple wizards reach 3 together, they share the match.
- **No winner**: if everyone falls in a round, nobody earns a round win.
- **Five-round fallback**: if five rounds are played and nobody reached 3, the wizard(s) with the most round wins take the match; if nobody won a round at all, the darkness wins.
- **Fresh start**: **NEXT ROUND** deals the next round while preserving the score; **RESTART · NEW MATCH** and **NEW MATCH** wipe the series and begin at Round 1.

### Rule clarifications & creative rulings

Where the written rules left room for interpretation, these are the choices made in the engine (all are stated in the in-game rules):

- **Card strength**: Pata Q (15) > Joker (14) > K (13) > Q (12) > J (11) > 10 … 2 > A (1). Suits do not break ties, except that Q♠ is the unique Pata Q.
- **Joker, Pata Q and Jack's Guess**: the Joker needs its own specific **Joker** guess, and Pata Q needs its own **Pata Q** guess; a rank guess or the other special guess does not catch them. A Jack can never be guessed.
- **Secret comparisons (2)**: only the caster and target see both compared cards. If you are one of them, the pop-up, chronicle and log show both cards and update the rival's SEEN badge; if two CPU rivals compare, the chronicle only says they compared hand cards in secret (a resulting elimination is still public, without naming either card). The two CPU participants remember each other's card privately through their own AI memory.
- **Joker as a copied Ten**: draws two and returns two exactly like a real 10. A copied Jack uses the normal Guess prompt (including the separate Joker and Pata Q guesses). The Joker is discarded as a Joker, never as an Ace, even when it copies Ace.
- **Joker eligibility** counts physical Aces *currently in the discard pile this round*. A *Wastapallo* that returns Aces can temporarily make the Joker dormant again. Holding Pata Q alongside the Joker always unlocks it.
- **Joker's pip value** as a pair substitute is 3, keeping Pikkupaha and Veijariheitto affordable.
- **Pata Q's curse**: playing Pata Q, losing it to Pikkupaha, or holding it when hit by a Fireball (Musta surma) eliminates its holder. Returning it to the bottom of the deck with a 10 is **safe**, as are receiving it via a swap or *Kruunun kilpi* gift and viewing it with a Queen.
- **Jacks**: any Jack that enters the discard pile counts toward the one-time-per-round recycle of all four Jacks.
- **Black magic targets**: *Kirottu Fireball* and *Veijariheitto* require two different valid targets; *Pikkupaha* requires one. If there are not enough valid targets, the spell cannot be chosen. Court Ward only blocks face-card spells (J/Q/K), not black magic or Fireballs.
- **Status timing**: 8 Ward and Hovin turva expire at the start of the owner's next turn; Tulikilpi waits until it deflects a Jack and is then consumed; Bubble Shield lasts the rest of the round. A ward you already hold cannot be stacked. All wards are cleared when the next round begins.
- **Safety valve**: if a wizard has no safe legal play other than self-destructing with Pata Q, a **Pass** action appears (used extremely rarely).
- **Memory aid**: cards the human has seen are marked SEEN on the rival's panel until that rival's hand changes. This replaces pen-and-paper memory, not hidden information.

---

## Cross-platform graphics

Everything is rendered through **Bevy UI** (2D quads, text and PNG images) — no 3D and no custom shaders. Sound effects use Bevy's built-in audio plugin (`bevy_audio` + WAV decoding), which plays through ALSA/PipeWire on Linux, CoreAudio on macOS, WASAPI on Windows and the Web Audio API on the web. That keeps the game portable to desktop, browsers (WebGL2) and mobile (touch input = UI interactions).

- **Desktop** — Linux (X11 / XWayland), Windows and macOS via the standard Bevy/winit backend.
- **Web** — `webgl2` feature enabled; **single-threaded** execution so no `SharedArrayBuffer`, COOP/COEP headers or nightly Rust are required.
- **Mobile** — the UI scales from a fixed 1600×1000 logical board; touch works through Bevy's standard UI interaction. Landscape orientation is recommended.

### Platform status

| Target | Status |
| --- | --- |
| Linux desktop (dev build) | **Built, tested and played interactively** on this machine. |
| Windows / macOS desktop | Same Bevy code path; not built on this laptop. |
| Web (WebAssembly + WebGL2) | **`cargo check --target wasm32-unknown-unknown` passes.** Bundle script and custom `index.html` are included; `wasm-bindgen-cli` was not installed here, so the final web bundle was not produced. |
| Android / iOS | Bevy UI/touch-ready code with a procedural asset set and the larger, shorter-copy UI; use `cargo-mobile2` (outlined below). Not packaged on this laptop; phone portrait layout not yet built. |

> Environment note: on the development laptop, the Intel Vulkan driver under XWayland occasionally stalls its swapchain while an external screen-capture tool is used. The game logic and UI are unaffected; if you hit a static window on a similar Intel/XWayland setup, try another GPU backend (e.g. `WGPU_BACKEND=gl`) or the web build.

### Build & run (desktop)

Requirements: Rust toolchain (tested with 1.101; Bevy 0.20.1), C compiler, `pkg-config`, X11 development packages (`libX11`, `libxkbcommon`, `libXcursor`, `libXi`, `libXrandr`) and ALSA development files for Bevy's audio backend:

```bash
# Fedora
sudo dnf install alsa-lib-devel
# Debian / Ubuntu
sudo apt-get install libasound2-dev
```

No udev/gamepad development package is needed (gamepad support is disabled).

```bash
cargo run --release
cargo test
```

The `dev` profile compiles dependencies at `opt-level = 3` for a responsive debug build, while the game itself stays quick to recompile. The `release` profile uses size optimisation and thin LTO.

The asset root is resolved automatically:
- native dev builds find the project's `assets/` folder even when launched from elsewhere;
- packaged builds use `assets/` next to the executable (copy/ship the folder with the binary).

### Build for the web

Requirements:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130   # matches Cargo.lock
# optional but recommended: binaryen (wasm-opt)
```

Then:

```bash
./scripts/build_web.sh
python3 -m http.server 8080 --directory dist
# open http://localhost:8080
```

`dist/` will contain `index.html`, `veleho.js`, `veleho_bg.wasm`, `veleho_bg.wasm.d.ts` (not needed at runtime) and the `assets/` folder. The page renders into `#veleho-canvas`, shows a themed loading screen, and scales to the full browser viewport. The game defaults to a 1440×900 window; in a browser the canvas fills the page and the board letterboxes cleanly on any aspect ratio.

### Build for mobile

The codebase is a normal Bevy application with assets under `assets/`, so it can be wrapped with [cargo-mobile2](https://github.com/tauri-apps/cargo-mobile2):

```bash
cargo install cargo-mobile2
cargo mobile init          # choose Android / iOS targets
cargo android run          # or: cargo ios run
```

Notes:
- Use landscape orientation. The 1600×1000 board scales to the device viewport; the larger type and shorter copy help on tablets, while phone portrait still needs a dedicated reflow layout.
- Keep `assets/generated/` and `assets/fonts/` bundled with the app (cargo-mobile2 copies `assets/` resources automatically when configured as a Bevy app).
- On Android make sure the asset pack / resource copy step includes `assets/gui` / `assets` as required by your cargo-mobile2 template; the runtime path is simply `assets`.
- No touch gestures beyond taps are needed; all buttons and cards are generous Bevy UI hit targets.

---

## Procedural art

Every bitmap in `assets/generated/` is produced by [`tools/generate_assets.py`](tools/generate_assets.py) using **Pillow + NumPy** (no external artwork or texture packs):

```bash
python3 tools/generate_assets.py               # board + 54 cards + card back + 4 portraits
python3 tools/generate_assets.py --only board
python3 tools/generate_assets.py --only cards
python3 tools/generate_assets.py --only portraits
```

What it draws:

- **Board (1600×1000)** — midnight starfield and gold filigree frame; a procedurally textured parchment sheet with burns, stains and fibres; the reference-inspired layout with an arcane sigil in the middle, wizard hats (crimson and blue), goblets, fire and mana potions, candles on grimoires, an open spellbook, crystals, a skull, and a hand-labelled "FIREBALL / MANA TONIC" bottle with two tiny flaming glasses; ornamental corner flourishes around the arena.
- **54 card faces + back (300×420)** — vellum-paper texture; a distinct frame colour for each suit; corner indices; vector-drawn suit pips; spell-name ribbons; arcane geometry for Aces; hand-drawn geometric court figures for Jacks, Queens, Kings and the two Jokers; a special oxblood-and-gold **Pata Q** design; and text-free, completely original face art. Black/red 3–7 cards have tinted magic circles and ribbons ("BLACK MAGIC · 3" / "PROTECTION · 5") to make pair potential readable at a glance.
- **Four wizard portraits (180×180, circular alpha)** — the red-hatted player, green-hooded Morvan, silver-haired Selene with a crescent crown, and violet-hooded Azrael, each in a gold-ringed magic circle.
- All assets are supersampled 2× and downsampled with Lanczos.

### Fonts

Bundled under the SIL Open Font License (licence texts are in `assets/fonts/OFL-*.txt`):

- **Cinzel** and **Cinzel Decorative** — titles and headings (static Bold/Black instances were produced from the variable fonts with `fonttools`).
- **Cormorant Garamond** — body text, italics and UI copy (static Medium/SemiBold instances generated).
- **Alegreya Sans** — compact UI labels and log lines.

All spellings use English; original Finnish spell names (Kirottu Fireball, Pikkupaha, Veijariheitto, Tulikilpi, Hovin turva, Wastapallo, Narrin kosto, Kuningattaren katse, Kruunun kilpi, Musta surma) are preserved as proper names.

---

## Procedural audio

All 22 sound effects in `assets/sounds/` are synthesised from scratch by [`tools/generate_sounds.py`](tools/generate_sounds.py) (NumPy + Python's standard `wave` module). No recordings or sample libraries are involved:

```bash
python3 tools/generate_sounds.py
```

Each cue is built from sine/noise oscillators, envelopes, FFT filters and additive bell partials, normalised and written as 16-bit mono 44.1 kHz WAV (~1.3 MB total):

- **UI & cards** — `click`, `page`, `card_play`, `draw`, `shuffle`, `swap`.
- **Magic** — `spell` (rising four-note shimmer), `ward` (glassy chord), `joker` (playful pitch-bent sparkles), `peek` (secretive high bell), `fireball` (air whoosh, crackle and a deep 0.36 s impact boom).
- **Combat** — `damage` (punchy thud + slap), `heavy` (two-point/deep boom), `eliminate` (inharmonic funeral gong with descending minor bells), `guess`, `guess_hit`, `guess_miss`.
- **Flow** — `turn_start`, `your_turn`, `victory` (major arpeggio and chord), `defeat` (dark gong + descending minor), `deny`.

The game mixes per-cue gains (for example, clicks are quiet at 0.55 while fireballs play at 0.86); the pause menu can mute everything instantly. Sprites and WAVs are committed, so neither Python script needs to run to build the game.

---

## Project layout

```
.
├── Cargo.toml / Cargo.lock
├── src/
│   ├── main.rs        Bevy app, window, schedules
│   ├── game.rs        Rules engine + 250-game AI simulation test (all cards, queue, ends)
│   ├── ai.rs          CPU heuristics, personas, imperfect-information memory
│   ├── ui.rs          Bevy UI state, action dispatch, timers, board/menu rendering
│   ├── overlays.rs    Rules, pause, chronicle, spell choosers, guess/peek prompts, end screen
│   ├── rules.rs       Six pages of English rules copy
│   ├── presentation.rs  Sound cues, beat-by-beat CPU replay, pop-ups and FX animations
│   └── devshot.rs     Debug-only screenshot harness (not in release builds)
├── assets/
│   ├── generated/     board, 54 cards, card back, 4 portraits
│   ├── sounds/        22 procedurally synthesised WAV sound effects
│   └── fonts/         OFL fonts and licences
├── tools/
│   ├── generate_assets.py   procedural board, cards and portraits
│   └── generate_sounds.py   procedural sound effects
├── web/index.html     WebGL2 canvas host + loading screen
├── scripts/           run.sh, build_web.sh, screenshots.sh
├── docs/shots/        22 captured screenshots from the built-in harness
└── README.md
```

### Architecture notes

- **`Game`** is a deterministic (seeded) rules engine with an effect queue and a small `Await` state for the three places the human must act mid-effect: Ten's bottom selection, a Queen's Gaze reveal acknowledgement, and Narri's revenge guess. Both the human UI and the CPU call the same public `play_*` methods, so rules live in exactly one place.
- **AI information is fair**: each CPU keeps its own `AiMemory` of cards it has genuinely seen; memories are erased whenever that hand changes. CPUs never inspect hidden cards. The human gets an equivalent courtesy memory (`human_notes`) shown as SEEN badges.
- **UI** is rebuilt on demand (state changes) from plain Bevy UI nodes on a persistent `RebuildLayer`; the background board and the transparent `FxLayer` above it never get despawned, so effects keep animating across beat changes. Buttons use Bevy 0.20's headless `ui_widgets::Button` + picking; an `Activate` observer calls the central `dispatch_action`, which can also be unit-tested without a real mouse.
- **Presentation** lives in `src/presentation.rs`. `Game::begin_log_capture` / `take_log_capture` optionally store a snapshot after every log entry (zero cost in normal engine/AI use). `build_beats` diffs consecutive snapshots to learn who played which public card, who lost HP, who was eliminated, and which wards appeared, and classifies each log line into a tone, kicker, hold time and sound cue. CPU turns queue those beats; human actions apply them with staggered delays. FX are plain Bevy UI nodes animated each frame (banner slides/fades, flying card images, quadratic-arc Fireball projectile, expanding/focus rings, floating numbers, screen tint/fade, HP-bar tweening). The **toast feed** is a dedicated system (`update_toasts_system`): `ToastCard` entities carry a sequence number, TTL and their own opaque background/border, float with no backdrop in four vertical slots on the right (anchored bottom-up, newest at the bottom), slide toward their row each frame, fade in when born and slide off the top/fade out when expired or evicted.
- **Sound** cues are queued with delays in `UiState` and spawned as `AudioPlayer` + `PlaybackSettings::DESPAWN` by `play_sfx_system`; Audio assets are loaded once in `Sfx`. Tests run headlessly without the audio plugin.
- **Readability** — `ui::readable_size` normalises every label/button size so micro-copy cannot remain tiny; direct `TextFont` spawns (HP labels, toast area, thinking dots, banners, rules headings) were updated alongside. Copy was shortened in `rules.rs`, `card_*` helpers, action panels, overlays and the tracker/feed.
- **Match state** lives in `MatchState` on `UiState`: current round, per-wizard round wins, round history, decided flag and match winners. `UiState::record_round_if_needed` folds a finished `Game` into the series exactly once; `action_next_round`/`start_next_round` deal a fresh round while keeping the score (and are refused once the match is decided).
- **Tests** (55 at the time of writing):
  - 32 engine tests covering every card, pairing, Joker clause, Fireball response, Wastapallo, Jacks recycle, all end conditions, Pata Q, wards and timing, including 250 full CPU-only simulations asserting termination, card conservation, valid winners and HP bounds. Dedicated tests cover specific Joker guesses, safe Pata Q bottoming and secret CPU-vs-CPU comparisons (including private AI memory). The 5-HP simulation also guards the end-of-round loser's-shot knockout, which forfeits the fallen loser's hand card.
  - 19 UI-action tests, including playing complete games through the real `dispatch_action` handlers (selection, targets, guess overlays, Joker copy, pairs, bottom selection, peeks, revenge prompts and pause/rules navigation), best-of-five scoring and the discard-pile overlay with paging.
  - 4 presentation tests: beat classification of a Fireball cast/damage/elimination, sound/FX scheduling from a human dispatch without leaking snapshot buffers, a full replay of a CPU turn through the presentation state machine, and input blocking + pause during a replay.
  - `cargo check --target wasm32-unknown-unknown` also passes.

### Regenerating screenshots

The built-in harness is compiled only in debug builds and runs only when `VELEHO_AUTOSHOT=1`:

```bash
./scripts/screenshots.sh
# or: VELEHO_AUTOSHOT=1 cargo run
```

It cycles through 22 scenes (menu, rules, curated board states, targeting, modals, Ten's return, a Queen's Gaze reveal, Narri's revenge, pause, the final match summary, a fresh Round 1 banner, two live frames of a scripted Morvan Fireball turn — cast and impact — the Round 2 scoreboard, the discard-pile viewer and a CPU-vs-CPU secret comparison shown in the chronicle) and writes `docs/shots/*.png` via Bevy's `Screenshot` API, then exits. It is not included in release binaries.

---

## Credits & licence

- Game rules adapted from the Finnish **VELEHO 2.0** drinking game; all card text, English rules adaptation, code, generated art and synthesised sound effects in this repository were created for this prototype.
- Engine: [Bevy](https://bevyengine.org/) 0.20.1 (MIT/Apache-2.0).
- Fonts: Cinzel, Cinzel Decorative, Cormorant Garamond, Alegreya Sans (SIL Open Font License 1.1; see `assets/fonts/`).
- Code and generated assets in this repository: MIT.
