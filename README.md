# VELEHO 3.0 — Cinder Gambit

A single-player arcane card game built in **Rust** with the **Bevy 0.20.1** engine. You are the *Oldest and Wisest* — the eldest wizard of the circle — facing three CPU rivals (Morvan, Selene and Azrael) in a duel of hidden wagers, pair magic, coerced gifts and rising cinders.

VELEHO 3.0 is a **radical rules reinvention** of the earlier prototype. It keeps the 54-card deck, the four wizards and the best-of-five match, but rebuilds the game around constant, meaningful decisions: a hand of four secret cards, 10 HP each, one card played per turn, and four competing roads to victory — pressure, defence, information and card advantage. Every card has a job; almost every turn asks you to weigh tempo against value, or certainty against risk.

![VELEHO 3.0 board](docs/shots/03_board_showcase.png)

More screenshots — menu, rules, targeting, black magic, Joker spells, Jack's Guess, the Reclaim return, Queen's Gaze reveal, a duel wager, Cursed Fireball targeting and a live three-projectile volley, live CPU Fireball frames, the round and match summaries, the discard viewer and a secret King's Gift in the chronicle — are in [`docs/shots/`](docs/shots/).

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

1. **Hover a card to inspect it** — hand cards pop to the top and enlarge; opponent mini cards zoom up into a readable preview. **Click a card in your hand** to select it; its spell and legal actions appear in the action panel on the right.
2. **Click a glowing opponent panel** (or one of the target buttons) to choose the target of a spell — or the second target of Cursed Fireball.
3. Follow the glowing prompts. Depending on the card you may choose:
   - a **rank to guess** (Jack's Guess),
   - a **card to wager** in a duel (yours and your rival's wagers reveal together),
   - a **card to steal** after Rogue's Heist reveals a rival's hand,
   - a **card to give** in a King's Gift,
   - a **card to put on the bottom of the deck** after Reclaim,
   - and simply **continue** after a Queen's Gaze reveal.
4. CPU wizards think for a moment, then their turns are replayed beat by beat with pop-ups, flying cards, projectiles, sounds and animated HP/ward bars.
5. When a round ends, the **ROUND COMPLETE** scoreboard appears — click **NEXT ROUND** for a fresh deal (everyone back to 10 HP, all wards and Rising Stakes reset). The match ends when someone reaches 3 round wins; after Round 5 the highest round-win total takes it (ties share the match). The top strip shows the current round, every wizard's round wins, deck and discard counts, the Rising Stakes and whether Cursed Queen has been discarded.
6. `Esc` cancels a selection, closes an overlay, pauses an unfolding CPU turn, or opens/closes the pause menu. The pause menu also has a **SOUND EFFECTS · ON/OFF** toggle.

### Feedback: sound, prompts and CPU turn replays

CPU turns are never invisible:

- **Turn banner** — a banner announces `MORVAN'S TURN` (or `YOUR TURN`) with a turn chime. Each rival has a slightly different thinking pause — bold Morvan acts quickly (1.65 s), patient Selene takes her time (2.05 s), Azrael is quick and unpredictable (1.55 s) — while the active wizard pulses in the arena.
- **Beat-by-beat replay** — the engine records a snapshot after every log entry. The UI replays each beat in order: the played card flies from its owner to the discard pile, a toast explains the action, the sound effect fires and the board updates only up to that beat. HP and Ward bars glide to their new values. Beats are paced at **142%** of the base hold time (`PACE = 1.42`), with a **0.28 s** breath between beats (`BEAT_GAP`) and a 0.26 s opening beat.
- **Floating toast cards** — the right side of the board is reserved for action toasts. There is **no backdrop panel** behind them: up to **four rounded toast cards** simply float over the board, newest at the **bottom** (`TOAST_TTL = 8.5 s`):
  - each toast is a real card with its own opaque tone-coloured background, rounded border, numbered kicker (`STEP 3/4 · FIRE DAMAGE`) and up to 150 characters of message;
  - a new toast slides **up into the bottom row** and shifts older toasts one row upward; when a fifth arrives, the top one is pushed off the top and fades;
  - older toasts stay **fully opaque and readable** for up to 8.5 seconds (or until four newer beats push them out);
  - the feed is driven by replay snapshots during CPU turns, so cards appear exactly when each beat resolves; the full round transcript remains in **CHRONICLE**.
- **Step-by-step clarity** — the bottom-right panel shows `CPU TURN · STEP 3 OF 4` with a pip per beat, and pulsing rings mark the **actor in gold** and the **target in red** for the whole beat.
- **Discard pile viewer** — the discard pile and its counter are a `DISCARD · VIEW` button. Clicking either opens a paged gallery of every discarded card, newest first, with card thumbnails, full names, pile position (`#15 · NEWEST`) and page controls. It pauses any unfolding CPU replay and reads the replay snapshot, so it also works mid-turn.
- **Projectile effects** — every card that affects players throws a colour-coded orb from the caster's hand to each wizard it touches: fiery orange for Fireball, Jack hits, Fool's Revenge and Fire Shield reflection; aqua for Ninth Wave (one projectile per rival); shadow violet for Black Magic (the self-cost and every chosen target); gold for duel challenges and the winner's bolt at the loser; cyan for wards and shields; green for Mending Bubble heals; blue for Stoke and Reclaim draws; and arcane violet for Queen's Gaze and King's Gift. Self-cast effects arc from the hand to the caster's own portrait, a failed Jack's Guess backfires from the target, and King's Gift sends one card-bolt each way. Each projectile lands just before its matching damage, heal or status beat.
- **Impact effects** — damage produces a floating `-2 HP` / `-3 HP` number, an expanding impact ring and a screen tint; eliminations add `ELIMINATED`, a crimson flash and a gong. Healing shows green `+4 HP`, new wards shimmer, duels reveal both wagers, and card draws, peeks, swaps, steals, deflections, guessed hits and misses all have their own pop-up title, tone and sound.
- **Your own actions** use the same feedback, sequenced quickly (pop-ups never stack on top of one another), while keeping the UI responsive. Input is only locked during a CPU replay; clicking a card then simply plays a soft "deny" tick.
- **Pausing** with `Esc`, **MENU**, **RULES** or **CHRONICLE** freezes the replay and the thinking timer exactly where they are. Wager, steal, gift, peek and bottom prompts wait until the last beat has finished.
- **22 procedural sound effects** cover clicks, page turns, card plays, draws, shuffles, spells, wards, fireballs, impacts, guesses, duels, eliminations, the Joker, swaps, peeks, turn bells and victory/defeat fanfares. All are synthesised from scratch by `tools/generate_sounds.py` — no sample packs. Mute them from the pause menu at any time (the setting lasts for the session).

On the web build, browsers block audio until the first user interaction; the first click on **BEGIN THE RITUAL** unlocks it.

### Readability: bigger type, less clutter

The interface keeps the readability pass from the previous iteration and adapts it to four-card hands:

- **Larger type everywhere** — `readable_size()` lifts the whole UI hierarchy. Rules body copy is 17.4 px on the 1600×1000 board; action panels, modals, buttons and opponent panels all use large, high-contrast labels.
- **Calmer board furniture** — Morvan and Azrael flank the arena on the left (440 px wide panels showing portrait, HP, status chips and their hand as 40×56 mini cards: face-up for cards you have **SEEN**, face-down back art for the rest, with a `HAND 4 · 1 SEEN` caption). Selene presides at the top centre. The centre holds the draw pile, the `DISCARD · VIEW` button and the round medallion. There is no cramped centre log; action messages float as toasts on the right and the full transcript lives in **CHRONICLE**.
- **Full-height overlapping hand (Hearthstone-style)** — your hand cards use the full 204 px height of the hand zone at the card art's 5:7 aspect (≈146×204 px) and overlap side-on as the hand grows, so even a six-to-eight-card hand keeps large cards. **Hovering any card brings it to the top and lifts it 28 px clear of the fan**, enlarges it slightly, and spreads the cards on either side 12 px outward so both neighbouring cards keep exposed edges and stay easy to move onto; clicking a playable card selects it. Cursed Queen shows a `CURSED` chip and cannot be selected.
- **Opponent card zoom** — the mini cards in rival hands are hoverable: pointing at any SEEN card (or card back) smoothly enlarges it to a readable 3× preview (≈120×168 px) above its neighbours, then shrinks it back when the pointer leaves. The enlarged card also draws in front of the panel's `HAND n · k SEEN` caption (the card row sits above the caption in the panel's local Z-order), so the text never crosses the preview. The preview stays inside the panel's draw order, so dialogs, backdrops and toasts still cover it.
- **Focused prompts** — duel wagers, heists and King's Gifts open card-picker modals that show your hand (or the target's revealed hand) as large clickable cards with strength or effect captions. Queen's Gaze lists the entire revealed hand with names. **Jack's Guess** puts every card you have seen in the target's hand in a dedicated panel as a large face-up card (88×123 px) that enlarges on hover, so you can read the cards you already know before choosing a rank.
- **Tracker strip** — shows the match score, deck count, discard count, Rising Stakes (`+N DMG`) and public Cursed Queen status (`HIDDEN` until it reaches the discard pile).
- **Mobile note** — the reflow above makes a landscape tablet usable and every control is a large tap target, but the board is still a fixed 1600×1000 landscape canvas. Phone-portrait play will need a dedicated narrow/reflowed layout (stacked panels and a card carousel), which is intentionally left for a later mobile pass.

Useful visual aids:

- A card you have seen in a rival's hand (**Queen's Gaze**, a **King's Gift** you gave, a **duel wager** they won and kept, a card you **stole** or a **Rogue's Heist** reveal) is shown face-up in their mini hand with a cyan border and counted in `SEEN`. It disappears when that card leaves their hand or when a hidden change makes observers lose track.
- Status chips: `3 WARD` (cyan), `FIRE SHIELD` (orange), `COURT WARD` (violet).
- Blue/cyan outlines mark selected targets; a crimson `TO BOTTOM` badge marks a card chosen for Reclaim. During CPU turns, a gold ring marks the acting wizard and a red ring marks the target.
- The **Duel wager** modal shows each card's strength (`STR 13`) and flags `CURSED QUEEN · STR 15 · CANNOT LOSE`.

---

## The rules of VELEHO 3.0 — Cinder Gambit

### The table

- **Four wizards, 10 HP each**, one human (You) against Morvan, Selene and Azrael. A best-of-five match of rounds; first to 3 round wins takes the match.
- **54-card deck**: 52 standard cards + 2 Jokers. Every round deals a fresh shuffle: **4 cards** to each wizard (you draw on your first turn like everyone else, so you begin with 5 and play down to 4).
- **Turn**: at the start of your turn **draw 1 card**, then **play 1 card** — or **2 cards as a pair ritual**. Then the next living wizard clockwise acts.
- **Card strength** (duels and effects): Cursed Queen (15) > Joker (14) > K (13) > Q (12) > J (11) > 10 > 9 > 8 > 7 > 6 > 5 > 4 > 3 > 2 > A (1). Suits never break ties. Strength is separate from what a card does as a spell.
- **Public information**: played and discarded cards are public (the discard pile is browsable). Hand contents are secret, except what you legitimately see. Hand **counts** are always visible.
- **Knockouts**: damage removes HP (Ward absorbs first); at 0 HP a wizard is out and their remaining hand goes to the discard pile. Last wizard standing wins the round. If everyone falls, nobody wins the round.

### Rising Stakes

When the draw deck runs out, shuffle the discard pile back into a new deck and the **Rising Stakes** rise by 1. Each Rising Stakes level adds **+1 to all card damage dealt to rivals** (Fireball, Ninth Wave, duels, Cursed Fireball, Lesser Evil, Jack hits, Fire Shield reflection). Self-damage costs and Fool's Revenge are never increased. The Age resets at the start of each round. It is the game's pressure clock: rounds always escalate and end.

### The cards

| Card | Strength | What it does |
| --- | --- | --- |
| **A · Fireball** | 1 | Deal **2 fire damage** to any rival. Unconditional pressure — but the worst card to wager in a duel. |
| **2 · Duel** | 2 | Challenge a rival. Each of you secretly wagers one card from hand; both reveal. Higher strength wins: the **loser discards their wager and takes 2 fire damage**; ties do nothing. The winner keeps their wager. Both wagers become public — the winner is known to hold theirs. |
| **3–7 · Stoke or Pair** | 3–7 | **Stoke**: discard it to draw 1 replacement. Or spend **two same-colour 3–7s** (or one 3–7 + a Joker) as a pair ritual. |
| **8 · Octet Ward** | 8 | Gain **3 Ward**. Ward absorbs damage from any source, 1 for 1, and stays until spent. |
| **9 · Ninth Wave** | 9 | Deal **1 fire damage to every rival** — or **2** if only one rival remains. Court Ward cannot stop it; Ward absorbs it. |
| **10 · Reclaim** | 10 | Draw **2** cards, then put **1** card from your hand on the bottom of the deck (hidden from rivals). Cursed Queen buried this way is safe. Grows your hand by one. |
| **J · Jack's Guess** | 11 | Name a rank against a rival (never Jack; Cursed Queen and Joker each need their own specific guess). **Hit**: they discard one copy and take **2 fire damage** (a discarded Cursed Queen triggers its curse). **Miss**: you take **1 fire damage** (Fool's Revenge). |
| **Q · Queen's Gaze** | 12 | Secretly view the target's **entire hand**; every card is marked SEEN for you until it leaves their hand. |
| **K · King's Gift** | 13 | You and the target each secretly choose one card from hand, then both are swapped. A safe way to pass Cursed Queen — or receive it. |
| **Cursed Queen (Q♠)** | 15 | **Cannot be played.** If it is ever discarded from your hand by an effect (Lesser Evil or a Jack's Guess), you are eliminated. Safe when bottomed with Reclaim, given in a King's Gift or stolen. May be wagered in a duel: it wins every duel and returns to your hand. |
| **Joker** | 14 | Wild. Play as **any spell** (Stoke, 2, 8, 9, 10, J, Q, K or A), or pair with any 3–7 as a 3-pip partner. Spent as a Joker. |

### Pair magic

A pair is formed from two 3–7 cards of the same colour: **Spades/Clubs = Black Magic**, **Hearts/Diamonds = Protection Magic**. With several low cards in hand, the pair automatically spends the **two lowest-pip literal cards** of that colour; a Joker fills in (counting as 3 pips) only when exactly one literal card of that colour is held. If you hold one black low, one red low and a Joker, both pair colours are available.

**Black Magic** (self-damage paid first; Ward absorbs it; the spell still resolves if the caster falls):

- **Cursed Fireball** — take 1 self-damage; deal **3 fire damage to each of two different rivals**.
- **Lesser Evil** — take self-damage by pip sum (6–8 → 1, 9–11 → 2, 12–14 → 3); one rival **discards their highest-strength card** (Cursed Queen's curse applies!) and takes **2 fire damage**.
- **Rogue's Heist** — take self-damage by pip sum; **look at a rival's whole hand and steal one card of your choice** into yours. You memorise their remaining hand; they learn which card you took.

**Protection Magic** (no self-damage):

- **Fire Shield** — the next time a rival's card would deal damage to you, prevent it and deal the same amount to that rival. Ends when triggered or at the start of your next turn.
- **Mending Bubble** — restore **4 HP** (up to 10).
- **Court Ward** — until the start of your next turn, rivals cannot target you with any card (duels, Fireball, Jack's Guess, Queen's Gaze, King's Gift, Lesser Evil, Rogue's Heist, Cursed Fireball). The Ninth Wave still hits everyone.

### How a round ends

Only two ways: one wizard left standing wins the round; or if everyone falls, nobody wins. There is no deck-exhaustion showdown — the Rising Stakes guarantees the round escalates to a finish. Every round resets HP to 10, clears wards and statuses, resets the Age and deals a fresh deck.

### Edge cases & clarifications

- **Ward absorbs any damage**: rival cards, self-damage costs (Cursed Fireball, Lesser Evil, Rogue's Heist), Fool's Revenge and reflected damage. Ward never expires on its own; it is simply spent.
- **Fire Shield** reflects damage from a rival's card, including a duel the shielded wizard loses and a Ninth Wave hit. It does **not** reflect your own self-damage costs or a failed Jack's Guess (Fool's Revenge). Reflected damage is not reflected again.
- **Self-damage timing**: costs are paid before the spell resolves; a Cursed Fireball or Lesser Evil paid for still resolves even if the caster collapses. Eliminations are checked at the end of the action for round-end purposes.
- **Cursed Queen**: never selectable. It has strength 15 and always wins a duel wager (ties impossible). Receiving it via King's Gift, Rogue's Heist, or any other move is safe; only being discarded by Lesser Evil or a right Jack's Guess triggers elimination. If a holder is knocked out by damage, Cursed Queen simply goes to the discard pile with the rest of their hand. The tracker only reveals whether Cursed Queen lies in the discard pile; otherwise it shows `HIDDEN` (deck or a hand, never leaked).
- **Empty hand**: if an action leaves you with no cards, you immediately draw one fresh card.
- **No legal play**: the PASS button only appears when nothing in hand can legally be played (e.g. holding only Cursed Queen). Playing any single 3–7 to Stoke, or a Joker as Stoke, is always legal.
- **Court Ward** blocks targeting even for Cursed Fireball and for spells that would help the target; the Ninth Wave (not targeted) still hits. **Fire Shield** and **Court Ward** cannot be stacked while already active; Mending Bubble can be cast at full HP (it simply heals 0).
- **Targets** must be alive and have cards in hand when the effect needs them (Duel, Jack's Guess, Queen's Gaze, King's Gift, Lesser Evil, Rogue's Heist). Fireball and Cursed Fireball can target empty-handed rivals.
- **Information**: duel wagers are public once revealed. Queen's Gaze is secret to the viewer. King's Gift and Rogue's Heist are private to the two participants (and a Rogue's Heist thief memorises the victim's remaining hand). When two CPU rivals act in secret, the chronicle says only that cards were exchanged/plundered/stolen — never which.

---

## Design notes: why Cinder Gambit is more fun

The previous ruleset simulated a drinking game closely: one or two cards in hand, many blank plays, instant eliminations from lucky guesses, and HP that rarely mattered. Cinder Gambit was designed from game-theoretic first principles around **meaningful choices under hidden information**:

- **Every turn offers 4–5 cards × targets.** Holding four cards and drawing one before playing one means you compare several real plans every turn instead of playing the only card you hold.
- **Four competing axes — no dominant card.** Pressure (Fireball, Ninth Wave, Cursed Fireball, Lesser Evil), defence (Ward, Fire Shield, Mending Bubble, Court Ward), information (Queen's Gaze, Jack's Guess, duel reveals) and card advantage (Reclaim, Stoke, Rogue's Heist) all convert into each other. Damage now has a visible price: pressure cards are low duel strengths (Ace = 1), utility cards are high ones (King = 13), so *which card you spend* is a trade-off between its spell and its value in a wager.
- **Duels are a simultaneous-move subgame.** Each side picks a wager in secret: sacrifice a weak card to lose little, or wager a champion to win 2 damage and strip a card. Against an expected sacrifice, a modest wager wins; against a champion, sacrifice. That pushes both players toward mixed strategies (the AI mixes "sacrifice lowest" with "fight with highest", weighted by health, wards and revealed cards). Because the winner's wager stays in hand **and is revealed**, winning with a King tells everyone you hold a King — an information leak you must price in.
- **Cursed Queen is a cursed asset.** It is the strongest wager (15, cannot lose a duel) but unplayable, clogs a hand slot, and is lethal if forced out by Lesser Evil or a well-informed Jack's Guess. You can bury it safely with Reclaim, dump it with a King's Gift, or have it stolen — each option costs tempo or information.
- **Jack's Guess is a priced bet, not a coin flip.** Hit = 2 damage + discard a named card; miss = 1 self-damage. Blind odds are around 25–30%, so guessing is only clearly profitable with information: from Queen's Gaze, a revealed duel wager, a card you gave away, a steal, or reading what an opponent kept. This creates a real information economy and makes Queen's Gaze and hand-reading exciting.
- **King's Gift is a hidden simultaneous gift exchange.** Both sides choose what to give: normally your worst card, unless you hold Cursed Queen — then the King is an escape hatch, and gifting into a suspected Cursed Queen holder is a trap.
- **Tempo vs. value with pair magic.** Low cards (3–7) are never dead: Stoke cycles them for a fresh card, or you can hold same-colour pairs for a high-impact ritual. Holding a pair costs you immediate options; cashing it in costs you two cards and (for Black Magic) HP — with pip sum deciding how much. Ward absorbing self-damage lets you plan around that risk.
- **Politics and finishing pressure.** Three rivals mean target choice matters: spread damage with Ninth Wave and Cursed Fireball, focus a leader with Lesser Evil, or finish a wounded wizard. Ward and healing create real defensive decisions; overkill and shields are visible. Rising Stakes turns stalled boards into an escalation race, so no round can drag.
- **Fair hidden information, real memory.** CPUs only know what they have genuinely seen (peeks, duel reveals, gifts, thefts, cards they gave) and maintain that memory per opponent. The human gets the same courtesy: SEEN mini-cards appear on rival panels and vanish when a card leaves that hand.

### Balance snapshot (AI self-play)

The engine includes an AI-only simulation test (240 complete games across seeds) and an ignored balance report you can run with:

```bash
cargo test balance_report -- --ignored --nocapture
```

At the time of writing, 300 simulated games produced: roughly even seat win totals across the four seats (74 / 83 / 68 / 75), an average round length of about 29 turns, Rising Stakes triggering in roughly 45% of rounds, about 2.6 duels per round, all three black spells and all three protection spells seeing regular use (Cursed Fireball 434, Lesser Evil 203, Rogue's Heist 120, Court Ward 215, Fire Shield 113, Mending Bubble 77), and zero stalled or everyone-fell games.

---

## From drinking game to Cinder Gambit

The earlier adaptation mapped drinks to 1 HP and kept the drinking game's card-by-card response tables. Cinder Gambit keeps the theme — fires, wards, the Cursed Queen, the Master Veleho Joker, English spell names — and rebuilds the mechanics for decision density:

| Old prototype | VELEHO 3.0 — Cinder Gambit |
| --- | --- |
| 5 HP, hand of 1–2 cards, most turns forced. | **10 HP, hand of 4**, draw 1 and play 1 (or a pair); 4–5 live options every turn. |
| Fireball triggered a rank-specific response table and replaced the target's hand card. | **Fireball** is clean 2 damage; **Duel (2)** is the hidden-wager contest with its own strategy. |
| 2 compared hidden cards for instant elimination. | 2 is a **simultaneous hidden-wager duel**: loser discards their wager and takes 2 damage; both wagers are revealed. |
| 3–7 had no spell when played alone. | 3–7 **Stoke** for a replacement, or hold pairs for Black / Protection Magic. |
| 8 immune to all spells; 9 forced if holding 3–7; 10 draw 2/return 2. | 8 **Octet Ward** (+3 Ward absorbs any damage); 9 **Ninth Wave** (hits every rival, 2 if one remains); 10 **Reclaim** (draw 2, bottom 1, grows hand). |
| Jack guess correct = instant elimination, wrong = nothing. | **Jack's Guess** is a priced bet: hit = discard named rank + 2 damage; miss = 1 self-damage. Cursed Queen and Joker need their own guesses. |
| Queen peeked one card; King swapped one card; hand size 1 made both trivial. | **Queen's Gaze** views the whole hand; **King's Gift** is a simultaneous secret swap of one card each. |
| Cursed Queen simply killed its player if played. | Cursed Queen **cannot be played**; it is a cursed duel trump — wins every wager, kills its holder only if forced out by an effect, safe to bottom/gift/steal. |
| Joker needed two discarded Aces or Cursed Queen to copy spells; Jacks recycled; end at 4 Aces + 2 Jokers in discard. | Joker simply **copies any spell** or pairs with a 3–7. No bookkeeping edges: rounds end by last wizard standing (or everyone falling), with **Rising Stakes** as the escalation clock. |
| 5-round match with HP barely mattering. | Best-of-five stays; 10 HP, 2–3 damage hits, healing, wards and Rising Stakes make every round a tense sprint with visible pressure. |

### Match format

- **Rounds**: each round is one complete ritual (fresh 54-card shuffle, 10 HP each, no wards or Rising Stakes, 4 cards dealt, you act first after drawing 1). Round winners are recorded; **first to 3 round wins** claims the best-of-five match.
- **Shared rounds**: a round is only shared when everyone falls (nobody earns a win); there is no other tie for a round.
- **Five-round fallback**: if five rounds are played and nobody reached 3, the wizard(s) with the most round wins take the match; if nobody won a round, the darkness wins. Tied totals share the match.
- **Fresh start**: **NEXT ROUND** deals the next round while preserving the score; **RESTART · NEW MATCH** and **NEW MATCH** wipe the series and begin at Round 1.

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
- **54 card faces + back (300×420)** — vellum-paper texture; a distinct frame colour for each suit; corner indices; vector-drawn suit pips; spell-name ribbons updated for the new rules (**DUEL · 2**, **WARD · 3**, **NINTH WAVE · 9**, **DRAW 2 · BOTTOM 1**, **CURSED QUEEN**, **GIFT · K**, plus FIREBALL, BLACK MAGIC · 3–7, PROTECTION · 3–7, GUESS · J, PEEK · Q and MASTER VELEHO · JOKER); arcane geometry for Aces; hand-drawn geometric court figures for Jacks, Queens, Kings and the two Jokers; a special oxblood-and-gold Cursed Queen design; and text-free, completely original face art. Black/red 3–7 cards have tinted magic circles and ribbons so pair potential is readable at a glance.
- **Four wizard portraits (180×180, circular alpha)** — the red-hatted player, green-hooded Morvan, silver-haired Selene with a crescent crown, and violet-hooded Azrael, each in a gold-ringed magic circle.
- All assets are supersampled 2× and downsampled with Lanczos.

### Fonts

Bundled under the SIL Open Font License (licence texts are in `assets/fonts/OFL-*.txt`):

- **Cinzel** and **Cinzel Decorative** — titles and headings (static Bold/Black instances were produced from the variable fonts with `fonttools`).
- **Cormorant Garamond** — body text, italics and UI copy (static Medium/SemiBold instances generated).
- **Alegreya Sans** — compact UI labels and log lines.

All card, spell and interface names are in English: Cursed Fireball, Lesser Evil, Rogue's Heist, Fire Shield, Mending Bubble, Court Ward, Fool's Revenge, Queen's Gaze, Cursed Queen, Master Veleho and the Oldest and Wisest as proper names.

---

## Procedural audio

All 22 sound effects in `assets/sounds/` are synthesised from scratch by [`tools/generate_sounds.py`](tools/generate_sounds.py) (NumPy + Python's standard `wave` module). No recordings or sample libraries are involved:

```bash
python3 tools/generate_sounds.py
```

Each cue is built from sine/noise oscillators, envelopes, FFT filters and additive bell partials, normalised and written as 16-bit mono 44.1 kHz WAV (~1.3 MB total):

- **UI & cards** — `click`, `page`, `card_play`, `draw`, `shuffle`, `swap`.
- **Magic** — `spell` (rising four-note shimmer), `ward` (glassy chord), `joker` (playful pitch-bent sparkles), `peek` (secretive high bell), `fireball` (air whoosh, crackle and a deep 0.36 s impact boom).
- **Combat** — `damage` (punchy thud + slap), `heavy` (heavy blow/deep boom), `eliminate` (inharmonic funeral gong with descending minor bells), `guess`, `guess_hit`, `guess_miss`.
- **Flow** — `turn_start`, `your_turn`, `victory` (major arpeggio and chord), `defeat` (dark gong + descending minor), `deny`.

The game mixes per-cue gains (for example, clicks are quiet at 0.55 while fireballs play at 0.86); the pause menu can mute everything instantly. Sprites and WAVs are committed, so neither Python script needs to run to build the game.

---

## Project layout

```
.
├── Cargo.toml / Cargo.lock
├── src/
│   ├── main.rs        Bevy app, window, schedules
│   ├── game.rs        VELEHO 3.0 rules engine + engine and AI-simulation tests
│   ├── ai.rs          CPU heuristics, personas, wager/gift/steal models, imperfect-information memory
│   ├── ui.rs          Bevy UI state, action dispatch, timers, board/menu rendering
│   ├── overlays.rs    Rules, pause, chronicle, discard viewer, spell choosers, guess/wager/steal/gift/reveal prompts, summaries
│   ├── rules.rs       Six pages of English rules copy
│   ├── presentation.rs  Sound cues, beat-by-beat CPU replay, pop-ups, toasts and FX animations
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
├── docs/shots/        23 captured screenshots from the built-in harness
└── README.md
```

### Architecture notes

- **`Game`** is a deterministic (seeded) rules engine with an effect queue and an `Await` state for the five places the human must act mid-effect: Reclaim bottoming, duel wager, Rogue's Heist steal, King's Gift give and Queen's Gaze reveal acknowledgement. Both the human UI and the CPU call the same public `play_*` / `submit_*` methods, so rules live in exactly one place.
- **Simultaneous choices** are committed before they are revealed: when one side is human, the CPU's wager or gift is chosen first and stored hidden in `Await`; the human's is submitted without either side seeing the other. Both reveal together on resolution.
- **AI information is fair**: each CPU keeps its own `AiMemory` of cards it has genuinely seen and remembers; memories are updated or cleared precisely when hands change, and never inspect hidden hands. The human gets an equivalent courtesy memory (`human_notes`) shown as SEEN mini-cards. The only time an AI reads a hand is when a card effect (Queen's Gaze, Rogue's Heist, peek) legitimately reveals it.
- **UI** is rebuilt on demand (state changes) from plain Bevy UI nodes on a persistent `RebuildLayer`; the background board and the transparent `FxLayer` above it never get despawned, so effects keep animating across beat changes. Buttons use Bevy 0.20's headless `ui_widgets::Button` + picking; an `Activate` observer calls the central `dispatch_action`, which can also be unit-tested without a real mouse.
- **Presentation** lives in `src/presentation.rs`. `Game::begin_log_capture` / `take_log_capture` optionally store a snapshot after every log entry (zero cost in normal engine/AI use). Each `LogEntry` can also carry structured `CardProjectile` hints (`from`, `to`, `ProjectileKind`) so the engine tells the board exactly which players a card affected instead of the UI guessing from prose. `build_beats` diffs consecutive snapshots to learn who played which public card, who lost or gained HP, who was eliminated and which wards appeared, and classifies each log line into a tone, kicker, hold time and sound cue. CPU turns queue those beats; human actions apply them with staggered delays. FX are plain Bevy UI nodes animated each frame (banner slides/fades, flying card images, colour-coded quadratic-arc projectiles launched from the caster's hand, expanding/focus rings, floating numbers, heal glows, screen tint/fade, HP/ward tweening). The **toast feed** (`update_toasts_system`) keeps four `ToastCard` entities (own opaque background/border, bottom-anchored newest-at-bottom) sliding toward their rows and pushed off the top.
- **Sound** cues are queued with delays in `UiState` and spawned as `AudioPlayer` + `PlaybackSettings::DESPAWN` by `play_sfx_system`; Audio assets are loaded once in `Sfx`. Tests run headlessly without the audio plugin.
- **Readability** — `ui::readable_size` normalises every label/button size so micro-copy cannot remain tiny; direct `TextFont` spawns (HP labels, action panel, thinking dots, banners, rules headings) were updated alongside. Copy was written short for `rules.rs`, `card_*` helpers, action panels, overlays and the toasts.
- **Match state** lives in `MatchState` on `UiState`: current round, per-wizard round wins, round history, decided flag and match winners. `UiState::record_round_if_needed` folds a finished `Game` into the series exactly once; `UiState::start_next_round` (driven by `Action::NextRound`) deals a fresh round while keeping the score (and is refused once the match is decided).
- **Tests** (52 passing, plus one ignored balance report):
  - 24 engine tests covering card strengths, pair detection and Joker substitution, Ward absorption and stacking, Ninth Wave scaling, all duel outcomes (win/lose/tie/Cursed Queen wager/human as attacker and defender), Jack guesses (hit, miss, Cursed Queen curse, Joker-vs-Queen distinction), Queen's Gaze with private AI memory, Reclaim and safe Cursed Queen bottoming, King's Gift (AI-vs-AI secrecy and human note updates, Cursed Queen dump), Rogue's Heist (human selection, AI theft, hidden AI-vs-AI logs), Lesser Evil's Cursed Queen punishment, Cursed Fireball self-KO resolution and Rising Stakes scaling, all Protection Magic effects and expiry, empty-hand safety, sole-survivor and everyone-fell endings, Joker copying every spell and pairing, projectile hints for every card effect and all nine Joker copies (including Fire Shield reflection and Fool's Revenge backfire), and a 240-game AI-only simulation asserting termination, card conservation, valid winners and HP bounds.
  - 23 UI tests: hand-fan geometry (full-height cards filling the width and overlapping when crowded, and hover spreading cards outward on both sides), plus 21 action-handler tests driving the real `dispatch_action` — card selection and play, targeting, Nine/Stoke/Eight, Reclaim bottoming, Jack's Guess, Joker copies, black and red pairs, human and AI-initiated duels, King's Gift with Cursed Queen, Queen's Gaze reveal, Rogue's Heist steal, Cursed Queen unselectability and PASS, best-of-five scoring (three-win, sweep, five-round fallback, new match), discard viewer paging, pause/rules navigation, and six complete games played through the real UI handlers.
  - 5 presentation tests: Fireball cast/damage/elimination beat classification with projectile propagation, duel projectile and heal beat classification, human dispatch sounds/FX without leaking snapshot buffers, full CPU-turn replay completion and input blocking during a replay.
  - `cargo check --target wasm32-unknown-unknown` also passes.

### Regenerating screenshots

The built-in harness is compiled only in debug builds and runs only when `VELEHO_AUTOSHOT=1`:

```bash
./scripts/screenshots.sh
# or: VELEHO_AUTOSHOT=1 cargo run
```

It cycles through 23 scenes (menu, rules overview, the showcase board with SEEN cards and wards, Fireball targeting, black magic choices, Joker spells, Jack's Guess, the pair magic rules page, chronicle, pause menu, match victory, quick-reference rules, the Reclaim return, a Queen's Gaze reveal, a duel wager, Cursed Fireball targeting, a fresh Round 1 banner, two live frames of a scripted Morvan Fireball turn — cast and impact — the Round 2 scoreboard, the discard-pile viewer and a hidden King's Gift in the chronicle, then a live three-projectile Cursed Fireball volley) and writes `docs/shots/*.png` via Bevy's `Screenshot` API, then exits. It is not included in release binaries.

| Rules overview | Showcase board |
| --- | --- |
| ![Rules overview](docs/shots/02_rules_overview.png) | ![Board showcase](docs/shots/03_board_showcase.png) |
| **Duel wager** | **Duel targeting / black magic** |
| ![Duel wager](docs/shots/15_duel_wager.png) | ![Black magic](docs/shots/05_black_magic_choices.png) |
| **Queen's Gaze reveal** | **Jack's Guess** |
| ![Queen's Gaze](docs/shots/14_queens_gaze_reveal.png) | ![Jack's Guess](docs/shots/07_jacks_guess.png) |
| **Reclaim return** | **CPU Fireball impact** |
| ![Reclaim](docs/shots/13_reclaim_return.png) | ![Fireball impact](docs/shots/19_cpu_fireball_impact.png) |
| **Round complete** | **Secret King's Gift in the chronicle** |
| ![Round complete](docs/shots/20_round_complete.png) | ![Secret exchange](docs/shots/22_secret_exchange.png) |
| **Cursed Fireball volley** | **CPU Fireball cast** |
| ![Cursed Fireball volley](docs/shots/23_cursed_fireball_volley.png) | ![Fireball cast](docs/shots/18_cpu_fireball_cast.png) |

---

## Credits & licence

- VELEHO 3.0 — Cinder Gambit is a rules reinvention of the earlier VELEHO 2.0 prototype, itself adapted from the Finnish drinking game; all card text, rules, code, generated art and synthesised sound effects in this repository were created for this project.
- Engine: [Bevy](https://bevyengine.org/) 0.20.1 (MIT/Apache-2.0).
- Fonts: Cinzel, Cinzel Decorative, Cormorant Garamond, Alegreya Sans (SIL Open Font License 1.1; see `assets/fonts/`).
- Code and generated assets in this repository: MIT.
