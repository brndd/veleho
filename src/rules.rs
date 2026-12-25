//! Player-facing rules for VELEHO 3.0, in plain English.
//! Page 1 is a one-minute quickstart; the remaining pages hold the details.
//! Every page is laid out as short sections in two columns.

pub struct RulePage {
    pub kicker: &'static str,
    pub title: &'static str,
    pub sections: &'static [(&'static str, &'static str)],
}

pub const RULES: &[RulePage] = &[
    RulePage {
        kicker: "VELEHO 3.0 · RULES QUICKSTART",
        title: "How to Play in One Minute",
        sections: &[
            (
                "Your Goal",
                "Be the last wizard standing to win a round. Win 3 rounds to take the best-of-five match. You start with 10 HP against Morvan, Selene and Azrael.",
            ),
            (
                "Your Turn",
                "Draw 1 card. Once per turn, you may Stoke a 3–7 for free: discard it and draw a replacement without ending your turn. Then play 1 card — or spend a chosen 3–7 plus any same-colour non-face card (A through 10) or a Joker as a pair. Prompts handle targets and answers.",
            ),
            (
                "Reading a Card",
                "A card's number is its strength in duels, from Ace (1) up to King (13); Joker is 14 and Cursed Queen is 15. Select any card to read its effect — you never need to memorise it.",
            ),
            (
                "What's in the Deck",
                "Non-face cards (A through 10) are simple spells. Choose a 3–7 plus any same-colour non-face card or a Joker to cast Black or Protection Magic; the pair's pip sum sets its power. Every Jack, Queen and King is a unique court card. Jokers copy basic spells. Cursed Queen cannot be played.",
            ),
            (
                "Stay Alive",
                "Damage lowers HP; at 0 HP you are out. Ward absorbs damage, healing restores HP, Fire Shield turns a hit back, and Court Ward blocks targeted cards. Cursed Queen is a lethal hot potato.",
            ),
            (
                "Rising Stakes",
                "When the deck empties, the discard pile is reshuffled and the stakes rise: all card damage to rivals increases by 1. The top bar tracks the stakes, deck and Cursed Queen. Details follow on the next pages.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · DETAILS · NUMBER CARDS",
        title: "Simple Spells: Ace to Ten",
        sections: &[
            (
                "A · Fireball",
                "Deal 2 fire damage to any rival. An Ace is also the weakest card to wager in a duel.",
            ),
            (
                "2 · Duel",
                "Challenge a rival: both secretly wager a card. Higher strength wins; the loser discards their wager and takes 2 fire damage. Ties do nothing, and the winner keeps their wager.",
            ),
            (
                "3–7 · Stoke or Pair",
                "Stoke once per turn: discard it and draw a replacement without ending your turn. Or choose it with any non-face card of the same colour (A through 10) or a Joker to cast Black or Protection Magic. You pick both cards; face cards cannot join.",
            ),
            (
                "8 · Octet Ward",
                "Gain 3 Ward. Ward absorbs any damage, 1 for 1, until spent.",
            ),
            (
                "9 · Ninth Wave",
                "Deal 1 fire damage to every rival — or 2 if only one rival remains. Court Ward does not stop it; Ward does.",
            ),
            (
                "10 · Reclaim",
                "Draw 2 cards, then put 1 card from your hand on the bottom of the deck. A safe place to bury Cursed Queen, and your hand grows by one.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · DETAILS · THE COURT & JOKER",
        title: "Every Face Card Is Unique",
        sections: &[
            (
                "Spades: Secrets & Curses",
                "Jack's Guess: name a rank; hit = discard it + 2 damage, miss = 1 damage to you. Cursed Queen: unplayable 15; if discarded from your hand you are eliminated. King's Hex: a rival takes +1 damage per hit until the end of your next turn.",
            ),
            (
                "Hearts: Mercy & Gifts",
                "Jack's Vow: restore 2 HP and gain 2 Ward. Queen's Mercy: restore 5 HP; every living rival restores 1 HP. King's Gift: both secretly give one card, then swap.",
            ),
            (
                "Diamonds: Fortune & Sight",
                "Jack's Windfall: draw 2 cards. Queen's Gaze: secretly view a rival's whole hand. King's Ransom: take any card from their hand; they draw a replacement from the deck.",
            ),
            (
                "Clubs: Iron & Command",
                "Jack's Shakedown: rival discards their lowest card and takes 1 damage. Queen's Command: rival discards their highest card or takes 2 damage. King's Standard: 1 damage to every rival, +1 Ward for each rival struck.",
            ),
            (
                "Joker · Master Veleho",
                "Play as Stoke (once per turn, keeps your turn), 2, 8, 9, 10 or Fireball — never a court card — or stand in as a 3-pip partner for any 3–7. Strength 14 in duels.",
            ),
            (
                "Targets & Information",
                "Targeted cards need a living rival (and cards in hand when the effect uses them). Anything you have seen in a rival's hand stays marked SEEN on their panel; the discard pile and chronicle are always public.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 3.0 · DETAILS · PAIR MAGIC & FINE PRINT",
        title: "Pair Magic, Statuses & Timing",
        sections: &[
            (
                "Pairs at a Glance",
                "Select a 3–7 magic card, choose one of its three spells, then click a highlighted partner in hand — ineligible cards dim. One 3–7 plus any same-colour non-face card (A through 10) or Joker (3 pips). Spades/Clubs = Black Magic; Hearts/Diamonds = Protection Magic. Face cards cannot partner. Pips add both cards: 4–8 low, 9–12 mid, 13–17 high. Finalize in the panel or click a rival target.",
            ),
            (
                "Black Magic · Spades & Clubs",
                "Cursed Fireball: take 1 damage; deal 2 / 3 / 4 fire damage by tier to two rivals — or to the sole remaining rival if only one is left. Lesser Evil: take 1 / 2 / 3 damage by tier; one rival discards their highest card and takes 2 damage. High pips power Fireball; low pips cut self-cost.",
            ),
            (
                "Rogue's Heist · Pip-Cost Theft",
                "Take 1 / 2 / 3 damage by tier. Look at a rival's hand and steal one card of your choice into yours. You remember the rest of their hand. Low pips keep the cost at 1.",
            ),
            (
                "Protection Magic · Hearts & Diamonds",
                "Fire Shield: prevent the next rival card damage and reflect it +0 / +1 / +2 by tier. Mending Bubble: restore 3 / 4 / 5 HP. Court Ward: untargetable until your next turn, plus 0 / 1 / 2 Ward. Higher pips strengthen all three.",
            ),
            (
                "Ward, Self-Damage & Timing",
                "Stoke (also via Joker) is free once per turn: discard 1, draw 1, keep your turn. Every other play ends your turn. Black-pair self-damage is 1 HP for 4–8 pips, 2 for 9–12, 3 for 13–17; Ward absorbs any damage, 1 for 1, including self-costs. Fire Shield reflects rival card damage, never self-costs; costs are paid first and the spell still resolves if the caster falls.",
            ),
            (
                "Hex, Command & Cursed Queen",
                "King's Hex adds +1 to every damage event on its target; a hit prevented by Fire Shield is not amplified. A refused Queen's Command deals 2 card damage (Rising Stakes, Fire Shield and Hex apply). A Cursed Queen forced out by Guess, Lesser Evil, Shakedown or Command eliminates its holder; gifting, ransoming, stealing or bottoming it is safe.",
            ),
        ],
    },
];

pub const RULES_PAGE_COUNT: usize = RULES.len();
