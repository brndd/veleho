//! Player-facing rules for VELEHO 3.0 — Cinder Gambit, in plain English.
//! Every page is laid out as short sections in two columns.

pub struct RulePage {
    pub kicker: &'static str,
    pub title: &'static str,
    pub sections: &'static [(&'static str, &'static str)],
}

pub const RULES: &[RulePage] = &[
    RulePage {
        kicker: "VELEHO 3.0 · CINDER GAMBIT",
        title: "The Duel of Wits",
        sections: &[
            (
                "Best of Five",
                "Win 3 rounds to claim the match; after 5 rounds the most round wins takes it. Each round deals a fresh 54-card deck and restores everyone to 10 HP.",
            ),
            (
                "Your Turn",
                "You hold 4 secret cards against Morvan, Selene and Azrael. At the start of your turn draw 1 card, then play 1 card — or 2 cards as a pair ritual.",
            ),
            (
                "Four Roads to Victory",
                "Every card is a trade-off: pressure (Fireball, Ninth Wave, black magic), defence (wards, protection), information (peeks, guesses) or card advantage (Reclaim, Stoke).",
            ),
            (
                "Knockouts",
                "Damage removes HP; at 0 HP a wizard is out. Last wizard standing wins the round. If everyone falls, nobody wins it.",
            ),
            (
                "Card Strength",
                "For duels: Cursed Queen (15) > Joker (14) > K (13) > Q (12) > J (11) > 10 … 2 > Ace (1). Suits never break ties. Strength is separate from a card's spell.",
            ),
            (
                "Rising Stakes",
                "When the deck runs dry, shuffle the discard pile back in and the stakes rise. Each Rising Stakes level adds +1 to all card damage dealt to rivals, so rounds always end.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · NUMBER CARDS",
        title: "Two through Ten",
        sections: &[
            (
                "2 · Duel",
                "Both wager a card face down; higher strength wins. The loser discards their wager and takes 2 fire damage. Ties do nothing. Wagers are revealed, and the winner keeps theirs.",
            ),
            (
                "3–7 · Stoke or Pair",
                "Alone, discard a 3–7 to draw a replacement. Or hold two 3–7s of one colour — or one 3–7 plus a Joker — and spend both as Black (Spades/Clubs) or Protection (Hearts/Diamonds) Magic.",
            ),
            (
                "8 · Octet Ward",
                "Gain 3 Ward. Ward absorbs any damage, from any source, 1 for 1, and stays until spent. It even pays black-magic costs.",
            ),
            (
                "9 · Ninth Wave",
                "Deal 1 fire damage to every rival — or 2 if only one rival remains. It cannot be dodged by Court Ward, though Ward still absorbs it.",
            ),
            (
                "10 · Reclaim",
                "Draw 2 cards, then put 1 card from your hand on the bottom of the deck. Cursed Queen returned there is safe, and your hand grows by one.",
            ),
            (
                "Pairs at a Glance",
                "The two lowest-pip cards of the pair colour are spent (a Joker fills in only when one literal partner is held). Spells are detailed on page 4.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · COURT & CURSED QUEEN",
        title: "Jacks, Queens, Kings & Aces",
        sections: &[
            (
                "J · Jack's Guess",
                "Name a rank (never Jack; Cursed Queen and Joker each need their own guess). If the target holds it, they discard one and take 2 fire damage. If not, you take 1 fire damage.",
            ),
            (
                "Q · Queen's Gaze",
                "Secretly look at the target's whole hand. Every card is marked SEEN on their panel and remembered for you until it leaves their hand.",
            ),
            (
                "K · King's Gift",
                "You and the target each secretly choose one card to give; both are swapped. Dump a curse on someone — or beware a rival dumping Cursed Queen on you.",
            ),
            (
                "Cursed Queen · Queen of Spades",
                "The strongest card (15). It cannot be played. If it is discarded from your hand (Lesser Evil, Jack's Guess) you are eliminated. Bottom it with 10, gift it, or lose it to a theft to be safe.",
            ),
            (
                "Cursed Queen in Duels",
                "Cursed Queen may be wagered in a duel. It always wins and returns to your hand, so its holder cannot lose a duel — but it clogs a hand slot and invites guess attacks.",
            ),
            (
                "A · Fireball",
                "Deal 2 fire damage to any rival. Simple, direct and always useful — though an Ace is the weakest card to wager in a duel.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · PAIR MAGIC",
        title: "Black & Protection Magic",
        sections: &[
            (
                "Black Magic · Spades & Clubs",
                "CURSED FIREBALL: take 1 damage; deal 3 fire damage to each of two different rivals. LESSER EVIL: take 1–3 damage; one rival discards their highest card and takes 2 fire damage.",
            ),
            (
                "ROGUE'S HEIST · PIP-SUM THEFT",
                "Take 1–3 damage. Look at a rival's hand and steal one card of your choice into yours. Costs no damage to the victim, but wins card quality and information.",
            ),
            (
                "Protection · Hearts & Diamonds",
                "FIRE SHIELD: the next damage a rival's card deals you is prevented and dealt to them (ends when triggered or at your next turn).",
            ),
            (
                "Mending Bubble & Court Ward",
                "MENDING BUBBLE restores 4 HP (up to 10). COURT WARD: until your next turn rivals cannot target you with any card.",
            ),
            (
                "Pip-Sum Self-Damage",
                "Black spells use the pair's printed pips (Joker = 3): 6–8 pips cost 1 HP, 9–11 cost 2 HP, 12–14 cost 3 HP. Ward absorbs this cost. Cursed Fireball always costs 1.",
            ),
            (
                "Timing",
                "Self-damage is paid first, but the spell still resolves if the caster falls. Ward, not Fire Shield, absorbs self-damage and failed guesses.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · JOKER & BLUFFS",
        title: "Reading the Table",
        sections: &[
            (
                "Joker · Master Veleho",
                "Play the Joker as any spell: Stoke, 2, 8, 9, 10, J, Q, K or A — or pair it with any 3–7 as a 3-pip partner. In a duel it is strength 14, losing only to Cursed Queen.",
            ),
            (
                "Wager Wars",
                "A duel is a mind game: sacrifice a weak card and lose little, or wager a champion to win 2 damage and strip a card. Against a likely sacrifice, even a modest wager wins.",
            ),
            (
                "Guessing Wisely",
                "Jack's Guess is a priced bet. A blind guess risks 1 damage for 2 plus a discarded card. Peek with Q first, or guess a card a rival just revealed and kept.",
            ),
            (
                "What Reveals",
                "Played and discarded cards are public. Duel wagers, gifts received and stolen cards are seen by the wizards involved — and by you when you are one of them.",
            ),
            (
                "SEEN Notes",
                "Cards you have seen in a rival's hand stay face-up on their panel until they leave that hand. A rival's hand count is always visible as card backs.",
            ),
            (
                "Reading Cursed Queen",
                "Someone who suddenly grows confident in duels may hold Cursed Queen. If you know they do, guess Cursed Queen with a Jack, strip it with Lesser Evil, or simply decline the duel.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · QUICK REFERENCE",
        title: "Every Card at a Glance",
        sections: &[
            (
                "A · 2 · 9",
                "A: 2 fire damage to one rival. 2: hidden wager duel — loser discards their wager and takes 2 fire damage. 9: 1 fire damage to every rival (2 if one remains).",
            ),
            (
                "3–7 · 8 · 10",
                "3–7: Stoke (discard, draw 1) or pair ritual. 8: gain 3 Ward. 10: draw 2, put 1 card on the bottom of the deck.",
            ),
            (
                "J · Q · K",
                "J: name a rank; hit = 2 damage + discard, miss = 1 damage to you. Q: secretly view a whole hand. K: simultaneous secret card swap.",
            ),
            (
                "Joker · Cursed Queen",
                "Joker copies any spell or pairs as a 3. Cursed Queen cannot be played; it wins every duel, is safely bottomed or gifted, and eliminates its holder if forced out.",
            ),
            (
                "Rising Stakes",
                "Each time the deck is rebuilt from the discard pile, all card damage dealt to rivals increases by 1. Self-damage costs and Fool's Revenge are never increased.",
            ),
            (
                "Edge Cases",
                "Targets must be living, have cards when the effect needs them, and not behind Court Ward. No legal play shows PASS. An empty hand draws one fresh card after acting.",
            ),
        ],
    },
];

pub const RULES_PAGE_COUNT: usize = RULES.len();
