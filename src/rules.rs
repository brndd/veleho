//! Player-facing rules, in English, with the original Finnish spell names
//! kept as flavour. Every page is laid out as short sections in two columns.

pub struct RulePage {
    pub kicker: &'static str,
    pub title: &'static str,
    pub sections: &'static [(&'static str, &'static str)],
}

pub const RULES: &[RulePage] = &[
    RulePage {
        kicker: "VELEHO 2.0 · RULES OF PLAY",
        title: "The Ritual",
        sections: &[
            (
                "Best of Five",
                "A full game is a best-of-five match of rounds. Win 3 rounds to take the match; after 5 rounds, the most round wins takes it. Every round deals a fresh 54-card deck and restores everyone to 5 HP with no wards.",
            ),
            (
                "Your Turn",
                "You are the Wanhin Wiisain against three CPU rivals: Morvan, Selene and Azrael. Start with one secret card. Each turn, draw one card, then play one card (or a 3–7 pair) and keep the other.",
            ),
            (
                "HP, Not Shots",
                "Fireball: 1 HP. Two Fireballs: 2 HP. Kirottu caster: 1 HP. Pikkupaha / Veijariheitto: 1–3 HP by pip sum (6–8 pips: 1, 9–11: 2, 12–13: 3; Joker = 3). Loser's shot: 2 HP. At 0 HP you are out.",
            ),
            (
                "How a Round Ends",
                "After any action: (1) one wizard left alive; (2) deck empty; or (3) all four Aces and both Jokers in the discard pile. A sole survivor wins; otherwise the highest surviving hand card wins. Ties count as wins.",
            ),
            (
                "Card Strength",
                "Pata Q (15) > Joker (14) > K (13) > Q (12) > J (11) > 10 … 2 > Ace (1). Suits never break ties. The Queen of Spades is Pata Q.",
            ),
            (
                "Discarding & Drawing",
                "When a rule makes you give up a card, discard it and draw a replacement if your hand is empty. If the deck is empty, you stay empty-handed and the round usually ends at once.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 2.0 · NUMBER CARDS",
        title: "Two through Ten",
        sections: &[
            (
                "2 · Secret Comparison",
                "Compare remaining cards secretly with a target. Lower card drops out; ties and Jokers leave both safe. Pata Q is highest. Only you two see each other's cards. 8 Ward blocks this.",
            ),
            (
                "3–7 · Pair Magic",
                "Alone, a 3–7 has no spell. Two 3–7s of the same colour — or one 3–7 plus a Joker — form a pair. Black (Spades/Clubs) is Black Magic; red (Hearts/Diamonds) is Protection Magic.",
            ),
            (
                "8 · Octet Ward",
                "Cannot be targeted by any spell until your next turn. You can still play it on your turn; it fades when your next turn begins.",
            ),
            (
                "9 · Mandatory",
                "Holding a 9 with a literal 3–7? You must play the 9. Otherwise it is a plain discard. A Joker does not trigger this rule.",
            ),
            (
                "10 · Draw Two, Return Two",
                "Draw 2 cards, then put 2 cards from your hand on the bottom of the deck. You keep one. Pata Q placed on the bottom is safe.",
            ),
            (
                "Pairs at a Glance",
                "Black: Kirottu Fireball (1 HP, hit two targets), Pikkupaha (force a redraw), Veijariheitto (swap two hands). Red: Tulikilpi, Bubble Shield, Hovin turva. Details on page 4.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 2.0 · COURT & ACES",
        title: "Jacks, Queens, Kings & Aces",
        sections: &[
            (
                "J · Jack's Guess",
                "Name the target's hand card. You cannot guess a Jack. Guess Pata Q and Joker specifically — no other guess catches them. A right guess eliminates; a wrong guess does nothing. Blocked by 8 and Court Ward; Tulikilpi deflects it.",
            ),
            (
                "Q · Queen's Gaze",
                "Secretly view the target's hand card. It is marked SEEN on their panel until that hand changes. Blocked by 8 and Court Ward.",
            ),
            (
                "K · King's Swap",
                "Swap your remaining hand card with the target's. Pata Q received in a swap is safe. Blocked by 8 and Court Ward.",
            ),
            (
                "Pata Q · Queen of Spades",
                "The highest card (15). Playing it eliminates you, and Pikkupaha or Musta surma can force it out. Returning it to the bottom of the deck with a 10 is safe, as are swaps and gifts.",
            ),
            (
                "A · Fireball",
                "Pick any other living wizard — 8 Ward does not stop Fireballs. They discard their hand card, suffer its Fireball response, and draw a replacement if they survive.",
            ),
            (
                "The Jacks Recycle Once",
                "When all four Jacks are in the discard pile, shuffle them back into the deck — once per round. The fourth Jack's spell finishes first.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 2.0 · PAIR MAGIC",
        title: "Black & Protection Magic",
        sections: &[
            (
                "Forming a Pair",
                "You need two matching-colour 3–7s, or one 3–7 plus a Joker. Both cards are discarded. If that leaves you empty-handed, draw one fresh card before the spell resolves.",
            ),
            (
                "Black Magic · Spades & Clubs",
                "KIROTTU FIREBALL: take 1 HP, then Fireball two different targets. PIKKUPAHA: take 1–3 HP; one target discards and redraws (Pata Q = out). VELJARIHEITTO: take 1–3 HP; swap two other hands.",
            ),
            (
                "Protection Magic · Hearts & Diamonds",
                "TULIKILPI: deflects the next Jack aimed at you; its caster takes 1 HP. BUBBLE SHIELD: immune to black magic for the round. HOVIN TURVA: immune to J/Q/K spells until your next turn.",
            ),
            (
                "Pip-Sum Self-Damage",
                "3–7 cards use their printed value; a Joker counts as 3. Pip sum 6–8 costs 1 HP, 9–11 costs 2 HP, 12–13 costs 3 HP. Kirottu Fireball always costs 1 HP.",
            ),
            (
                "Targets & Wards",
                "Black magic ignores Court Ward but is blocked by 8 and Bubble Shield. Kirottu and Veijariheitto need two different valid targets; Pikkupaha needs one.",
            ),
            (
                "Self-Damage Timing",
                "Pay the self-damage first. A spell already paid for still resolves if its caster falls. Check whether the round has ended only after the whole action finishes.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 2.0 · MASTER VELEHO",
        title: "The Joker & Pata Q",
        sections: &[
            (
                "When the Joker Wakes",
                "A Joker can always pair with a 3–7. It can copy a spell only if two physical Aces are in the discard pile, or your other hand card is Pata Q.",
            ),
            (
                "Any Spell",
                "Copy 2, 8, 10, J, Q, K or A. A copied 10 returns two cards; a copied J uses the normal guess. It cannot copy 9 or join pair magic without a 3–7.",
            ),
            (
                "The Master's Defences",
                "A Joker cannot lose a 2 comparison. Final value 14: beats every King or lower, loses to Pata Q. In a Jack guess it must be guessed specifically as Joker.",
            ),
            (
                "Pata Q & the Joker",
                "Holding Pata Q unlocks the Joker's copied spell. A Joker is discarded as a Joker, never as an Ace. Wastapallo returns physical Aces only.",
            ),
            (
                "Wastapallo · Counter",
                "Ace or Joker given up to a Fireball: the attacker takes 2 HP and is out. All discarded physical Aces shuffle back into the deck. The target redraws. A reflected Joker stays discarded.",
            ),
            (
                "Round Completion",
                "A round also ends when all four Aces and both Jokers sit in the discard pile. Wastapallo can undo this. Check order: everyone fallen, sole survivor, empty deck, complete ritual.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 2.0 · QUICK REFERENCE",
        title: "Fireballs, Guess & Timing",
        sections: &[
            (
                "vs. 2–10 or 8",
                "Target discards, takes 1 HP, then redraws if alive. Always just 1 HP, whatever the card's pips.",
            ),
            (
                "vs. J · Narrin kosto",
                "Target takes 1 HP, then may guess the attacker's remaining hand. Normal Jack guess rules apply. Target redraws afterward.",
            ),
            (
                "vs. Q · Kuningattaren katse",
                "Target takes 1 HP, secretly views the attacker's remaining hand, then redraws.",
            ),
            (
                "vs. K or Pata Q",
                "K (Kruunun kilpi): target takes 1 HP; attacker hands over their remaining card and redraws. Pata Q (Musta surma): target takes 2 HP and is out.",
            ),
            (
                "vs. A or Joker · Wastapallo",
                "Attacker takes 2 HP and is out. All discarded physical Aces return to the deck. Target redraws.",
            ),
            (
                "Timing & Edge Cases",
                "Damage applies before any follow-up. A wrong guess never reveals the card. No legal targets means no spell. No safe play shows PASS. 8 and Court Ward expire at your next turn; Bubble Shield lasts the round.",
            ),
        ],
    },
];

pub const RULES_PAGE_COUNT: usize = RULES.len();
