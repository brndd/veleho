# VELEHO 3.0 — Cinder Gambit

A single-player arcane card game built in **Rust** with the **Bevy 0.20.1** engine. You are the *Oldest and Wisest* — the eldest wizard of the circle — facing three CPU rivals (Morvan, Selene and Azrael) in a duel of hidden wagers, unique court cards, forced edicts, pair magic and rising cinders.

VELEHO 3.0 is a **radical rules reinvention** of the earlier prototype, now built around a full **Court of twelve unique face cards**. It keeps the 54-card deck, the four wizards and the best-of-five match, but rebuilds the game around constant, meaningful decisions: a hand of four secret cards, 10 HP each, one card played per turn, and four competing roads to victory — pressure, defence, information and card advantage. Every card has a job; every Jack, Queen and King has its own name and its own verb.

![VELEHO 3.0 board](docs/shots/03_board_showcase.png)

More screenshots — menu, rules, targeting, the inline pair-selection mode with pip previews, black and protection magic spell choices, Joker spells, Jack's Guess, Queen's Command, King's Hex at the table, the Reclaim return, Queen's Gaze reveal, a duel wager, Cursed Fireball targeting and a live three-projectile volley, live CPU Fireball frames, the round and match summaries, the discard viewer and a secret King's Gift in the chronicle — are in [`docs/shots/`](docs/shots/).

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

1. **Hover a card to inspect it** — hand cards pop to the top and enlarge; opponent mini cards zoom up into a readable preview. **Click a card in your hand** to select it; its spell and legal actions appear in the action panel on the right. A 3–7 can be **Stoked** once per turn: discard it, draw a replacement immediately, and keep your turn.
2. **Click a glowing opponent panel** (or one of the target buttons) to choose the target of a spell — or the second target of Cursed Fireball.
3. Follow the glowing prompts. Depending on the card you may choose:
   - **how to spend a pair** on Black or Protection Magic — select a 3–7 to see its three spells in the action panel, choose a spell, then click a highlighted partner card in your hand (ineligible cards dim; click the partner again to deselect it). The panel previews the exact numbers for the combined pip total (high pips power damage and protection; low pips reduce Black Magic self-damage) and CAST finalizes — or click a glowing rival directly for hostile Black Magic,
   - a **rank to guess** (Jack of Spades · Jack's Guess),
   - a **card to wager** in a duel (yours and your rival's wagers reveal together),
   - a **card to take** after Rogue's Heist or King's Ransom reveals a rival's hand,
   - a **card to give** in a King's Gift,
   - how to answer **Queen's Command** when a rival targets you — yield your highest card or take fire damage,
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
- **Projectile effects** — every card that affects players throws a colour-coded orb from the caster's hand to each wizard it touches: fiery orange for Fireball, Jack's Guess, Jack's Shakedown, King's Standard and Fire Shield reflection; aqua for Ninth Wave; shadow violet for Black Magic and King's Hex; gold for duel challenges and the winner's bolt at the loser; cyan for wards and shields (including King's Standard's Ward return); green for healing (Mending Bubble, Jack's Vow and Queen's Mercy — to the caster and each rival); blue for draws (Stoke, Reclaim, Jack's Windfall and King's Ransom's replacement); and arcane violet for Queen's Gaze, Queen's Command, King's Ransom and King's Gift. Self-cast effects arc from the hand to the caster's own portrait, a failed Jack's Guess backfires from the target, and King's Gift sends one card-bolt each way. Each projectile lands just before its matching damage, heal or status beat.
- **Impact effects** — damage produces a floating `-N HP` number, an expanding impact ring and a screen tint; eliminations add `ELIMINATED`, a crimson flash and a gong. Healing shows green `+N HP`, new wards shimmer, a `HEXED · +1 DMG` chip marks a King's Hex victim, duels reveal both wagers, and card draws, peeks, swaps, steals, ransoms, commands, deflections, guessed hits and misses all have their own pop-up title, tone and sound.
- **Your own actions** use the same feedback, sequenced quickly (pop-ups never stack on top of one another), while keeping the UI responsive. Input is only locked during a CPU replay; clicking a card then simply plays a soft "deny" tick.
- **Elimination fast-forward** — if you fall while rival wizards remain, the rest of the round resolves immediately to its winner; only the action that eliminated you is replayed (with its animation), and the remaining turns go straight into the chronicle and final score. The end screen waits until the last effect animation has finished, so a winning spell is never cut off.
- **Pausing** with `Esc`, **MENU**, **RULES** or **CHRONICLE** freezes the replay and the thinking timer exactly where they are. Wager, steal/ransom, gift, Command, peek and bottom prompts wait until the last beat has finished.
- **22 procedural sound effects** cover clicks, page turns, card plays, draws, shuffles, spells, wards, fireballs, impacts, guesses, duels, eliminations, the Joker, swaps, peeks, turn bells and victory/defeat fanfares. All are synthesised from scratch by `tools/generate_sounds.py` — no sample packs. Mute them from the pause menu at any time (the setting lasts for the session).

On the web build, browsers block audio until the first user interaction; the first click on **BEGIN THE RITUAL** unlocks it.

### Readability: bigger type, less clutter

The interface keeps the readability pass from the previous iteration and adapts it to four-card hands:

- **Larger type everywhere** — `readable_size()` lifts the whole UI hierarchy. Rules body copy is 17.4 px on the 1600×1000 board; action panels, modals, buttons and opponent panels all use large, high-contrast labels.
- **Calmer board furniture** — Morvan and Azrael flank the arena on the left (440 px wide panels showing portrait, HP, status chips and their hand as 40×56 mini cards: face-up for cards you have **SEEN**, face-down back art for the rest, with a `HAND 4 · 1 SEEN` caption). Selene presides at the top centre. The centre holds the draw pile, the `DISCARD · VIEW` button and the round medallion. There is no cramped centre log; action messages float as toasts on the right and the full transcript lives in **CHRONICLE**.
- **Full-height overlapping hand (Hearthstone-style)** — your hand cards use the full 204 px height of the hand zone at the card art's 5:7 aspect (≈146×204 px) and overlap side-on as the hand grows, so even a six-to-eight-card hand keeps large cards. **Hovering any card brings it to the top and lifts it 28 px clear of the fan**, enlarges it slightly, and spreads the cards on either side 12 px outward so both neighbouring cards keep exposed edges and stay easy to move onto; clicking a playable card selects it. Cursed Queen shows a `CURSED` chip and cannot be selected. In **pair selection mode** the chosen 3–7 sits 26 px above the fan with a `SPELL` badge, the selected partner gets a `PAIR` badge, eligible partners stay bright, and ineligible cards dim and cannot be clicked.
- **Opponent card zoom** — the mini cards in rival hands are hoverable: pointing at any SEEN card (or card back) smoothly enlarges it to a readable 3× preview (≈120×168 px) above its neighbours, then shrinks it back when the pointer leaves. The enlarged card also draws in front of the panel's `HAND n · k SEEN` caption (the card row sits above the caption in the panel's local Z-order), so the text never crosses the preview. The preview stays inside the panel's draw order, so dialogs, backdrops and toasts still cover it.
- **Focused prompts** — duel wagers, heists, King's Ransoms and King's Gifts open card-picker modals that show your hand (or the target's revealed hand) as large clickable cards with strength or effect captions. Queen's Gaze lists the entire revealed hand with names. **Jack's Guess** puts every card you have seen in the target's hand in a dedicated panel as a large face-up card (88×123 px) that enlarges on hover, so you can read the cards you already know before choosing a rank. **Queen's Command** targeting you opens an edict modal showing your highest card beside the two prices: yield it, or refuse and take the fire damage (with an explicit warning if that card is Cursed Queen).
- **Tracker strip** — shows the match score, deck count, discard count, Rising Stakes (`+N DMG`) and public Cursed Queen status (`HIDDEN` until it reaches the discard pile).
- **Mobile note** — the reflow above makes a landscape tablet usable and every control is a large tap target, but the board is still a fixed 1600×1000 landscape canvas. Phone-portrait play will need a dedicated narrow/reflowed layout (stacked panels and a card carousel), which is intentionally left for a later mobile pass.

Useful visual aids:

- A card you have seen in a rival's hand (**Queen's Gaze**, **King's Ransom**, a **King's Gift** you gave, a **duel wager** they won and kept, a card you **stole** or a **Rogue's Heist** reveal) is shown face-up in their mini hand with a cyan border and counted in `SEEN`. It disappears when that card leaves their hand or when a hidden change makes observers lose track.
- Status chips: `HEXED · +1 DMG` (violet), `3 WARD` (cyan), `FIRE SHIELD` (orange), `COURT WARD` (violet).
- Blue/cyan outlines mark selected targets; a crimson `TO BOTTOM` badge marks a card chosen for Reclaim. During pair selection, the lifted 3–7 (`SPELL`) and highlighted partner (`PAIR`) stay above the fan while ineligible cards are dimmed. During CPU turns, a gold ring marks the acting wizard and a red ring marks the target.
- The **Duel wager** modal shows each card's strength (`STR 13`) and flags `CURSED QUEEN · STR 15 · CANNOT LOSE`. The **Queen's Command** edict modal shows the exact card you would lose and the exact damage (already including Rising Stakes) you would take.

---

## The rules of VELEHO 3.0 — Cinder Gambit

### The table

- **Four wizards, 10 HP each**, one human (You) against Morvan, Selene and Azrael. A best-of-five match of rounds; first to 3 round wins takes the match.
- **54-card deck**: 52 standard cards + 2 Jokers. Every round deals a fresh shuffle: **4 cards** to each wizard (you draw on your first turn like everyone else, so you begin with 5 and play down to 4).
- **Turn**: at the start of your turn **draw 1 card**. Once per turn you may **Stoke** a 3–7 for free — discard it, draw a replacement immediately and keep your turn. Then **play 1 card** — or **2 cards as a pair ritual**. Then the next living wizard clockwise acts.
- **Card strength** (duels and effects): Cursed Queen (15) > Joker (14) > K (13) > Q (12) > J (11) > 10 > 9 > 8 > 7 > 6 > 5 > 4 > 3 > 2 > A (1). Suits never break ties. Strength is separate from what a card does as a spell.
- **Public information**: played and discarded cards are public (the discard pile is browsable). Hand contents are secret, except what you legitimately see. Hand **counts** are always visible.
- **Knockouts**: damage removes HP (Ward absorbs first); at 0 HP a wizard is out and their remaining hand goes to the discard pile. Last wizard standing wins the round. If everyone falls, nobody wins the round.

### Rising Stakes

When the draw deck runs out, shuffle the discard pile back into a new deck and the **Rising Stakes** rise by 1. Each Rising Stakes level adds **+1 to all card damage dealt to rivals** — Fireball, Ninth Wave, duels, Cursed Fireball, Lesser Evil, Jack's Guess hits, Jack's Shakedown, King's Standard, a refused Queen's Command, and Fire Shield reflection. Self-damage costs, Fool's Revenge and King's Hex's +1 are never increased. Rising Stakes reset at the start of each round. It is the game's pressure clock: rounds always escalate and end.

### The cards

| Card | Strength | What it does |
| --- | --- | --- |
| **A · Fireball** | 1 | Deal **2 fire damage** to any rival. Unconditional pressure — but the worst card to wager in a duel. |
| **2 · Duel** | 2 | Challenge a rival. Each of you secretly wagers one card from hand; both reveal. Higher strength wins: the **loser discards their wager and takes 2 fire damage**; ties do nothing. The winner keeps their wager. Both wagers become public — the winner is known to hold theirs. |
| **3–7 · Stoke or Pair** | 3–7 | **Stoke once per turn**: discard it to draw 1 replacement immediately without ending your turn — the discarded card still feeds the discard pile and Rising Stakes. Or choose it with **any non-face card of the same colour** (A through 10) **or a Joker** as a pair ritual. You pick both cards; face cards cannot join a pair. |
| **8 · Octet Ward** | 8 | Gain **3 Ward**. Ward absorbs damage from any source, 1 for 1, and stays until spent. |
| **9 · Ninth Wave** | 9 | Deal **1 fire damage to every rival** — or **2** if only one rival remains. Court Ward cannot stop it; Ward absorbs it. |
| **10 · Reclaim** | 10 | Draw **2** cards, then put **1** card from your hand on the bottom of the deck (hidden from rivals). Cursed Queen buried this way is safe. Grows your hand by one. |
| **J♠ · Jack's Guess** | 11 | Name a rank against a rival (never Jack; Cursed Queen and Joker each need their own specific guess). **Hit**: they discard one copy and take **2 fire damage** (a discarded Cursed Queen triggers its curse). **Miss**: you take **1 fire damage** (Fool's Revenge). |
| **Q♠ · Cursed Queen** | 15 | **Cannot be played.** If it is ever discarded from your hand by an effect (Lesser Evil, a right Jack's Guess, Jack's Shakedown or Queen's Command), you are eliminated. Safe when bottomed with Reclaim, given in a King's Gift, taken with King's Ransom, stolen with Rogue's Heist or simply held. May be wagered in a duel: it wins every duel and returns to your hand. |
| **K♠ · King's Hex** | 13 | Hex a rival until the **end of your next turn**. Every time the hexed rival takes damage — from any source, including their own self-costs and reflected hits — they take **1 extra**. Fire Shield prevents a hit before Hex applies. Ends early if either wizard is eliminated. |
| **J♥ · Jack's Vow** | 11 | Restore **2 HP** and gain **2 Ward**. A reliable self-cast swing that blunts the next attack. |
| **Q♥ · Queen's Mercy** | 12 | Restore **5 HP** to yourself; every living rival also restores **1 HP**. A huge single-card heal — strongest when rivals are already healthy or only one remains. |
| **K♥ · King's Gift** | 13 | You and the target each secretly choose one card from hand, then both are swapped. A safe way to pass Cursed Queen — or receive it. |
| **J♦ · Jack's Windfall** | 11 | Draw **2 cards**. Pure card advantage — and a fast way to reach the next Rising Stakes if the deck is thin. |
| **Q♦ · Queen's Gaze** | 12 | Secretly view the target's **entire hand**; every card is marked SEEN for you until it leaves their hand. |
| **K♦ · King's Ransom** | 13 | Look at a rival's **entire hand** and take **one card of your choice** into yours. That rival then draws a **replacement** from the deck. Stealing Cursed Queen is safe for you. |
| **J♣ · Jack's Shakedown** | 11 | Choose a rival. They discard their **lowest-strength card** and take **1 fire damage**. If Cursed Queen is their only card, it is the lowest — forced out, and its curse claims them. |
| **Q♣ · Queen's Command** | 12 | Choose a rival. They choose: discard their **highest-strength card**, or take **2 fire damage**. When a rival targets you, you choose in a modal. A Cursed Queen holder who yields is eliminated; refusing keeps the card but takes the hit. |
| **K♣ · King's Standard** | 13 | Deal **1 fire damage to every rival** and gain **1 Ward for each rival struck**. Fire Shield turns a hit back on you and denies that rival's Ward. The Standard still hits the others if you fall. |
| **Joker** | 14 | Wild. Play as a **basic spell** — Stoke, 2, 8, 9, 10 or A — or stand in as a **3-pip partner** for any 3–7 when you choose to spend it on pair magic. Joker-as-Stoke is also free and shares the once-per-turn Stoke limit. It **cannot copy court cards**; they are unique. Spent as a Joker. |

### Pair magic

A pair is a **3–7 magic card plus any non-face card of the same colour (A through 10)** or a **Joker** standing in as a 3-pip partner: **Spades/Clubs = Black Magic**, **Hearts/Diamonds = Protection Magic**. Face cards cannot partner, and two Jokers cannot pair. **You choose the pair magic card and its partner** — select a 3–7, pick one of its three spells in the action panel, then click a highlighted partner card in your hand while ineligible cards dim; clicking a selected partner again deselects it. The panel shows the combined pip total and exact spell numbers, and you finalize with CAST (or click a glowing rival directly for hostile Black Magic). Pips add both cards (Ace = 1, 2–10 = face value, Joker = 3): **4–8 low, 9–12 mid, 13–17 high**. High pips power damaging and protection spells; low pips reduce self-damage. Choosing a high-pip pair often spends weaker low cards, while a low-pip pair may cost you an Ace or Joker — that is the strategic trade.

**Black Magic** (self-damage paid first; Ward absorbs it; the spell still resolves if the caster falls):

- **Cursed Fireball** — take 1 self-damage; deal **2 / 3 / 4 fire damage by pip tier** to each of two different rivals. High pips hit hardest.
- **Lesser Evil** — take **1 / 2 / 3 self-damage by pip tier**; one rival **discards their highest-strength card** (Cursed Queen's curse applies!) and takes **2 fire damage**. Low pips keep the cost at 1.
- **Rogue's Heist** — take **1 / 2 / 3 self-damage by pip tier**; **look at a rival's whole hand and steal one card of your choice** into yours. You memorise their remaining hand; they learn which card you took. Low pips keep the cost at 1.

**Protection Magic** (no self-damage; higher pips strengthen every option):

- **Fire Shield** — the next time a rival's card would deal damage to you, prevent it and deal that damage **+0 / +1 / +2 by pip tier** back to that rival. Ends when triggered or at the start of your next turn.
- **Mending Bubble** — restore **3 / 4 / 5 HP by pip tier** (up to 10).
- **Court Ward** — until the start of your next turn, rivals cannot target you with any card (duels, Fireball, Jack's Guess, Queen's Gaze, Queen's Command, King's Hex, King's Gift, King's Ransom, Jack's Shakedown, Lesser Evil, Rogue's Heist, Cursed Fireball), and you gain **0 / 1 / 2 Ward by pip tier**. Global effects — the Ninth Wave, King's Standard, Jack's Vow, Queen's Mercy and Jack's Windfall — still resolve.

### How a round ends

Only two ways: one wizard left standing wins the round; or if everyone falls, nobody wins. There is no deck-exhaustion showdown — the Rising Stakes guarantee the round escalates to a finish. Every round resets HP to 10, clears wards, shields, Court Ward and any King's Hex, resets Rising Stakes and deals a fresh deck.

### Edge cases & clarifications

- **Ward absorbs any damage**: rival cards, self-damage costs (Cursed Fireball, Lesser Evil, Rogue's Heist), Fool's Revenge, reflected damage and the +1 from King's Hex. Ward never expires on its own; it is simply spent. King's Standard's own fresh Ward can absorb the reflection from a later rival's Fire Shield within the same Standard.
- **Fire Shield** reflects damage from a rival's card, including a duel the shielded wizard loses, a Ninth Wave hit, a King's Standard hit and a refused Queen's Command, plus any pip bonus from the pair that raised it (+0/+1/+2). It does **not** reflect your own self-damage costs or a failed Jack's Guess (Fool's Revenge). Reflected damage is never reflected again. A prevented hit is not amplified by King's Hex on the shielded target; the reflection itself is amplified if it lands on a hexed attacker.
- **King's Hex** adds a flat **+1 to each separate damage event** the marked rival takes while it is active — card hits, Standard hits, duel losses, failed guesses, self-costs, a refused Queen's Command and reflected damage. It is not itself card damage and does not rise with Rising Stakes. It is cast on a rival, lasts through that rival's turns and the caster's next turn, then fades when the caster finishes that next turn; it also ends immediately if the caster or the hexed rival is eliminated. There is one King of Spades, so at most one Hex is live; recasting replaces it.
- **Queen's Command** is an ultimatum: the target chooses whether to discard their highest-strength card (Cursed Queen included — which eliminates them) or take 2 fire damage plus Rising Stakes. A target with an empty hand has no card to yield and takes the damage. A CPU target weighs card value and self-harm with the same public-information heuristics as the rest of its play; a human target answers in the modal. Fire Shield and King's Hex apply normally to a refused Command.
- **Jack's Shakedown** always strips the target's lowest-strength card (the first one on a tie) and then deals 1 fire damage plus Rising Stakes; discarding Cursed Queen this way eliminates its holder instead of dealing damage.
- **King's Ransom** reveals the target's hand to the caster only, moves one chosen card to the caster, then has the victim draw a replacement from the deck (which can raise Rising Stakes). The victim knows which card left; third parties lose track of the victim's hand. Stealing Cursed Queen is safe for the thief.
- **Self-damage timing**: costs are paid before the spell resolves; Lesser Evil and Rogue's Heist cost 1 / 2 / 3 HP by pip tier (4–8 / 9–12 / 13–17), while Cursed Fireball always costs 1. A spell paid for still resolves even if the caster collapses. Eliminations are checked at the end of the action for round-end purposes.
- **Cursed Queen**: never selectable. It has strength 15 and always wins a duel wager (ties impossible). Receiving it via King's Gift, King's Ransom, Rogue's Heist or any other move is safe; only being discarded from hand by an effect (Lesser Evil, a right Jack's Guess, Jack's Shakedown, or choosing to yield it to Queen's Command) triggers elimination. If a holder is knocked out by damage, Cursed Queen simply goes to the discard pile with the rest of their hand. The tracker only reveals whether Cursed Queen lies in the discard pile; otherwise it shows `HIDDEN` (deck or a hand, never leaked).
- **Empty hand**: if an action leaves you with no cards, you immediately draw one fresh card.
- **Stoke is free, once per turn**: discard one 3–7 (or a Joker copying Stoke) and immediately draw a replacement; your turn continues, so you may still play 1 card or a pair afterwards. The Stoke limit resets at the start of your next turn, and both literal Stoke and Joker-as-Stoke share it. The discarded card goes to the discard pile as usual, so Stoking helps the deck burn toward Rising Stakes sooner. Reclaim and Jack's Windfall are card-advantage spells rather than replacements and still end your turn.
- **No legal play**: the PASS button only appears when nothing in hand can legally be played (e.g. holding only Cursed Queen, or only King's Gift without a second card to give). Before you have Stoked this turn, any single 3–7 (or Joker as Stoke) is a legal free play; afterwards an unmatched 3–7 has no legal action, though a 3–7 that can still form a pair remains selectable.
- **Pair choice & pips**: select a 3–7, choose one of its three spells, then click a highlighted legal partner in hand (ineligible cards dim; clicking the selected partner again deselects it). Any 3–7 plus a same-colour non-face card (A through 10) or a Joker is a legal pair, and you choose exactly which two cards to spend. Pips add both cards (Ace = 1, 2–10 = face value, Joker = 3). Low = 4–8, mid = 9–12, high = 13–17. Black self-damage and Cursed Fireball damage rise with pips; so do Fire Shield's reflection bonus, Mending Bubble's healing and Court Ward's bonus Ward. At least one of the two cards must be a literal 3–7 magic card; the other may be any same-colour non-face card or a Joker. Finalize from the panel's CAST button, or click a living rival directly when the black spell is hostile.
- **Court Ward** blocks targeting even for Cursed Fireball and for cards that would help the target, and grants its pip-tier bonus Ward (0/1/2); the Ninth Wave and King's Standard (not targeted) still hit. **Fire Shield** and **Court Ward** cannot be stacked while already active; Mending Bubble, Jack's Vow and Queen's Mercy can be played at full HP (they simply heal 0 there).
- **Targets** must be alive. Duel, Jack's Guess, Queen's Gaze, King's Gift, King's Ransom, Jack's Shakedown, Lesser Evil and Rogue's Heist need cards in the target's hand; Duel and King's Gift also need another card in the caster's own hand. Fireball, Cursed Fireball, Queen's Command and King's Hex can target empty-handed rivals.
- **Information**: duel wagers are public once revealed. Queen's Gaze and King's Ransom are private to the viewer; Rogue's Heist is private to the thief, and both thieves memorise the victim's remaining hand. King's Gift and Rogue's Heist are private to the two participants. When two CPU rivals act in secret, the chronicle says only that cards were exchanged/plundered/taken — never which. Queen's Command, King's Hex and King's Standard are public choices.

---

## Design notes: why Cinder Gambit is more fun

The previous ruleset simulated a drinking game closely: one or two cards in hand, many blank plays, instant eliminations from lucky guesses, and HP that rarely mattered. Cinder Gambit was designed from game-theoretic first principles around **meaningful choices under hidden information**:

- **Every turn offers 4–5 cards × targets.** Holding four cards and drawing one before playing one means you compare several real plans every turn instead of playing the only card you hold.
- **Four competing axes — no dominant card.** Pressure (Fireball, Ninth Wave, Cursed Fireball, Lesser Evil, Clubs), defence (Ward, Fire Shield, Mending Bubble, Court Ward, Jack's Vow, Queen's Mercy), information (Queen's Gaze, Jack's Guess, King's Ransom, duel reveals) and card advantage (Reclaim, Stoke, Rogue's Heist, Jack's Windfall) all convert into each other. Damage has a visible price: pressure cards are low duel strengths (Ace = 1), utility cards are high ones (King = 13), so *which card you spend* is a trade-off between its effect and its value in a wager.
- **The Court: twelve faces, twelve verbs.** Each suit has a clear strategic identity, and every card inside it asks a different question. **Spades** deal in secrets and curses — Jack's Guess is a priced information bet, Cursed Queen is a lethal hot potato, and King's Hex turns a rival's next few damage events into a trap (without touching Fire Shield prevention). **Hearts** buy time and make peace — Jack's Vow is a compact heal-and-ward, Queen's Mercy trades a small gift to every rival for a large self-heal, and King's Gift is a simultaneous hidden swap. **Diamonds** trade tempo for cards and knowledge — Jack's Windfall is raw card advantage, Queen's Gaze is pure information, and King's Ransom converts information into a card while leaving the victim a replacement (so it is value, not attrition). **Clubs** apply force — Jack's Shakedown strips the weakest card and chips 1 HP, Queen's Command is a live ultimatum (yield your best card or burn), and King's Standard is an all-target rally whose Ward reward is denied by each Fire Shield it triggers.
- **Joker copies only basic spells.** Stoke, Duel, Octet Ward, Ninth Wave, Reclaim and Fireball are the Joker's menu; the twelve court cards cannot be copied. Borrowed Stoke is the same free once-per-turn cycle as a literal 3–7 Stoke. That keeps every face-card identity sharp, lets the Joker stay a flexible high-strength wildcard without blurring the Court, and trims the chooser to one clean grid of six options.
- **Cursed Queen is a cursed asset.** It is the strongest wager (15, cannot lose a duel) but unplayable, clogs a hand slot, and is lethal if forced out by Lesser Evil, Jack's Guess, Jack's Shakedown, or yielding to Queen's Command. You can bury it safely with Reclaim, dump it with a King's Gift, take it with King's Ransom, or have it stolen — each option costs tempo or information.
- **Jack's Guess is a priced bet, not a coin flip.** Hit = 2 damage + discard a named card; miss = 1 self-damage. Blind odds are around 25–30%, so guessing is only clearly profitable with information: from Queen's Gaze, a King's Ransom, a revealed duel wager, a card you gave away, a steal, or reading what an opponent kept. This creates a real information economy and makes Queen's Gaze, King's Ransom and hand-reading exciting.
- **Queen's Command is a two-player game inside a card.** The target picks their lesser loss: yield the highest card or take 2 damage (plus Rising Stakes). Against a low-health rival the damage is lethal, so they yield; against a full-health rival holding a champion, they often prefer the burn. Knowing their highest card — via Queen's Gaze, a SEEN note, or a Cursed Queen read — turns the Command into a precise execution, while a Cursed Queen holder who yields dies and one who refuses takes the hit.
- **King's Hex rewards planning and table reading.** It deals no damage itself: you spend a turn to make every later hit on that rival (from anyone) one point heavier. That pays off immediately if the table is about to brawl, and pays off on your next turn with any damage card; it is weak in a quiet heads-up and burns off if its caster falls. Because Fire Shield prevents a hit before Hex applies, shields are a clean answer to hexed attacks.
- **King's Gift is a hidden simultaneous gift exchange.** Both sides choose what to give: normally your worst card, unless you hold Cursed Queen — then the King is an escape hatch, and gifting into a suspected Cursed Queen holder is a trap. King's Ransom is its open-information cousin: you pick the best card, but they draw a replacement and now know what you hold.
- **Pips make every pair a decision.** Any 3–7 magic card plus any same-colour non-face card (A through 10) or Joker can invoke a ritual, and you choose exactly which two cards to spend. Colours matter more than ranks and low cards are never dead: once per turn Stoke cycles a spare 3–7 for a fresh card without spending your turn, or hold a pair for a high-impact spell. Choosing the spell first and then its partner turns every pair into a wager: high pips (13–17) make Cursed Fireball a 4-damage twin blast and strengthen Fire Shield, Mending Bubble and Court Ward; low pips (4–8) cut Lesser Evil and Rogue's Heist self-cost to 1 HP, at the price of spending an Ace, Two or Joker. Two cheap 3–7s give you high pips but hurt you on black self-cost; your Ace pairs cheaply for your opponent's HP. Face cards are too proud to serve as partners; they have their own jobs.
- **Politics and finishing pressure.** Three rivals mean target choice matters: spread damage with Ninth Wave, King's Standard and Cursed Fireball, focus a leader with Lesser Evil, Queen's Command or King's Hex, or finish a wounded wizard. Ward and healing create real defensive decisions; overkill and shields are visible. Rising Stakes turns stalled boards into an escalation race, so no round can drag.
- **Fair hidden information, real memory.** CPUs only know what they have genuinely seen (peeks, ransoms, duel reveals, gifts, thefts, cards they gave) and maintain that memory per opponent. The human gets the same courtesy: SEEN mini-cards appear on rival panels and vanish when a card leaves that hand.

### Balance snapshot (AI self-play)

The engine includes an AI-only simulation test (240 complete games across seeds) and an ignored balance report you can run with:

```bash
cargo test balance_report -- --ignored --nocapture
```

With hand-picked pairs, pip-scaled spells, the 5-HP Queen's Mercy and free once-per-turn Stoke, 300 simulated games produced: seat win totals of **76 / 81 / 77 / 66** (You / Morvan / Selene / Azrael — close across all four seats), an average round length of **24.1 turns**, Rising Stakes triggering in **144/300** rounds, **566 duels** (about 1.9 per round), **170 Jack's Guess hits against 44 misses**, and zero stalled or everyone-fell games. All eleven playable court cards still saw real use: King's Ransom 269, Jack's Guess 214, King's Standard 199, Jack's Shakedown 173, Queen's Command 160, Queen's Gaze 139, Queen's Mercy 123, Jack's Vow 117, Jack's Windfall 108, King's Gift 78, King's Hex 53 and Cursed Queen 46. All three black spells and all three protection spells remained regular choices (Cursed Fireball 513, Lesser Evil 356, Fire Shield 295, Court Ward 168, Rogue's Heist 158, Mending Bubble 39).

---

## From drinking game to Cinder Gambit

The earlier adaptation mapped drinks to 1 HP and kept the drinking game's card-by-card response tables. Cinder Gambit keeps the theme — fires, wards, the Cursed Queen, the Master Veleho Joker, English spell names — and rebuilds the mechanics for decision density:

| Old prototype | VELEHO 3.0 — Cinder Gambit |
| --- | --- |
| 5 HP, hand of 1–2 cards, most turns forced. | **10 HP, hand of 4**, draw 1 and play 1 (or a pair); 4–5 live options every turn. |
| Fireball triggered a rank-specific response table and replaced the target's hand card. | **Fireball** is clean 2 damage; **Duel (2)** is the hidden-wager contest with its own strategy. |
| 2 compared hidden cards for instant elimination. | 2 is a **simultaneous hidden-wager duel**: loser discards their wager and takes 2 damage; both wagers are revealed. |
| 3–7 had no spell when played alone. | 3–7 **Stoke once per turn** for a free replacement (discard, draw, keep your turn), or pair with **any same-colour non-face card** (A through 10) or a **Joker** for Black / Protection Magic; you choose which two cards to spend and pips scale every spell. |
| 8 immune to all spells; 9 forced if holding 3–7; 10 draw 2/return 2. | 8 **Octet Ward** (+3 Ward absorbs any damage); 9 **Ninth Wave** (hits every rival, 2 if one remains); 10 **Reclaim** (draw 2, bottom 1, grows hand). |
| Jack guess correct = instant elimination, wrong = nothing. | **Jack's Guess** is a priced bet: hit = discard named rank + 2 damage; miss = 1 self-damage. Cursed Queen and Joker need their own guesses. |
| Jacks, Queens and Kings shared three rank effects; only Cursed Queen stood apart. | **Twelve unique court cards** with four suit identities: Spades (Guess, Cursed Queen, Hex), Hearts (Vow, Mercy, Gift), Diamonds (Windfall, Gaze, Ransom) and Clubs (Shakedown, Command, Standard). |
| Queen peeked one card; King swapped one card; hand size 1 made both trivial. | **Queen's Gaze** views the whole hand; **King's Gift** is a simultaneous secret swap; **King's Ransom** takes a chosen card and gives the victim a replacement. |
| Cursed Queen simply killed its player if played. | Cursed Queen **cannot be played**; it is a cursed duel trump — wins every wager, kills its holder only if forced out by Guess, Lesser Evil, Shakedown or Command, safe to bottom/gift/ransom/steal. |
| Joker needed two discarded Aces or Cursed Queen to copy spells; Jacks recycled; end at 4 Aces + 2 Jokers in discard. | Joker **copies any basic spell** (Stoke, 2, 8, 9, 10, A) or stands in as a 3-pip partner for any 3–7, but never borrows court cards; borrowed Stoke is free once per turn. Rounds end by last wizard standing (or everyone falling), with **Rising Stakes** as the escalation clock. |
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
- **54 card faces + back (300×420)** — vellum-paper texture; a distinct frame colour for each suit; corner indices; vector-drawn suit pips; spell-name ribbons for every card (FIREBALL, DUEL · 2, WARD · 3, NINTH WAVE · 9, DRAW 2 · BOTTOM 1, BLACK MAGIC · 3–7, PROTECTION · 3–7, MASTER VELEHO JOKERS, plus the twelve unique court ribbons: **JACK'S GUESS**, **CURSED QUEEN**, **KING'S HEX**, **JACK'S VOW**, **QUEEN'S MERCY**, **KING'S GIFT**, **JACK'S WINDFALL**, **QUEEN'S GAZE**, **KING'S RANSOM**, **JACK'S SHAKEDOWN**, **QUEEN'S COMMAND** and **KING'S STANDARD**).
- **Twelve unique court illustrations** — every Jack, Queen and King is a dark, specially framed card with its own tinted canvas, colour palette and hand-drawn scene, so each face card reads at a glance just like Cursed Queen:
  - **J♠ Jack's Guess** — indigo spy in a star-tipped night hood, domino mask, finger to lips, floating question runes and a chest eye sigil.
  - **Q♠ Cursed Queen** — oxblood-and-gold iron-crowned queen with jewels and a doomed soul orb.
  - **K♠ King's Hex** — pale hexer in a black iron crown, acid-green hexagram ring, third-eye sigil and glowing hex orb.
  - **J♥ Jack's Vow** — crimson troubadour with a sweeping feather, heart garland and a glowing heart pledge.
  - **Q♥ Queen's Mercy** — ivory-and-rose sovereign with a golden halo, white doves and a heart chalice.
  - **K♥ King's Gift** — silver-bearded king with ribbon streamers, fur collar and a ribboned gift box.
  - **J♦ Jack's Windfall** — winking teal-and-gold gambler under a wide-brimmed hat, raining coins, lucky cards and a fan of gold.
  - **Q♦ Queen's Gaze** — sapphire seer with a starfield, crescent crown, translucent watching-eye halo and crystal orb.
  - **K♦ King's Ransom** — sly plum-robed king with hanging chains, crossed keys and an overflowing treasure chest.
  - **J♣ Jack's Shakedown** — eyepatched green bruiser with a studded cudgel, torn cap and an upturned coin pouch.
  - **Q♣ Queen's Command** — stern emerald sovereign with a gold sunburst, crimson war banners, flame scepter and sealed edict scroll.
  - **K♣ King's Standard** — steel-crowned warrior king in plate, round club shield and a crimson club banner on a pole.
  Each card still carries the same geometric rank index, dark frame and named ribbon so the Court reads as one set while every face is instantly recognisable. Ribbon captions are drawn at up to **20 px Cinzel** (auto-fitted to the ribbon width), so card names stay readable even when shrunk into the hand fan, discard thumbnails and opponent mini cards.
- **Four wizard portraits (180×180, circular alpha)** — the red-hatted player, green-hooded Morvan, silver-haired Selene with a crescent crown, and violet-hooded Azrael, each in a gold-ringed magic circle.
- All assets are supersampled 2× and downsampled with Lanczos.

### Fonts

Bundled under the SIL Open Font License (licence texts are in `assets/fonts/OFL-*.txt`):

- **Cinzel** and **Cinzel Decorative** — titles and headings (static Bold/Black instances were produced from the variable fonts with `fonttools`).
- **Cormorant Garamond** — body text, italics and UI copy (static Medium/SemiBold instances generated).
- **Alegreya Sans** — compact UI labels and log lines.

All card, spell and interface names are in English: Cursed Fireball, Lesser Evil, Rogue's Heist, Fire Shield, Mending Bubble, Court Ward, Fool's Revenge, Jack's Guess, Jack's Vow, Jack's Windfall, Jack's Shakedown, Cursed Queen, Queen's Mercy, Queen's Gaze, Queen's Command, King's Hex, King's Gift, King's Ransom, King's Standard, Master Veleho and the Oldest and Wisest as proper names.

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
│   ├── ai.rs          CPU heuristics, court-card scoring, personas, wager/gift/steal/Command models, imperfect-information memory
│   ├── ui.rs          Bevy UI state, action dispatch, timers, board/menu rendering
│   ├── overlays.rs    Rules, pause, chronicle, discard viewer, spell choosers, command/guess/wager/steal/ransom/gift/reveal prompts, summaries
│   ├── rules.rs       Four pages of English rules copy: a one-minute quickstart, number spells, the Court & Joker, and pair magic / fine print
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
├── docs/shots/        28 captured screenshots from the built-in harness
└── README.md
```

### Architecture notes

- **`Game`** is a deterministic (seeded) rules engine with an effect queue and an `Await` state for the six kinds of pauses where the human must act mid-effect: Reclaim bottoming, duel wager, Rogue's Heist / King's Ransom card picker, King's Gift give, Queen's Command answer and Queen's Gaze reveal acknowledgement. Both the human UI and the CPU call the same public `play_*` / `submit_*` methods, so rules live in exactly one place.
- **Hand-picked pair magic** — `Game::pair_infos_for` enumerates every legal pair (3–7 + same-colour non-face A through 10 or Joker), and `pair_info_for_indices` validates the player's chosen two cards; `play_black_pair` / `play_red_pair` require those indices explicitly, so nothing is auto-spent. Pip tiers (`pip_tier`: 4–8 / 9–12 / 13–17) feed Cursed Fireball damage, black self-costs, Fire Shield bonus, Mending Bubble heal and Court Ward bonus. The UI is inline: selecting a 3–7 shows its three `PairSpell` options in the action panel; choosing one sets `UiState::pair_mode = Some(PairMode { magic_idx, spell, partner })`, lifts the spell card in the hand, dims ineligible cards and lets the player click an eligible partner (clicking it again clears only the partner; clicking the magic card cancels). `Action::FinalizePairSpell` casts red spells directly or starts a `TargetPlan` for black magic, and `Action::TargetPlayer` can finalize a hostile black spell directly when a partner is chosen. `PairMode::partner_eligible` calls the same `pair_info_for_indices` rule as the engine, so only pairs containing the chosen 3–7 are ever possible. The AI loops over all pairs per colour and scores both the pip effect and the card value spent.
- **Free Stoke, once per turn** — `Player::stoked_this_turn` (reset in `begin_turn`) limits both literal 3–7 Stoke and Joker-as-Stoke. `play_stoke` / `play_joker_copy(Stoke)` discard the stoked card (normal discard/Rising Stakes path), draw a replacement and deliberately skip `drive()`/`finish_action()`, so the same wizard keeps the turn and can still make their normal play. The AI stokes one surplus 3–7 (not part of an executable pair) before choosing its real move; the UI disables Stoke and Joker-as-Stoke after use and hides unmatched 3–7 cards from selection until the next turn. Reclaim and Jack's Windfall intentionally remain turn-ending card-advantage plays.
- **Elimination fast-forward & end-screen gate** — `Game::fast_forward_to_round_end` runs remaining AI turns instantly once the human is out. Both `dispatch_action` and `take_ai_turn_and_present` slice the action's logs before fast-forwarding, so only the fatal action is animated while later turns still reach the chronicle; `record_round_if_needed` runs after the fast-forward. `UiState::end_screen_ready` is controlled by `end_screen_gate_system`, which requires no AI presentation, no pending FX requests, no just-spawned FX (`fx_spawn_guard`), and no live `FxAnim` entities. End overlays only appear once that gate opens, so winning effects finish their projectile/impact/floating-number animations before the match or round summary covers the board.
- **Simultaneous choices** are committed before they are revealed: when one side is human, the CPU's wager or gift is chosen first and stored hidden in `Await`; the human's is submitted without either side seeing the other. Both reveal together on resolution. Queen's Command is sequential but symmetric: the CPU target answers with `ai_choose_command_take_damage` using its own self-harm valuations; a human target answers with `submit_command_discard` or `submit_command_take_damage`.
- **AI information is fair**: each CPU keeps its own `AiMemory` of cards it has genuinely seen and remembers; memories are updated or cleared precisely when hands change, and never inspect hidden hands. The human gets an equivalent courtesy memory (`human_notes`) shown as SEEN mini-cards. The only time an AI reads a hand is when a card effect (Queen's Gaze, King's Ransom, Rogue's Heist) legitimately reveals it. Each court card has its own heuristic in `ai.rs`: Hex values expected damage events, Ransom values the best card plus information, Command anticipates the target's yield-or-burn choice, and Standard nets AoE damage against Ward gained while pricing Fire Shield reflection.
- **King's Hex** is a single `Option<HexMark>` on `Game` (target, caster, cast turn). `apply_damage` checks Fire Shield prevention first, then adds `HEX_BONUS` to every damage event against the marked target; `finish_action` clears the mark when its caster finishes a later turn, and `eliminate` clears it if either wizard falls. The UI reads the same mark for the `HEXED · +1 DMG` status chip and Command modal warnings.
- **UI** is rebuilt on demand (state changes) from plain Bevy UI nodes on a persistent `RebuildLayer`; the background board and the transparent `FxLayer` above it never get despawned, so effects keep animating across beat changes. Buttons use Bevy 0.20's headless `ui_widgets::Button` + picking; an `Activate` observer calls the central `dispatch_action`, which can also be unit-tested without a real mouse.
- **Presentation** lives in `src/presentation.rs`. `Game::begin_log_capture` / `take_log_capture` optionally store a snapshot after every log entry (zero cost in normal engine/AI use). Each `LogEntry` can also carry structured `CardProjectile` hints (`from`, `to`, `ProjectileKind`) so the engine tells the board exactly which players a card affected instead of the UI guessing from prose. `build_beats` diffs consecutive snapshots to learn who played which public card, who lost or gained HP, who was eliminated and which wards appeared, and classifies each log line into a tone, kicker, hold time and sound cue. CPU turns queue those beats; human actions apply them with staggered delays. FX are plain Bevy UI nodes animated each frame (banner slides/fades, flying card images, colour-coded quadratic-arc projectiles launched from the caster's hand, expanding/focus rings, floating numbers, heal glows, screen tint/fade, HP/ward tweening). The **toast feed** (`update_toasts_system`) keeps four `ToastCard` entities (own opaque background/border, bottom-anchored newest-at-bottom) sliding toward their rows and pushed off the top.
- **Sound** cues are queued with delays in `UiState` and spawned as `AudioPlayer` + `PlaybackSettings::DESPAWN` by `play_sfx_system`; Audio assets are loaded once in `Sfx`. Tests run headlessly without the audio plugin.
- **Readability** — `ui::readable_size` normalises every label/button size so micro-copy cannot remain tiny; direct `TextFont` spawns (HP labels, action panel, thinking dots, banners, rules headings) were updated alongside. Copy was written short for `rules.rs`, `card_*` helpers, action panels, overlays and the toasts.
- **Match state** lives in `MatchState` on `UiState`: current round, per-wizard round wins, round history, decided flag and match winners. `UiState::record_round_if_needed` folds a finished `Game` into the series exactly once; `UiState::start_next_round` (driven by `Action::NextRound`) deals a fresh round while keeping the score (and is refused once the match is decided).
- **Tests** (71 passing, plus one ignored balance report):
  - 34 engine tests covering the twelve unique court cards (all distinct names/text/targets; Vow, Windfall, Mercy, Standard, Shakedown, Command, Hex, Ransom and their edge cases), card strengths, the hand-picked pair rule (every legal pair enumerated and sorted by pip sum, any same-colour non-face partner including A/2/8/9/10, Joker as a chosen 3-pip partner even alongside literal partners, face cards and Joker+Joker excluded, explicit-pair validation and rejection, pip tiers 4–8 / 9–12 / 13–17, and low/mid/high numbers for every pair spell: Cursed Fireball 2/3/4, Lesser Evil and Rogue's Heist self-cost 1/2/3, Fire Shield +0/+1/+2, Mending Bubble 3/4/5 HP and Court Ward 0/1/2 Ward), free Stoke once per turn (turn continues, discard + replacement, second Stoke rejected, reset at next turn, Joker-as-Stoke shares the limit and keeps the turn), Ward absorption and stacking, Ninth Wave scaling, all duel outcomes (win/lose/tie/Cursed Queen wager/human as attacker and defender), Jack's Guess (hit, miss, Cursed Queen curse, Queen-vs-Cursed-Queen distinction), Queen's Gaze with private AI memory, Reclaim and safe Cursed Queen bottoming, King's Gift (AI-vs-AI secrecy and human note updates, Cursed Queen dump), Rogue's Heist and King's Ransom (human pickers, AI picks, replacements, hidden AI-vs-AI logs), Queen's Command (AI yield/burn decisions, human modal answers, Cursed Queen execution, Fire Shield reflection, empty-hand target), King's Hex (+1 on card, self and reflected damage; Fire Shield prevention order; duration, fade and early clearing), Lesser Evil's Cursed Queen punishment, Cursed Fireball self-KO resolution and Rising Stakes scaling, all Protection Magic effects and expiry, empty-hand safety, sole-survivor and everyone-fell endings, fast-forwarding the remaining rival turns after human elimination, Joker copying the six basic spells and pairing, projectile hints for every card effect and all six Joker copies (including Fire Shield reflection and Fool's Revenge backfire), and the 240-game AI-only simulation asserting termination, card conservation, valid winners and HP bounds.
  - 31 UI tests: hand-fan geometry (full-height cards filling the width and overlapping when crowded, and hover spreading cards outward on both sides), plus action-handler tests driving the real `dispatch_action` — card selection and play, targeting, Nine/Stoke/Eight (free Stoke keeps the turn and the drawn Ace immediately finishes it; unmatched 3–7s become unselectable after Stoking), Reclaim bottoming, Jack's Guess, Joker copies (including free Joker-as-Stoke then a Fireball in the same turn), inline pair selection (selecting a 3–7, choosing its spell, rejecting ineligible partner clicks such as a face card or wrong colour, selecting/switching/deselecting the partner by clicking it again, CHANGING SPELL and CHANGE PAIR, cancelling by clicking the lifted 3–7, choosing 4-pip vs 17-pip pairs, direct rival targeting for Cursed Fireball, and verifying scaled black/red outcomes), black and red pairs, human and AI-initiated duels, King's Gift with Cursed Queen, Queen's Gaze reveal, Rogue's Heist steal, invoking Black Magic from an Ace partner, self-cast and targeted court cards, King's Ransom replacement, a human-targeted Queen's Command (yield, refuse, Cursed Queen elimination, fast-forward when it ends the human's round), AI elimination fast-forward with only the killing turn replayed, end-screen animation gating after a match-winning Fireball, Cursed Queen unselectability and PASS, best-of-five scoring (three-win, sweep, five-round fallback, new match), discard viewer paging, pause/rules navigation, and six complete games played through the real UI handlers.
  - 6 presentation tests: Fireball cast/damage/elimination beat classification with projectile propagation, duel projectile and heal beat classification, a dedicated Court kicker test (Vow, Windfall, Shakedown, Mercy, Command, Hex, Ransom, Standard, wager reveal and Reclaim-return precedence), human dispatch sounds/FX without leaking snapshot buffers, full CPU-turn replay completion and input blocking during a replay.
  - `cargo check --target wasm32-unknown-unknown` also passes.

### Regenerating screenshots

The built-in harness is compiled only in debug builds and runs only when `VELEHO_AUTOSHOT=1`:

```bash
./scripts/screenshots.sh
# or: VELEHO_AUTOSHOT=1 cargo run
```

It cycles through 28 scenes (menu, rules quickstart, the showcase board with SEEN cards and wards, Fireball targeting, black magic spell choices, Joker spells, Jack's Guess, the pair magic details page, chronicle, pause menu, match victory, quickstart rules from the end screen, the Reclaim return, a Queen's Gaze reveal, a duel wager, Cursed Fireball targeting, a fresh Round 1 banner, two live frames of a scripted Morvan Fireball turn — cast and impact — the Round 2 scoreboard, the discard-pile viewer, a hidden King's Gift in the chronicle, a live three-projectile Cursed Fireball volley, the Court & Joker rules page, a human-targeted Queen's Command edict modal, King's Hex live on Selene with four unique face cards in hand, inline pair selection for 3♣ + 10♠ at 13 pips with K♠ dimmed, and the Protection Magic spell choices after selecting 7♥) and writes `docs/shots/*.png` via Bevy's `Screenshot` API, then exits. It is not included in release binaries.

| Quickstart rules | Showcase board |
| --- | --- |
| ![Quickstart rules](docs/shots/02_rules_overview.png) | ![Board showcase](docs/shots/03_board_showcase.png) |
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
| **Queen's Command edict (yield or burn)** | **King's Hex on Selene + unique face cards** |
| ![Queen's Command](docs/shots/25_queens_command.png) | ![King's Hex](docs/shots/26_kings_hex.png) |
| **Inline pair selection (3♣ + 10♠, 13 pips, K♠ dimmed)** | **Protection Magic spell choices (7♥ selected)** |
| ![Pair selection](docs/shots/27_pair_choice.png) | ![Protection Magic choices](docs/shots/28_protection_magic_choices.png) |
| **The Court & Joker rules page** | **Quickstart rules (from the end screen)** |
| ![Court rules](docs/shots/24_rules_court.png) | ![Quickstart rules](docs/shots/12_end_rules.png) |

---

## Credits & licence

- VELEHO 3.0 — Cinder Gambit is a rules reinvention of the earlier VELEHO 2.0 prototype, itself adapted from the Finnish drinking game; all card text, rules, code, generated art and synthesised sound effects in this repository were created for this project.
- Engine: [Bevy](https://bevyengine.org/) 0.20.1 (MIT/Apache-2.0).
- Fonts: Cinzel, Cinzel Decorative, Cormorant Garamond, Alegreya Sans (SIL Open Font License 1.1; see `assets/fonts/`).
- Code and generated assets in this repository: MIT.
