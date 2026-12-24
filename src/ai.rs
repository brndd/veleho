//! Heuristic AI for the three CPU wizards in VELEHO 3.0.
//!
//! The AI only uses public information plus cards it has genuinely seen and
//! remembers (Queen's Gaze, duel wagers, King's Gifts, plunder, peeks). It
//! weighs every legal play against a common value scale (damage, self-harm,
//! wards, information, card advantage) and solves the simultaneous duel
//! wager subgame with a simple mixed-strategy opponent model.
#![allow(dead_code)]

use std::collections::HashSet;

use crate::game::*;

#[derive(Clone, Debug)]
enum AiMove {
    Stoke(usize),
    Eight(usize),
    Nine(usize),
    Ten(usize),
    Ace(usize, usize),
    Two(usize, usize),
    Jack(usize, usize, Guess),
    Queen(usize, usize),
    King(usize, usize),
    JokerCopy(usize, CopySpell, Option<usize>, Option<Guess>),
    BlackPair(BlackSpell, Vec<usize>),
    RedPair(RedSpell),
}

/// Intrinsic value of holding a card (used for gifting, bottoming, stoking,
/// losing a wager and estimating the value of stripping an opponent's card).
fn keep_value(card: Card) -> f32 {
    if card.is_cursed_queen() {
        30.0
    } else if card.is_joker() {
        94.0
    } else {
        match card.rank {
            Rank::Ace => 70.0,
            Rank::Two => 64.0,
            Rank::Three => 30.0,
            Rank::Four => 32.0,
            Rank::Five => 34.0,
            Rank::Six => 36.0,
            Rank::Seven => 38.0,
            Rank::Eight => 56.0,
            Rank::Nine => 58.0,
            Rank::Ten => 72.0,
            Rank::Jack => 50.0,
            Rank::Queen => 54.0,
            Rank::King => 42.0,
            Rank::Joker => 94.0,
        }
    }
}

/// Value of a card to someone who just stole it (Cursed Queen is a liability first).
fn steal_keep(card: Card) -> f32 {
    if card.is_cursed_queen() {
        24.0
    } else {
        keep_value(card)
    }
}

/// Cards `viewer` does not know the location of: not in their own hand, not
/// in the public discard, and not remembered in any opponent's hand.
fn unseen_pool(game: &Game, viewer: usize) -> Vec<Card> {
    let mut excluded: HashSet<u8> = HashSet::new();
    for c in &game.players[viewer].hand {
        excluded.insert(c.id);
    }
    for c in &game.discard {
        excluded.insert(c.id);
    }
    if viewer == HUMAN {
        // The human seat in simulations shares the human notes.
        for v in game.human_notes.values() {
            for c in v {
                excluded.insert(c.id);
            }
        }
    } else {
        for v in game.ai_memory[viewer].known.values() {
            for c in v {
                excluded.insert(c.id);
            }
        }
    }
    Card::full_deck()
        .into_iter()
        .filter(|c| !excluded.contains(&c.id))
        .collect()
}

fn pool_counts(pool: &[Card]) -> [i32; 16] {
    let mut counts = [0i32; 16];
    for c in pool {
        let s = c.strength().clamp(1, 15) as usize;
        counts[s] += 1;
    }
    counts
}

/// Probability that `viewer`'s memory of `target` is the whole hand.
fn hand_fully_known(game: &Game, viewer: usize, target: usize) -> bool {
    let n = game.players[target].hand.len();
    let known = if viewer == HUMAN {
        game.human_notes.get(&target).map(|v| v.len()).unwrap_or(0)
    } else {
        game.ai_memory[viewer]
            .known
            .get(&target)
            .map(|v| v.len())
            .unwrap_or(0)
    };
    n > 0 && known >= n
}

impl Game {
    // ---- basic valuations ---------------------------------------------------

    pub(crate) fn ai_known(&self, viewer: usize, target: usize) -> Vec<Card> {
        if viewer == HUMAN {
            self.human_notes.get(&target).cloned().unwrap_or_default()
        } else {
            self.ai_memory[viewer]
                .known
                .get(&target)
                .cloned()
                .unwrap_or_default()
        }
    }

    fn persona_bias(persona: AiPersona, mv: &AiMove) -> f32 {
        match (persona, mv) {
            (AiPersona::Ember, AiMove::Ace(..)) => 7.0,
            (AiPersona::Ember, AiMove::BlackPair(BlackSpell::CursedFireball, _)) => 7.0,
            (AiPersona::Ember, AiMove::BlackPair(BlackSpell::LesserEvil, _)) => 4.0,
            (AiPersona::Ember, AiMove::Two(..)) => 6.0,
            (AiPersona::Ember, AiMove::Queen(..)) => -2.0,
            (AiPersona::Ember, AiMove::RedPair(RedSpell::MendingBubble)) => -2.0,
            (AiPersona::Moon, AiMove::Queen(..)) => 6.0,
            (AiPersona::Moon, AiMove::BlackPair(BlackSpell::CursedFireball, _)) => -4.0,
            (AiPersona::Moon, AiMove::RedPair(RedSpell::FireShield)) => 5.0,
            (AiPersona::Moon, AiMove::RedPair(RedSpell::MendingBubble)) => 5.0,
            (AiPersona::Moon, AiMove::RedPair(RedSpell::CourtWard)) => 4.0,
            (AiPersona::Moon, AiMove::Eight(..)) => 3.0,
            (AiPersona::Veil, AiMove::JokerCopy(..)) => 4.0,
            (AiPersona::Veil, AiMove::King(..)) => 3.0,
            (AiPersona::Veil, AiMove::Two(..)) => 3.0,
            (AiPersona::Veil, AiMove::BlackPair(BlackSpell::RoguesHeist, _)) => 4.0,
            _ => 0.0,
        }
    }

    /// How dangerous `target` looks to `viewer`.
    fn threat_of(&self, viewer: usize, target: usize) -> f32 {
        let p = &self.players[target];
        let mut s = 18.0 + p.hand.len() as f32 * 5.0 + p.hp as f32 * 1.3 + p.ward as f32 * 1.7;
        for c in self.ai_known(viewer, target) {
            s += keep_value(c) * 0.14;
        }
        if p.fire_shield {
            s += 3.0;
        }
        if p.court_ward {
            s += 2.0;
        }
        s
    }

    /// Positive "badness" of `pid` taking `amount` damage from their own
    /// card, a failed guess or another non-reflectable source. Ward soaks
    /// first.
    fn self_harm_cost(&self, pid: usize, amount: i32) -> f32 {
        if amount <= 0 {
            return 0.0;
        }
        let p = &self.players[pid];
        let absorbed = p.ward.min(amount);
        let through = amount - absorbed;
        if through >= p.hp {
            return 250.0;
        }
        let mut c = absorbed as f32 * 5.0 + through as f32 * 9.0;
        if p.hp - through <= 2 {
            c += 12.0;
        }
        c
    }

    /// Value of dealing `amount` damage to `target` (including lethal
    /// bonuses and the Fire Shield reflection danger).
    fn damage_payoff(&self, source: usize, target: usize, amount: i32) -> f32 {
        if amount <= 0 {
            return 0.0;
        }
        let t = &self.players[target];
        if target != source && t.fire_shield {
            // Reflected back on the source; also burns off their shield.
            return -self.self_harm_cost(source, amount) - 5.0 + 3.0;
        }
        let eff = t.hp + t.ward;
        if amount >= eff {
            160.0 + 2.0 * t.hand.len() as f32 + self.threat_of(source, target) * 0.12
        } else {
            amount as f32 * 9.5
                + if eff - amount <= 2 { 9.0 } else { 0.0 }
                + if eff <= 4 { 5.0 } else { 0.0 }
        }
    }

    fn avg_unseen_keep(&self, viewer: usize) -> f32 {
        let pool = unseen_pool(self, viewer);
        if pool.is_empty() {
            return 44.0;
        }
        pool.iter().map(|c| keep_value(*c)).sum::<f32>() / pool.len() as f32
    }

    /// Estimated chance that `target` currently holds Cursed Queen, from `viewer`'s
    /// information only.
    fn cursed_queen_chance(&self, viewer: usize, target: usize) -> f32 {
        let qs = Card::from_id(11);
        if self.players[viewer].hand.contains(&qs) || self.discard.contains(&qs) {
            return 0.0;
        }
        let known = self.ai_known(viewer, target);
        if known.contains(&qs) {
            return 1.0;
        }
        if hand_fully_known(self, viewer, target) {
            return 0.0;
        }
        let pool = unseen_pool(self, viewer);
        if pool.is_empty() || !pool.contains(&qs) {
            return 0.0;
        }
        let unknown_target = self.players[target]
            .hand
            .len()
            .saturating_sub(known.len())
            .min(pool.len());
        unknown_target as f32 / pool.len() as f32
    }

    // ---- duel wager model ---------------------------------------------------

    /// Distribution over the strength (1..15) of `target`'s wager when
    /// `viewer` anticipates it, mixing a "sacrifice the weakest" strategy
    /// with a "fight with the strongest" strategy.
    fn wager_strength_distribution(&self, viewer: usize, target: usize) -> [f32; 16] {
        let known = self.ai_known(viewer, target);
        let hand_len = self.players[target].hand.len().max(1);
        let unknown_slots = hand_len.saturating_sub(known.len());
        let pool = unseen_pool(self, viewer);
        let counts = pool_counts(&pool);
        let total = pool.len();

        let known_min = known.iter().map(|c| c.strength()).min();
        let known_max = known.iter().map(|c| c.strength()).max();

        // Distribution of the minimum and maximum among unknown slots (with
        // replacement approximation; deterministic and fast).
        let mut min_dist = [0.0f32; 16];
        let mut max_dist = [0.0f32; 16];
        if unknown_slots == 0 || total == 0 {
            if let Some(k) = known_min {
                min_dist[k.clamp(1, 15) as usize] = 1.0;
            }
            if let Some(k) = known_max {
                max_dist[k.clamp(1, 15) as usize] = 1.0;
            }
        } else {
            let k = unknown_slots as f32;
            // Min: P(min >= s) = (count_ge(s)/total)^k
            let mut ge = [0.0f32; 17];
            let mut acc = 0i32;
            for s in (1..=15).rev() {
                acc += counts[s];
                let mut p = (acc as f32 / total as f32).powf(k);
                if let Some(km) = known_min {
                    if km < s as i32 {
                        p = 0.0;
                    }
                }
                ge[s] = p;
            }
            for s in 1..=15 {
                min_dist[s] = (ge[s] - ge[s + 1]).max(0.0);
            }
            // Max: P(max <= s) = (count_le(s)/total)^k
            let mut le = [0.0f32; 16];
            let mut acc = 0i32;
            for s in 1..=15 {
                acc += counts[s];
                let mut p = (acc as f32 / total as f32).powf(k);
                if let Some(km) = known_max {
                    if km > s as i32 {
                        p = 0.0;
                    }
                }
                le[s] = p;
            }
            for s in 1..=15 {
                max_dist[s] = (le[s] - if s > 1 { le[s - 1] } else { 0.0 }).max(0.0);
            }
        }
        let _ = hand_len;

        // How likely is the target to sacrifice rather than fight? Healthy
        // wizards protect their best cards; wounded ones fight to avoid the
        // 2 damage. Holding a revealed champion invites a fight.
        let tp = &self.players[target];
        let mut q_sac = (0.60 + (tp.hp - 5) as f32 * 0.045).clamp(0.18, 0.80);
        if known.iter().any(|c| c.strength() >= 12) {
            q_sac -= 0.16;
        }
        if tp.hp <= 3 {
            q_sac -= 0.10;
        }
        // A ward makes losing the duel less painful, so fighting is cheaper.
        if tp.ward > 0 {
            q_sac -= 0.05;
        }
        let q_sac = q_sac.clamp(0.08, 0.85);
        let mut out = [0.0f32; 16];
        for s in 1..=15 {
            out[s] = q_sac * min_dist[s] + (1.0 - q_sac) * max_dist[s];
        }
        // Normalise defensively.
        let sum: f32 = out.iter().sum();
        if sum > 0.0 {
            for v in &mut out {
                *v /= sum;
            }
        } else {
            out[8] = 1.0;
        }
        out
    }

    /// Expected value for `viewer` of wagering their hand card at `own_idx`
    /// against `target`.
    fn duel_ev(&self, viewer: usize, target: usize, own_idx: usize) -> f32 {
        let own = match self.players[viewer].hand.get(own_idx) {
            Some(c) => *c,
            None => return -999.0,
        };
        let dist = self.wager_strength_distribution(viewer, target);
        let s = own.strength().clamp(1, 15) as usize;
        let mut p_win = 0.0;
        let mut p_lose = 0.0;
        for k in 1..=15 {
            if k < s {
                p_win += dist[k];
            } else if k > s {
                p_lose += dist[k];
            }
        }
        let dmg = self.card_damage(DUEL_DAMAGE);
        // Winning: deal damage and strip their wager.
        let mut win_pay = self.damage_payoff(viewer, target, dmg);
        win_pay += if self.players[viewer].fire_shield && !self.players[target].fire_shield {
            // Their shield burned off by our Fire Shield is already in payoff.
            10.0
        } else {
            16.0
        };
        // Losing: discard our wager and take damage (unless our Fire Shield
        // turns it back).
        let lose_pay = if self.players[viewer].fire_shield && !self.players[target].fire_shield {
            -(keep_value(own)) + self.damage_payoff(viewer, target, dmg) - 3.0
        } else {
            -(keep_value(own) + self.self_harm_cost(viewer, dmg) + 5.0)
        };
        p_win * win_pay + p_lose * lose_pay
    }

    /// Choose which card (hand index) to wager in a duel. Pure function of
    /// the chooser's own information; never peeks at the opponent's hand.
    pub(crate) fn ai_choose_wager(&self, chooser: usize, opponent: usize) -> usize {
        let n = self.players[chooser].hand.len();
        if n == 0 {
            return 0;
        }
        let mut best = (f32::MIN, 0usize);
        for idx in 0..n {
            let mut ev = self.duel_ev(chooser, opponent, idx);
            // Tiny deterministic tie-break: prefer wagering low-value cards
            // when the duel is a coin flip (keeps hand quality higher).
            ev -= 0.01 * idx as f32;
            if ev > best.0 {
                best = (ev, idx);
            }
        }
        best.1
    }

    fn duel_action_score(&self, pid: usize, target: usize) -> f32 {
        let n = self.players[pid].hand.len();
        let mut best = f32::MIN;
        for idx in 0..n {
            best = best.max(self.duel_ev(pid, target, idx));
        }
        best + 10.0
    }

    // ---- King's Gift and plunder -------------------------------------------

    /// Choose which card (hand index) to give in a King's Gift. Cursed Queen is
    /// always dumped; otherwise the least valuable card is given.
    pub(crate) fn ai_choose_gift(&self, chooser: usize, _opponent: usize) -> usize {
        let hand = &self.players[chooser].hand;
        if hand.is_empty() {
            return 0;
        }
        if let Some(i) = hand.iter().position(|c| c.is_cursed_queen()) {
            return i;
        }
        let mut best = (f32::MAX, 0usize);
        for (i, c) in hand.iter().enumerate() {
            let v = keep_value(*c);
            if v < best.0 {
                best = (v, i);
            }
        }
        best.1
    }

    /// Choose which card to steal. The effect legitimately reveals the
    /// victim's hand to the thief, so this looks at the real hand.
    pub(crate) fn ai_choose_steal(&self, _thief: usize, victim: usize) -> usize {
        let hand = &self.players[victim].hand;
        if hand.is_empty() {
            return 0;
        }
        let mut best = (f32::MIN, 0usize);
        for (i, c) in hand.iter().enumerate() {
            let v = steal_keep(*c);
            if v > best.0 {
                best = (v, i);
            }
        }
        best.1
    }

    /// Value of the best card the thief can take from the victim.
    fn steal_best_value(&self, thief: usize, victim: usize) -> f32 {
        let victim_hand = &self.players[victim].hand;
        if victim_hand.is_empty() {
            return 0.0;
        }
        if hand_fully_known(self, thief, victim) {
            let known = self.ai_known(thief, victim);
            known
                .iter()
                .map(|c| steal_keep(*c))
                .fold(f32::MIN, f32::max)
                .max(10.0)
        } else {
            // Best of an unknown hand is usually a premium card, and stealing
            // both upgrades our hand and strips theirs.
            62.0
        }
    }

    // ---- guesses ------------------------------------------------------------

    /// Hit probability that `target` holds `guess`, from `viewer`'s info.
    fn guess_hit_chance(&self, viewer: usize, target: usize, guess: Guess) -> f32 {
        let known = self.ai_known(viewer, target);
        if known.iter().any(|c| guess.matches(*c)) {
            return 1.0;
        }
        if hand_fully_known(self, viewer, target) {
            return 0.0;
        }
        let unknown_slots = self.players[target]
            .hand
            .len()
            .saturating_sub(known.len());
        if unknown_slots == 0 {
            return 0.0;
        }
        let pool = unseen_pool(self, viewer);
        if pool.is_empty() {
            return 0.0;
        }
        let hits = pool.iter().filter(|c| guess.matches(**c)).count();
        if hits == 0 {
            return 0.0;
        }
        let miss = 1.0 - hits as f32 / pool.len() as f32;
        (1.0 - miss.powi(unknown_slots as i32)).clamp(0.0, 1.0)
    }

    /// Best guess against `target` and its expected value for `guesser`.
    pub(crate) fn ai_best_guess(&self, guesser: usize, target: usize) -> (Guess, f32) {
        let miss_cost = self.self_harm_cost(guesser, JACK_MISS_DAMAGE);
        let mut best = (Guess::Ace, f32::MIN);
        for g in Guess::ALL {
            let p = self.guess_hit_chance(guesser, target, g);
            let hit_pay = if g == Guess::CursedQueen {
                // Cursed Queen is discarded and its curse eliminates the holder.
                170.0 + self.threat_of(guesser, target) * 0.1
            } else {
                let strip = match g {
                    Guess::Joker => 75.0,
                    Guess::Ace => 42.0,
                    Guess::Ten => 42.0,
                    Guess::Two => 38.0,
                    Guess::Nine | Guess::Eight | Guess::Queen => 32.0,
                    Guess::King => 26.0,
                    Guess::Seven | Guess::Six | Guess::Five | Guess::Four | Guess::Three => 20.0,
                    Guess::CursedQueen => 0.0,
                };
                self.damage_payoff(guesser, target, self.card_damage(JACK_HIT_DAMAGE)) + strip + 6.0
            };
            let ev = p * hit_pay - (1.0 - p) * miss_cost;
            // A sliver of preference for more likely hits breaks ties sanely.
            let key = ev + p * 0.01;
            if key > best.1 {
                best = (g, key);
            }
        }
        best
    }

    /// Pick a guess at `target` (used when a Jack is played).
    pub(crate) fn ai_choose_guess(&mut self, guesser: usize, target: usize) -> Option<Guess> {
        if self.players[target].hand.is_empty() {
            return None;
        }
        Some(self.ai_best_guess(guesser, target).0)
    }

    /// Choose which cards to put on the bottom of the deck (Reclaim). Cursed Queen
    /// is always bottomed first, then the least valuable cards.
    pub(crate) fn ai_choose_bottom(&self, pid: usize, count: usize) -> Vec<usize> {
        let hand = &self.players[pid].hand;
        let mut order: Vec<usize> = (0..hand.len()).collect();
        let sort_key = |c: Card| -> f32 {
            if c.is_cursed_queen() {
                -100.0
            } else {
                keep_value(c)
            }
        };
        order.sort_by(|&a, &b| {
            sort_key(hand[a])
                .partial_cmp(&sort_key(hand[b]))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
        order.truncate(count.min(hand.len()));
        order
    }

    // ---- candidate scoring --------------------------------------------------

    fn score_stoke(&self, pid: usize, idx: usize) -> f32 {
        let card = self.players[pid].hand[idx];
        let avg = self.avg_unseen_keep(pid);
        let mut score = 24.0 + (avg - keep_value(card)) * 0.55;
        // Breaking a ready pair is a real cost.
        for color in self.pair_colors(pid) {
            if let Some(info) = self.pair_info_for(pid, color) {
                if info.indices.contains(&idx) {
                    score -= 22.0;
                }
            }
        }
        score
    }

    fn score_eight(&self, pid: usize) -> f32 {
        let p = &self.players[pid];
        let mut score = 30.0;
        let eff = p.hp + p.ward;
        if eff <= 5 {
            score += 12.0;
        }
        if eff <= 3 {
            score += 8.0;
        }
        if p.ward >= 6 {
            score -= 12.0;
        }
        score
    }

    fn score_nine(&self, pid: usize) -> f32 {
        let targets = self.other_alive(pid);
        let rivals = targets.len();
        if rivals == 0 {
            return -999.0;
        }
        let base = if rivals == 1 { WAVE_LAST_DAMAGE } else { WAVE_DAMAGE };
        let dmg = self.card_damage(base);
        let mut score = 12.0;
        for t in targets {
            score += self.damage_payoff(pid, t, dmg);
        }
        score
    }

    fn score_ten(&self, pid: usize) -> f32 {
        let hand = &self.players[pid].hand;
        let has_cursed_queen = hand.iter().any(|c| c.is_cursed_queen());
        let avg = self.avg_unseen_keep(pid);
        // Two fresh cards, then bottom the worst: a steady card-advantage play.
        let mut score = 40.0 + (avg - 44.0).max(-6.0);
        if has_cursed_queen {
            // Reclaim can safely bury Cursed Queen.
            score += 16.0;
        }
        if hand.len() >= 6 {
            score += 3.0;
        }
        score
    }

    fn score_queen(&self, pid: usize, target: usize) -> f32 {
        let known = self.ai_known(pid, target);
        let hand_len = self.players[target].hand.len().max(1);
        let frac = (known.len() as f32 / hand_len as f32).clamp(0.0, 1.0);
        let mut score = 37.0 * (1.0 - frac * 0.82) + self.threat_of(pid, target) * 0.06;
        if frac >= 1.0 {
            score = 4.0;
        }
        score
    }

    fn strip_value(&self, pid: usize, target: usize) -> f32 {
        let known = self.ai_known(pid, target);
        let hand_len = self.players[target].hand.len();
        if hand_len == 0 {
            return 0.0;
        }
        if known.iter().any(|c| c.is_cursed_queen()) {
            // Lesser Evil discards the highest card: Cursed Queen is always highest.
            return 185.0;
        }
        if hand_fully_known(self, pid, target) {
            if let Some(best) = known.iter().max_by_key(|c| c.strength()) {
                return keep_value(*best) + 8.0;
            }
        }
        // Unknown hand: the highest card is usually a premium card.
        40.0 + 6.0 * self.cursed_queen_chance(pid, target)
    }

    fn score_king(&self, pid: usize, target: usize) -> f32 {
        let hand = &self.players[pid].hand;
        if hand.len() < 2 {
            return -999.0;
        }
        let give_idx = self.ai_choose_gift(pid, target);
        let give_card = hand[give_idx];
        // Giving Cursed Queen away is a liberty; otherwise we lose the card's value.
        let give_cost = if give_card.is_cursed_queen() {
            -26.0
        } else {
            keep_value(give_card) * 0.75
        };
        let known = self.ai_known(pid, target);
        let p_cursed_queen = self.cursed_queen_chance(pid, target);
        let receive_value: f32 = if hand_fully_known(self, pid, target) {
            if p_cursed_queen > 0.5 {
                -26.0
            } else if let Some(worst) = known.iter().min_by_key(|c| keep_value(**c) as i32) {
                keep_value(*worst) * 0.85
            } else {
                0.0
            }
        } else {
            // They will usually give their worst card, unless they dump Cursed Queen.
            let base = 27.0;
            base * (1.0 - p_cursed_queen) - 26.0 * p_cursed_queen
        };
        let _ = known;
        9.0 + receive_value - give_cost
    }

    fn score_black_pair(&self, pid: usize, spell: BlackSpell, targets: &[usize], pip_cost: i32) -> f32 {
        let hp = self.players[pid].hp;
        let eff_self = self.players[pid].hp + self.players[pid].ward;
        let cost = match spell {
            BlackSpell::CursedFireball => CURSED_FIREBALL_SELF_DAMAGE,
            _ => pip_cost,
        };
        // Self-knockout is almost never worth it.
        if cost >= eff_self {
            return -240.0;
        }
        let mut score = match spell {
            BlackSpell::CursedFireball => {
                let dmg = self.card_damage(CURSED_FIREBALL_DAMAGE);
                let mut s = 14.0;
                for &t in targets {
                    s += self.damage_payoff(pid, t, dmg);
                }
                s
            }
            BlackSpell::LesserEvil => {
                if let Some(&t) = targets.first() {
                    if self.players[t].hand.is_empty() {
                        return -999.0;
                    }
                    let mut s = self.strip_value(pid, t)
                        + self.damage_payoff(pid, t, self.card_damage(LESSER_EVIL_DAMAGE))
                        + 14.0;
                    // Lesser Evil discarding Cursed Queen eliminates before damage;
                    // strip_value already carries the lethal value.
                    if self.cursed_queen_chance(pid, t) > 0.99 {
                        s = 185.0 + 10.0;
                    }
                    s
                } else {
                    -999.0
                }
            }
            BlackSpell::RoguesHeist => {
                if let Some(&t) = targets.first() {
                    if self.players[t].hand.is_empty() {
                        return -999.0;
                    }
                    self.steal_best_value(pid, t) + 12.0
                } else {
                    -999.0
                }
            }
        };
        score -= self.self_harm_cost(pid, cost);
        // Two cards leave the hand instead of one; a small tempo cost.
        score -= 4.0;
        let _ = hp;
        score
    }

    fn score_red_pair(&self, pid: usize, spell: RedSpell) -> f32 {
        let p = &self.players[pid];
        let hp = p.hp;
        let mut score = match spell {
            RedSpell::FireShield => {
                let mut s = 22.0;
                if hp <= 6 {
                    s += 14.0;
                }
                if self.other_alive(pid).len() >= 2 {
                    s += 4.0;
                }
                s
            }
            RedSpell::MendingBubble => {
                let heal = MENDING_HEAL.min(p.max_hp - hp).max(0);
                let mut s = heal as f32 * 8.0;
                if hp <= 5 && heal > 0 {
                    s += 6.0;
                }
                if heal == 0 {
                    s = 1.0;
                }
                s
            }
            RedSpell::CourtWard => {
                let mut s = 26.0;
                if hp <= 5 {
                    s += 10.0;
                }
                if self.other_alive(pid).len() >= 2 {
                    s += 8.0;
                }
                s
            }
        };
        // Two cards leave the hand instead of one.
        score -= 5.0;
        score
    }

    // ---- main turn search ---------------------------------------------------

    pub(crate) fn ai_play_best(&mut self, pid: usize) {
        if !self.players[pid].alive {
            self.pass_turn(pid);
            return;
        }
        let hand = self.players[pid].hand.clone();
        let n = hand.len();
        if n == 0 {
            self.pass_turn(pid);
            return;
        }
        let low_hp = self.players[pid].hp <= MAX_HP / 2;
        let mut cands: Vec<(f32, AiMove)> = Vec::new();

        // Pair rituals (one candidate per spell, best target(s) chosen).
        for color in [PairColor::Black, PairColor::Red] {
            let Some(info) = self.pair_info_for(pid, color) else {
                continue;
            };
            let cost = pip_sum_damage(info.pip_sum);
            match color {
                PairColor::Black => {
                    let bm = self.black_spell_targets(pid, BlackSpell::CursedFireball);
                    if bm.len() >= 2 {
                        let mut best: Option<(f32, Vec<usize>)> = None;
                        for i in 0..bm.len() {
                            for j in (i + 1)..bm.len() {
                                let ts = vec![bm[i], bm[j]];
                                // Jitter each pair so equal-looking pairs are
                                // broken symmetrically, never by seat order.
                                let s = self.score_black_pair(
                                    pid,
                                    BlackSpell::CursedFireball,
                                    &ts,
                                    cost,
                                ) + self.rng.jitter(5.0);
                                if best.as_ref().map(|(b, _)| s > *b).unwrap_or(true) {
                                    best = Some((s, ts));
                                }
                            }
                        }
                        if let Some((s, ts)) = best {
                            cands.push((s, AiMove::BlackPair(BlackSpell::CursedFireball, ts)));
                        }
                    }
                    for &t in &self.black_spell_targets(pid, BlackSpell::LesserEvil) {
                        let s = self.score_black_pair(pid, BlackSpell::LesserEvil, &[t], cost);
                        cands.push((s, AiMove::BlackPair(BlackSpell::LesserEvil, vec![t])));
                    }
                    for &t in &self.black_spell_targets(pid, BlackSpell::RoguesHeist) {
                        let s = self.score_black_pair(pid, BlackSpell::RoguesHeist, &[t], cost);
                        cands.push((s, AiMove::BlackPair(BlackSpell::RoguesHeist, vec![t])));
                    }
                }
                PairColor::Red => {
                    for spell in RedSpell::ALL {
                        if self.red_spell_available(pid, spell) {
                            let s = self.score_red_pair(pid, spell);
                            cands.push((s, AiMove::RedPair(spell)));
                        }
                    }
                }
            }
        }

        // Single-card plays.
        for idx in 0..n {
            let card = hand[idx];
            if card.is_cursed_queen() {
                continue; // Can never be played.
            }
            if card.is_joker() {
                let avg = self.avg_unseen_keep(pid);
                // Copy 3–7 Stoke (cycle the Joker) is almost never right.
                cands.push((
                    4.0 + (avg - keep_value(card)).max(-50.0) * 0.1,
                    AiMove::JokerCopy(idx, CopySpell::Stoke, None, None),
                ));
                cands.push((
                    self.score_eight(pid) + 3.0,
                    AiMove::JokerCopy(idx, CopySpell::Eight, None, None),
                ));
                cands.push((
                    self.score_nine(pid) + 3.0,
                    AiMove::JokerCopy(idx, CopySpell::Nine, None, None),
                ));
                cands.push((
                    self.score_ten(pid) + 3.0,
                    AiMove::JokerCopy(idx, CopySpell::Ten, None, None),
                ));
                let two_targets = self.valid_targets(pid, TargetKind::Duel);
                if n >= 2 {
                    for t in two_targets {
                        cands.push((
                            self.duel_action_score(pid, t) + 3.0,
                            AiMove::JokerCopy(idx, CopySpell::Two, Some(t), None),
                        ));
                    }
                }
                for t in self.valid_targets(pid, TargetKind::Jack) {
                    let (g, ev) = self.ai_best_guess(pid, t);
                    cands.push((
                        ev + 11.0,
                        AiMove::JokerCopy(idx, CopySpell::Jack, Some(t), Some(g)),
                    ));
                }
                for t in self.valid_targets(pid, TargetKind::Queen) {
                    cands.push((
                        self.score_queen(pid, t) + 3.0,
                        AiMove::JokerCopy(idx, CopySpell::Queen, Some(t), None),
                    ));
                }
                let king_targets = self.valid_targets(pid, TargetKind::King);
                if n >= 2 {
                    for t in king_targets {
                        cands.push((
                            self.score_king(pid, t) + 3.0,
                            AiMove::JokerCopy(idx, CopySpell::King, Some(t), None),
                        ));
                    }
                }
                for t in self.valid_targets(pid, TargetKind::Fireball) {
                    let s = self.damage_payoff(pid, t, self.card_damage(FIREBALL_DAMAGE)) + 18.0;
                    cands.push((
                        s,
                        AiMove::JokerCopy(idx, CopySpell::Ace, Some(t), None),
                    ));
                }
                continue;
            }
            match card.rank {
                Rank::Ace => {
                    let dmg = self.card_damage(FIREBALL_DAMAGE);
                    for t in self.valid_targets(pid, TargetKind::Fireball) {
                        let s = self.damage_payoff(pid, t, dmg) + 16.0
                            + self.threat_of(pid, t) * 0.12;
                        cands.push((s, AiMove::Ace(idx, t)));
                    }
                }
                Rank::Two => {
                    if n >= 2 {
                        for t in self.valid_targets(pid, TargetKind::Duel) {
                            let s = self.duel_action_score(pid, t)
                                + self.threat_of(pid, t) * 0.08;
                            cands.push((s, AiMove::Two(idx, t)));
                        }
                    }
                }
                Rank::Three | Rank::Four | Rank::Five | Rank::Six | Rank::Seven => {
                    cands.push((self.score_stoke(pid, idx), AiMove::Stoke(idx)));
                }
                Rank::Eight => {
                    cands.push((self.score_eight(pid), AiMove::Eight(idx)));
                }
                Rank::Nine => {
                    cands.push((self.score_nine(pid), AiMove::Nine(idx)));
                }
                Rank::Ten => {
                    cands.push((self.score_ten(pid), AiMove::Ten(idx)));
                }
                Rank::Jack => {
                    for t in self.valid_targets(pid, TargetKind::Jack) {
                        let (g, ev) = self.ai_best_guess(pid, t);
                        cands.push((
                            ev + 9.0 + self.threat_of(pid, t) * 0.06,
                            AiMove::Jack(idx, t, g),
                        ));
                    }
                }
                Rank::Queen => {
                    for t in self.valid_targets(pid, TargetKind::Queen) {
                        cands.push((self.score_queen(pid, t), AiMove::Queen(idx, t)));
                    }
                }
                Rank::King => {
                    if n >= 2 {
                        for t in self.valid_targets(pid, TargetKind::King) {
                            cands.push((self.score_king(pid, t), AiMove::King(idx, t)));
                        }
                    }
                }
                Rank::Joker => {}
            }
        }

        // Moon values shields and information, Ember loves damage, Veil is chaos.
        if self.players[pid].persona == AiPersona::Moon {
            for (score, mv) in cands.iter_mut() {
                if let AiMove::JokerCopy(_, CopySpell::Queen, ..) = mv {
                    *score += 3.0;
                }
            }
        }
        if low_hp {
            for (score, mv) in cands.iter_mut() {
                if matches!(mv, AiMove::Queen(..)) {
                    *score -= 4.0;
                }
            }
        }

        let persona = self.players[pid].persona;
        let jitter_amt = match persona {
            AiPersona::Veil => 5.5,
            AiPersona::Ember => 4.5,
            AiPersona::Moon => 3.5,
            // The human seat is never AI-driven in play; these jitters only
            // keep engine-level AI simulations fair and non-positional.
            AiPersona::Human => 2.5,
        };
        let mut best: Option<(f32, AiMove)> = None;
        for (score, mv) in cands {
            let total = score
                + Self::persona_bias(persona, &mv)
                + if jitter_amt > 0.0 {
                    self.rng.jitter(jitter_amt)
                } else {
                    0.0
                };
            if best.as_ref().map(|(s, _)| total > *s).unwrap_or(true) {
                best = Some((total, mv));
            }
        }

        let Some((best_score, mv)) = best else {
            self.pass_turn(pid);
            return;
        };
        if best_score < -200.0 {
            self.pass_turn(pid);
            return;
        }

        match mv {
            AiMove::Stoke(idx) => self.play_stoke(pid, idx),
            AiMove::Eight(idx) => self.play_eight(pid, idx),
            AiMove::Nine(idx) => self.play_nine(pid, idx),
            AiMove::Ten(idx) => self.play_ten(pid, idx),
            AiMove::Ace(idx, t) => self.play_ace(pid, idx, t),
            AiMove::Two(idx, t) => self.play_two(pid, idx, t),
            AiMove::Jack(idx, t, g) => self.play_jack(pid, idx, t, g),
            AiMove::Queen(idx, t) => self.play_queen(pid, idx, t),
            AiMove::King(idx, t) => self.play_king(pid, idx, t),
            AiMove::JokerCopy(idx, copy, t, g) => self.play_joker_copy(pid, idx, copy, t, g),
            AiMove::BlackPair(spell, targets) => self.play_black_pair(pid, spell, &targets),
            AiMove::RedPair(spell) => self.play_red_pair(pid, spell),
        }
    }
}
