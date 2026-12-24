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
                "Every card is a trade-off: pressure (Fireball, Ninth Wave, black magic, Clubs), defence (wards, healing, protection), information (Gaze, Guess, Ransom) or card advantage (Reclaim, Windfall, Rogue's Heist).",
            ),
            (
                "Knockouts",
                "Damage removes HP; at 0 HP a wizard is out. Last wizard standing wins the round. If everyone falls, nobody wins it.",
            ),
            (
                "Card Strength",
                "For duels: Cursed Queen (15) > Joker (14) > K (13) > Q (12) > J (11) > 10 … 2 > Ace (1). Suits never break ties. Strength is separate from a card's effect.",
            ),
            (
                "Rising Stakes",
                "When the deck runs dry, shuffle the discard pile back in and the stakes rise. Each Rising Stakes level adds +1 to all card damage dealt to rivals, so rounds always end.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · ACES & NUMBER CARDS",
        title: "Ace Through Ten",
        sections: &[
            (
                "A · Fireball",
                "Deal 2 fire damage to any rival. Simple, direct and always useful — though an Ace is the weakest card to wager in a duel.",
            ),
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
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · THE COURT OF SPADES & HEARTS",
        title: "Every Face Card Is Unique",
        sections: &[
            (
                "Jack of Spades · Jack's Guess",
                "Name a rank against a rival (never Jack; Cursed Queen and Joker each need their own guess). Hit: they discard one and take 2 fire damage. Miss: you take 1 fire damage (Fool's Revenge).",
            ),
            (
                "Queen of Spades · Cursed Queen",
                "The strongest card (15), and unplayable. If it is discarded from your hand — by Guess, Lesser Evil, Shakedown or a forced Command — you are eliminated. Bottom it, gift it, or lose it to theft to be safe.",
            ),
            (
                "King of Spades · King's Hex",
                "Hex a rival until the end of your next turn. Every time the hexed rival takes damage, they take 1 extra — from any source, including their own self-costs and reflected hits. Fire Shield prevents the hit before the Hex applies. Ends early if either wizard falls.",
            ),
            (
                "Jack of Hearts · Jack's Vow",
                "Restore 2 HP and gain 2 Ward. A simple, reliable swing that blunts the next attack.",
            ),
            (
                "Queen of Hearts · Queen's Mercy",
                "Restore 3 HP to yourself; every living rival also restores 1 HP. A strong rescue when you are low, weaker when rivals are already healthy.",
            ),
            (
                "King of Hearts · King's Gift",
                "You and the target each secretly choose one card to give; both are swapped. Dump Cursed Queen on someone — or beware a rival dumping it on you.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · THE COURT OF DIAMONDS & CLUBS",
        title: "Fortune and Iron",
        sections: &[
            (
                "Jack of Diamonds · Jack's Windfall",
                "Draw 2 cards. Pure card advantage — and a fast way to reach the next Rising Stakes if the deck is thin.",
            ),
            (
                "Queen of Diamonds · Queen's Gaze",
                "Secretly look at the target's whole hand. Every card is marked SEEN on their panel and remembered for you until it leaves their hand.",
            ),
            (
                "King of Diamonds · King's Ransom",
                "Look at a rival's hand and take one card of your choice into yours. That rival then draws a replacement from the deck. Stealing Cursed Queen is safe for you.",
            ),
            (
                "Jack of Clubs · Jack's Shakedown",
                "Choose a rival. They discard their lowest-strength card and take 1 fire damage. If Cursed Queen is their only card it is the lowest — forced out, and its curse claims them.",
            ),
            (
                "Queen of Clubs · Queen's Command",
                "Choose a rival. They must either discard their highest-strength card or take 2 fire damage. If you are targeted, you choose in a prompt. A Cursed Queen holder who yields is eliminated; refusing keeps the card but takes the hit.",
            ),
            (
                "King of Clubs · King's Standard",
                "Deal 1 fire damage to every rival and gain 1 Ward for each rival struck. Fire Shield turns a hit back on you and denies that rival's Ward. The Standard still hits the others if you fall.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · PAIR MAGIC & TIMING",
        title: "Black & Protection Magic",
        sections: &[
            (
                "Pairs at a Glance",
                "A pair is two 3–7s of one colour (Spades/Clubs = Black, Hearts/Diamonds = Protection). With several, the pair spends the two lowest-pip cards; a Joker fills in (as 3 pips) only when exactly one literal partner is held.",
            ),
            (
                "Black Magic · Spades & Clubs",
                "CURSED FIREBALL: take 1 damage; deal 3 fire damage to each of two different rivals. LESSER EVIL: take 1–3 damage; one rival discards their highest card and takes 2 fire damage.",
            ),
            (
                "Rogue's Heist · Pip-Sum Theft",
                "Take 1–3 damage. Look at a rival's hand and steal one card of your choice into yours. The victim keeps the rest and loses the card; costs no damage to the victim.",
            ),
            (
                "Protection · Hearts & Diamonds",
                "FIRE SHIELD: the next damage a rival's card deals you is prevented and dealt to them (ends when triggered or at your next turn). MENDING BUBBLE: restore 4 HP. COURT WARD: until your next turn rivals cannot target you with any card.",
            ),
            (
                "Pip-Sum Self-Damage",
                "Black spells use the pair's printed pips (Joker = 3): 6–8 pips cost 1 HP, 9–11 cost 2 HP, 12–14 cost 3 HP. Ward absorbs this cost. Cursed Fireball always costs 1.",
            ),
            (
                "Ward, Timing & Fire Shield",
                "Ward absorbs any damage 1-for-1 and never expires. Fire Shield reflects any rival card damage — including duel losses, Standard hits and a refused Command — but not self-costs or Fool's Revenge. Self-costs are paid first; spells still resolve if the caster falls.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · JOKER & BLUFFS",
        title: "Reading the Table",
        sections: &[
            (
                "Joker · Master Veleho",
                "Play the Joker as any basic spell: Stoke, 2, 8, 9, 10 or A — or pair it with any 3–7 as a 3-pip partner. It cannot copy court cards. In a duel it is strength 14, losing only to Cursed Queen.",
            ),
            (
                "Wager Wars",
                "A duel is a mind game: sacrifice a weak card and lose little, or wager a champion to win 2 damage and strip a card. Against a likely sacrifice, even a modest wager wins.",
            ),
            (
                "Guessing Wisely",
                "Jack's Guess is a priced bet. A blind guess risks 1 damage for 2 plus a discarded card. Peek with Queen's Gaze or King's Ransom first, or guess a card a rival just revealed and kept.",
            ),
            (
                "What Reveals",
                "Played and discarded cards are public. Duel wagers, gifts received, King's Ransom picks and stolen cards are seen by the wizards involved — and by you when you are one of them.",
            ),
            (
                "SEEN Notes",
                "Cards you have seen in a rival's hand stay face-up on their panel until they leave that hand. A rival's hand count is always visible as card backs.",
            ),
            (
                "Reading Cursed Queen & Hexes",
                "A rival who grows bold in duels may hold Cursed Queen. Guess it, strip it with Lesser Evil, Shakedown or Command, or steal it safely with King's Ransom. Hex a rival before a damage spell or when rivals are likely to fight each other.",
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
                "Spades Court",
                "Spades: Jack's Guess names a rank; hit = discard + 2 damage, miss = 1 self-damage. Cursed Queen is unplayable 15; discarded = eliminated. King's Hex gives the target +1 damage per hit until the end of your next turn.",
            ),
            (
                "Hearts Court",
                "Hearts: Jack's Vow restores 2 HP and gains 2 Ward. Queen's Mercy restores 3 HP; each rival restores 1. King's Gift is a simultaneous secret swap of one card each.",
            ),
            (
                "Diamonds & Clubs",
                "Diamonds: Windfall draws 2; Gaze views a whole hand; Ransom takes a card and the victim draws a replacement. Clubs: Shakedown discards lowest + 1 damage; Command discards highest or takes 2 damage; Standard deals 1 to each rival and gives 1 Ward per hit.",
            ),
            (
                "Joker · Statuses · Edges",
                "Joker copies Stoke, 2, 8, 9, 10 or A (never court cards) or pairs as a 3. Cursed Queen cannot be played. Court Ward blocks targeted cards; global effects still hit. No legal play shows PASS.",
            ),
        ],
    },
];

pub const RULES_PAGE_COUNT: usize = RULES.len();
