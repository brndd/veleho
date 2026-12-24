//! Player-facing rules, in English, with the original Finnish spell names
//! kept as flavour. Every page is laid out as sections in two columns.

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
                "A Game of Nerve",
                "You are the Wanhin Wiisain — the oldest and wisest wizard — seated against three CPU rivals: Morvan, Selene and Azrael. Stay alive, out-guess your rivals, and be holding the highest card when the ritual ends. There is no multiplayer: this is a single-player duel of wits against the machine.",
            ),
            (
                "The Table",
                "Play uses a 54-card deck: 52 standard cards plus two Jokers. Every wizard starts with 20 HP and one secret hand card. You take the first turn. At the start of each turn you draw one card, so you hold two cards; you then play one (or a 3–7 pair) and keep the other. Your hand is never empty at the start of a turn — if it is, draw a fresh card.",
            ),
            (
                "Hit Points Instead of Shots",
                "The drinking-game penalties have become hit points. Each Fireball costs 1 HP; \"drink two fireballs\" costs 2 HP. Pikkupaha and Veijariheitto cost HP equal to the pair's pip sum. At the final showdown each loser takes a 2-HP shot. A wizard who reaches 0 HP collapses and is out of the ritual. Card-based eliminations still apply even at full health.",
            ),
            (
                "How the Ritual Ends",
                "The game ends at the end of any action when: (1) only one wizard remains alive; (2) the deck has no cards left; or (3) all four physical Aces and both Jokers are in the discard pile at the same time. If only one wizard lives, they win. Otherwise the surviving wizard(s) holding the highest final hand card win. Ties count as a win for everyone tied.",
            ),
            (
                "Card Strength",
                "For comparisons and the final showdown: Pata Q (15) beats Joker (14), which beats King (13), Queen (12), Jack (11), 10, 9, 8, 7, 6, 5, 4, 3, 2 and Ace (1). Suits do not break ties — two Kings tie, for example — except that the Queen of Spades is the unique Pata Q. Aces are low (value 1) despite their explosive spell.",
            ),
            (
                "Discarding & Drawing",
                "When a rule makes you give up, discard or return a hand card, place it face up in the discard pile and draw a replacement from the deck if you are still alive and empty-handed. (Giving up Pata Q kills you instead.) If the deck cannot supply a replacement, you simply have no hand card; the game will usually end as soon as the action finishes because the deck is spent.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 2.0 · NUMBER CARDS",
        title: "Two through Ten",
        sections: &[
            (
                "2 · Secret Comparison",
                "Choose another wizard, then secretly compare your remaining hand card with theirs. The owner of the lower card drops out of the ritual. A tie is a victory for both, so neither drops. A Joker in either hand cannot lose a comparison — neither wizard drops. Pata Q is the strongest card in a comparison. Wizards behind an 8 ward cannot be chosen.",
            ),
            (
                "3–7 · Pair Magic",
                "A 3, 4, 5, 6 or 7 has no spell on its own; playing one alone simply discards it. Two matching-colour 3–7 cards unlock pair magic: two black cards (Spades/Clubs) for BLACK MAGIC, or two red cards (Hearts/Diamonds) for PROTECTION MAGIC. A Joker may replace one of the two 3–7 cards. Playing a pair uses both cards and triggers the chosen spell.",
            ),
            (
                "8 · Octet Ward",
                "Playing an 8 raises a ward around you. Until the start of your next turn you cannot be chosen as the target of any spell: no 2 comparison, no Jack, Queen or King, no Fireball, and no black magic. You can still play normally on your turn. The ward fades automatically when your next turn begins.",
            ),
            (
                "9 · Mandatory",
                "If you hold a 9 together with a literal 3–7 card, you MUST play the 9. No other card may be played that turn. A Joker does not trigger this rule. If there is no 3–7 in your hand, the 9 has no spell — play it whenever you simply want to cycle it out and keep your other card.",
            ),
            (
                "10 · Draw Two, Return Two",
                "Play 10, draw two cards, then choose two cards from your hand to place on the bottom of the deck. Normally you keep exactly one card. If the deck has fewer than two cards, draw what you can and return the same number beyond the one you keep. Surrendering Pata Q to the bottom eliminates you; it is not returned to the deck.",
            ),
            (
                "Pairs at a Glance",
                "BLACK MAGIC (Spades + Clubs): Kirottu Fireball — take 1 damage and cast Fireball at two different wizards; Pikkupaha — take pip-sum damage, one wizard gives up their card and redraws; Veijariheitto — take pip-sum damage, two wizards swap hand cards. PROTECTION MAGIC (Hearts + Diamonds): Tulikilpi, Bubble Shield or Hovin turva. See Pair Magic for details.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 2.0 · COURT & ACES",
        title: "Jacks, Queens, Kings & Aces",
        sections: &[
            (
                "J · Jack's Guess",
                "Choose a valid wizard and name their hand card. You cannot guess a Jack. Pata Q must be guessed separately as \"Pata Q\" — guessing Queen does not catch it. A Joker is worth any card, so any legal guess catches a Joker. If the guess is right, the target drops out; if wrong, the card stays hidden. Jack is a face-card spell: 8 ward and Hovin turva block it, and Tulikilpi can deflect it.",
            ),
            (
                "Q · Queen's Gaze",
                "Choose a valid wizard and secretly look at their hand card. The card stays in their hand; only you see it, and the game marks it as SEEN on their panel until that hand changes. A Queen (including Pata Q) cannot be played as a harmless peek if it is Pata Q — Pata Q is covered next. Face-card spell.",
            ),
            (
                "K · King's Swap",
                "Choose a valid wizard and swap your remaining hand card with theirs. You have already played the King, so only one card of yours remains to trade. Whatever you receive is now your hand card; Pata Q received in a swap is safe. Face-card spell.",
            ),
            (
                "Pata Q · Queen of Spades",
                "The highest card in the game (strength 15): it beats a Joker and a King. You are immediately out if you PLAY Pata Q, or if you must GIVE IT UP — to Pikkupaha, to the bottom of the deck via 10, or as a Fireball response (Musta surma: 2 damage and out). Receiving Pata Q through a swap or gift is safe. Holding Pata Q lets you play a Joker regardless of Aces.",
            ),
            (
                "A · Fireball",
                "Choose another wizard who is not behind an 8 ward. Hovin turva does not stop Fireballs, and Bubble Shield does not stop them either. The target gives up their hand card face up, suffers the Fireball response printed on that card's rank, and draws a replacement if they survive. Fireball responses are listed on the final rules page.",
            ),
            (
                "The Jacks Recycle Once",
                "When all four Jacks have entered the discard pile, they are shuffled back into the deck — this happens once per game, and only once. The fourth Jack's own spell still finishes resolving. Later Jacks stay in the discard pile.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 2.0 · PAIR MAGIC",
        title: "Black & Protection Magic",
        sections: &[
            (
                "Forming a Pair",
                "You need exactly two cards in hand: two 3–7 cards of the same colour, or one 3–7 card plus a Joker. A black 3–7 with a red 3–7 is not a pair. Mixed schools do not combine. When you play a pair, both cards go to the discard pile; if that leaves you empty-handed, draw one fresh card immediately before the spell resolves.",
            ),
            (
                "Black Magic · Spades & Clubs",
                "KIROTTU FIREBALL (Cursed Fireball): Take 1 fire damage, then cast a Fireball at two different wizards. PIKKUPAHA (Lesser Evil): Take fire damage equal to the pair's pip sum. One chosen wizard gives up their hand card and draws a new one; if it was Pata Q, they are eliminated instead. VELJARIHEITTO (Rogue's Switch): Take pip-sum damage; two chosen wizards swap hand cards.",
            ),
            (
                "Protection Magic · Hearts & Diamonds",
                "TULIKILPI (Fire Shield): The next wizard who plays a Jack against you takes 1 fire damage and their guess is deflected. The shield is then consumed. BUBBLE SHIELD: For the rest of the game you can never be chosen as the target of black magic. HOVIN TURVA (Court Ward): Face-card spells (J, Q, K) cannot target you until the start of your next turn; Fireballs still can. A ward you already have cannot be stacked.",
            ),
            (
                "Pip Sums & the Joker",
                "A literal 3–7 contributes its printed value. A Joker substituting for the second card counts as a 3 for the pip sum, keeping Pikkupaha and Veijariheitto affordable. Example: 7 of Clubs + Joker is a black pair worth 10 pip-sum damage. Kirottu Fireball always costs its caster exactly 1 fire damage.",
            ),
            (
                "Targets & Wards",
                "Black magic cannot target a wizard behind an 8 ward or a permanent Bubble Shield. Hovin turva does NOT protect against black magic — it stops only face-card spells. Kirottu Fireball and Veijariheitto require two different valid targets; Pikkupaha requires one. If there are not enough valid targets, that spell cannot be chosen. For Kirottu Fireball, each Fireball resolves separately, even if the caster is knocked out by self-damage or by the first target's Wastapallo.",
            ),
            (
                "Self-Damage Timing",
                "For Pikkupaha and Veijariheitto, the caster pays the pip-sum damage first, then the effect still resolves — a spell already paid for finishes even if its caster collapses. All living wizards present still resolve their part. The game then checks for a sole survivor or another end condition once the whole action is complete.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 2.0 · MASTER VELEHO",
        title: "The Joker & Pata Q",
        sections: &[
            (
                "When the Joker Awakens",
                "A Joker may always be used as the substitute partner for a 3–7 card in pair magic. To play a Joker on its own as a copied spell, either (a) at least two physical Aces are currently in the discard pile, or (b) your other hand card is Pata Q. Wastapallo can return Aces to the deck and temporarily make the Joker dormant again.",
            ),
            (
                "Any Spell",
                "When played alone, a Joker copies the spell of a 2, 8, 10, J, Q, K or A: secret comparison, Octet Ward, draw two and return two, a guess (with its own guess), a peek, a hand swap, or a Fireball. It cannot copy a 9 (no spell) and cannot perform pair magic without a 3–7 partner. A copied 10 or J works exactly like the real card, including Pata Q's special guess and 10's danger.",
            ),
            (
                "The Master's Defences",
                "A Joker cannot be beaten in a 2 comparison — if either compared hand holds a Joker, neither wizard drops. At the final showdown a Joker is worth 14: it beats every King and lower card but loses to Pata Q. A Joker is worth \"any card\", so it can never dodge a Jack's guess — any legal guess catches it.",
            ),
            (
                "Pata Q & the Joker",
                "Holding Pata Q alongside the Joker unlocks the Joker's copied spell. Play the Joker to keep Pata Q safely in hand; playing Pata Q still eliminates you. A Joker played or discarded as a Joker counts as a Joker in the discard pile, never as an Ace, even if it copied an Ace. Wastapallo returns physical Aces only.",
            ),
            (
                "Wastapallo · Counter-Fireball",
                "When the recipient of a Fireball gives up an Ace or a Joker, Wastapallo erupts: the attacker takes 2 fire damage and drops out of the ritual. Every physical Ace currently in the discard pile — including the reflected Ace or an Ace discarded from the attacker's hand — is shuffled back into the deck. The target then draws a replacement. A reflected Joker stays in the discard pile.",
            ),
            (
                "Ritual Completion",
                "One way for the game to end is when all four physical Aces and both Jokers are in the discard pile at the same time. Wastapallo can undo this by pulling Aces back into the deck. After any action, the game checks in order: everyone fallen, sole survivor, empty deck, complete ritual. The showdown rules stay the same: highest surviving hand card wins, ties are victories.",
            ),
        ],
    },
    RulePage {
        kicker: "VELEHO 2.0 · QUICK REFERENCE",
        title: "Fireballs, Guess & Timing",
        sections: &[
            (
                "Fireball vs. 2–10 or 8",
                "The target gives up their card, takes 1 fire damage, then draws a replacement. Example: a Fireball hitting a 7 costs the target 7 of their fiery HP. If the damage knocks them to 0 HP they collapse; no replacement is drawn.",
            ),
            (
                "Fireball vs. J · Narrin kosto",
                "The target takes 1 fire damage, then may guess the attacker's remaining hand card. The target may decline; the guess follows normal Jack rules — no Jack guess, Pata Q separate, any guess catches a Joker. A correct guess eliminates the attacker. The target then draws a replacement.",
            ),
            (
                "Fireball vs. Q · Kuningattaren katse",
                "The target takes 1 fire damage and secretly looks at the attacker's remaining hand. In this game the card is shown to you and noted on the attacker's panel. Then the target draws a replacement.",
            ),
            (
                "Fireball vs. K or Pata Q",
                "K · Kruunun kilpi: the target takes 1 damage; the attacker hands their own remaining hand card to the target and draws a fresh one. Pata Q · Musta surma: the target takes 2 damage and is immediately out of the ritual, regardless of remaining HP.",
            ),
            (
                "Fireball vs. A or Joker · Wastapallo",
                "The attacker takes 2 fire damage and is knocked out of the ritual. All physical Aces in the discard pile are shuffled back into the deck. The target then draws a replacement.",
            ),
            (
                "General Timing & Edge Rulings",
                "Damage is applied before the follow-up of a 2–10/J/Q/K Fireball response: if it knocks the target to 0 HP, the revenge guess, gaze or card gift does not happen. A wrong guess never reveals the card. A Joker counts as any guessed value. A spell with no legal target cannot be played; if you have no safe legal play, a PASS button appears. Playing Pata Q asks for confirmation first. Old round-wards (8, Hovin turva) expire at the start of your own next turn; Tulikilpi waits until triggered; Bubble Shield lasts the whole game.",
            ),
        ],
    },
];

/// Short rules text used in hover-like info and README generation if needed.
pub const RULES_PAGE_COUNT: usize = RULES.len();
