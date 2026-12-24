//! Heuristic AI for the three CPU wizards.
//!
//! The AI only uses public information plus cards it has genuinely seen (via
//! Q / Queen's Gaze / a Crown's Shield gift) and remembers until that hand
//! changes. It scores every legal play and picks the best one with a small
//! persona-flavoured jitter.
#![allow(dead_code)]

use crate::game::*;

#[derive(Clone, Debug)]
enum AiMove {
    Plain(usize),
    Two(usize, usize),
    Ten(usize),
    Jack(usize, usize, Guess),
    Queen(usize, usize),
    King(usize, usize),
    Ace(usize, usize),
    PataQ(usize),
    JokerCopy(usize, CopySpell, Option<usize>, Option<Guess>),
    BlackPair([usize; 2], BlackSpell, Vec<usize>),
    RedPair([usize; 2], RedSpell),
}

fn keep_value(card: Card) -> f32 {
    if card.is_pata_q() {
        110.0
    } else if card.is_joker() {
        86.0
    } else {
        match card.rank {
            Rank::Ten => 72.0,
            Rank::Ace => 60.0,
            Rank::Jack => 58.0,
            Rank::Eight => 56.0,
            Rank::King => 54.0,
            Rank::Queen => 52.0,
            Rank::Two => 46.0,
            Rank::Nine => 30.0,
            Rank::Seven => 28.0,
            Rank::Six => 27.0,
            Rank::Five => 26.0,
            Rank::Four => 25.0,
            Rank::Three => 24.0,
            _ => 32.0,
        }
    }
}

impl Game {
    fn persona_bias(persona: AiPersona, mv: &AiMove) -> f32 {
        match (persona, mv) {
            (AiPersona::Ember, AiMove::Ace(..)) => 7.0,
            (AiPersona::Ember, AiMove::BlackPair(_, BlackSpell::KirottuFireball, _)) => 6.0,
            (AiPersona::Ember, AiMove::Jack(..)) => 2.0,
            (AiPersona::Ember, AiMove::Plain(..)) => -1.0,
            (AiPersona::Moon, AiMove::Plain(_)) => 0.0, // handled by scores
            (AiPersona::Moon, AiMove::BlackPair(_, BlackSpell::KirottuFireball, _)) => -5.0,
            (AiPersona::Moon, AiMove::BlackPair(_, BlackSpell::Pikkupaha, _)) => -2.0,
            (AiPersona::Moon, AiMove::JokerCopy(_, CopySpell::Queen, ..)) => 5.0,
            (AiPersona::Moon, AiMove::Queen(..)) => 4.0,
            (AiPersona::Veil, AiMove::JokerCopy(..)) => 4.0,
            (AiPersona::Veil, AiMove::Ace(..)) => 2.0,
            _ => 0.0,
        }
    }

    fn threat_of(&self, viewer: usize, target: usize) -> f32 {
        let known = self.card_is_known(viewer, target);
        let mut score = known
            .map(|c| keep_value(c))
            .unwrap_or(52.0);
        let p = &self.players[target];
        if p.bubble {
            score += 4.0;
        }
        if p.court_ward {
            score += 3.0;
        }
        if p.fire_shield {
            score += 2.0;
        }
        // A wounded wizard is a little less scary as a long-term threat.
        score += (p.hp as f32 - MAX_HP as f32 * 0.5) * 1.0;
        score
    }

    /// Score comparing `own_card` against `target` using a 2.
    fn score_compare(&self, caster: usize, own_card: Card, target: usize) -> f32 {
        let threat = self.threat_of(caster, target);
        let mut score;
        if own_card.is_joker() {
            // Comparisons cannot hurt a Joker, but cannot hurt the target either.
            return 3.0;
        } else if own_card.is_pata_q() {
            score = 84.0 + threat * 0.5;
        } else {
            let s = own_card.strength();
            score = if s >= 10 {
                55.0 + (s - 9) as f32 * 3.0 + threat * 0.35
            } else if s >= 8 {
                33.0 + (s - 7) as f32 * 3.5 + threat * 0.2
            } else if s >= 6 {
                14.0 + (s - 5) as f32 * 3.0
            } else {
                3.0
            };
        }
        if let Some(known) = self.card_is_known(caster, target) {
            if known.is_joker() {
                // Target is immune to losing the comparison, but so are we.
                score = 4.0;
            } else {
                let os = if own_card.is_pata_q() { 15 } else { own_card.strength() };
                let ts = known.strength();
                if os > ts {
                    score += 20.0 + keep_value(known) * 0.12;
                } else if os == ts {
                    score += 2.0;
                } else {
                    score -= 32.0;
                }
            }
        }
        score
    }

    fn add_jack_candidates(
        &mut self,
        pid: usize,
        idx: usize,
        cands: &mut Vec<(f32, AiMove)>,
    ) {
        let targets = self.valid_targets(pid, TargetKind::Jack);
        for target in targets {
            let threat = self.threat_of(pid, target);
            let known = self.card_is_known(pid, target);
            if self.players[target].fire_shield {
                // Tulikilpi would burn the caster and deflect the guess.
                cands.push((
                    -12.0 - threat * 0.1,
                    AiMove::Jack(idx, target, Guess::Ace),
                ));
                continue;
            }
            let Some(guess) = self.ai_choose_guess(pid, target) else {
                // A known Jack cannot be guessed. Playing J on it is a long shot.
                cands.push((1.0, AiMove::Jack(idx, target, Guess::Ace)));
                continue;
            };
            let score = match known {
                Some(card) => {
                    if card.rank == Rank::Jack {
                        2.0
                    } else {
                        let crit = if card.is_pata_q() { 14.0 } else { 0.0 };
                        92.0 + threat * 0.2 + crit
                    }
                }
                None => 55.0 + threat * 0.35,
            };
            cands.push((score, AiMove::Jack(idx, target, guess)));
        }
    }

    fn add_queen_candidates(
        &mut self,
        pid: usize,
        idx: usize,
        cands: &mut Vec<(f32, AiMove)>,
    ) {
        for target in self.valid_targets(pid, TargetKind::Queen) {
            let threat = self.threat_of(pid, target);
            let score = if self.card_is_known(pid, target).is_some() {
                9.0 + threat * 0.1
            } else {
                43.0 + threat * 0.28
            };
            cands.push((score, AiMove::Queen(idx, target)));
        }
    }

    fn add_king_candidates(
        &mut self,
        pid: usize,
        idx: usize,
        cands: &mut Vec<(f32, AiMove)>,
    ) {
        let Some(own) = self.other_hand_card(pid, idx) else {
            return;
        };
        if own.is_pata_q() {
            // Never trade away Pata Q unless the other card is truly cursed.
            return;
        }
        let own_val = keep_value(own);
        for target in self.valid_targets(pid, TargetKind::King) {
            let mut score;
            if let Some(known) = self.card_is_known(pid, target) {
                let gain = keep_value(known) - own_val;
                score = if gain > 10.0 {
                    46.0 + gain * 0.55
                } else if gain > 0.0 {
                    22.0 + gain * 0.4
                } else {
                    -8.0 + gain * 0.3
                };
                if known.is_joker() && self.aces_in_discard() < 2 {
                    // The Joker may be awkward to play at first, but it is still gold.
                    score -= 8.0;
                }
            } else {
                score = if own_val <= 35.0 {
                    38.0
                } else if own_val <= 46.0 {
                    22.0
                } else if own_val <= 54.0 {
                    9.0
                } else {
                    1.0
                };
                score += (self.threat_of(pid, target) - 52.0) * 0.12;
            }
            cands.push((score, AiMove::King(idx, target)));
        }
    }

    fn add_ace_candidates(
        &mut self,
        pid: usize,
        idx: usize,
        cands: &mut Vec<(f32, AiMove)>,
    ) {
        let hp = self.players[pid].hp;
        let other = self.other_hand_card(pid, idx);
        for target in self.valid_targets(pid, TargetKind::Fireball) {
            let threat = self.threat_of(pid, target);
            let thp = self.players[target].hp;
            let mut score = 42.0 + threat * 0.32;
            if thp <= 1 {
                score += 24.0;
            }
            if hp <= 2 {
                score -= 24.0;
            }
            if let Some(card) = self.card_is_known(pid, target) {
                if card.is_pata_q() {
                    score = 122.0 + if thp <= 2 { 12.0 } else { 0.0 };
                } else if card.rank == Rank::Ace || card.is_joker() {
                    score = -170.0;
                } else if card.rank == Rank::King {
                    // Crown's Shield: we give our remaining hand card to them.
                    let other_val = other.map(keep_value).unwrap_or(52.0);
                    score += (56.0 - other_val) * 0.55 - 3.0;
                    if other.map(|c| c.is_pata_q()).unwrap_or(false) {
                        score -= 95.0;
                    }
                } else if card.rank == Rank::Jack {
                    // Fool's Revenge: they get to guess our remaining card.
                    score -= if other.map(|c| c.rank == Rank::Jack || c.is_pata_q()).unwrap_or(true) {
                        2.0
                    } else {
                        9.0
                    };
                } else if card.rank == Rank::Queen {
                    // Queen's Gaze: they see our card, which is a minor cost.
                    score -= 2.0;
                } else {
                    score += 6.0;
                }
            }
            cands.push((score, AiMove::Ace(idx, target)));
        }
    }

    fn add_joker_candidates(
        &mut self,
        pid: usize,
        idx: usize,
        cands: &mut Vec<(f32, AiMove)>,
    ) {
        let hp = self.players[pid].hp;
        let other = self.other_hand_card(pid, idx).unwrap_or_else(|| Card::from_id(0));
        let other_val = keep_value(other);

        // Copy 2
        for target in self.valid_targets(pid, TargetKind::Compare2) {
            let score = self.score_compare(pid, other, target);
            cands.push((score, AiMove::JokerCopy(idx, CopySpell::Two, Some(target), None)));
        }

        // Copy 8 — shield until next turn
        let mut eight = 40.0;
        if other.is_pata_q() {
            eight += 22.0;
        }
        if hp <= MAX_HP / 2 {
            eight += 8.0;
        }
        if other_val <= 46.0 {
            eight += 5.0;
        }
        cands.push((eight, AiMove::JokerCopy(idx, CopySpell::Eight, None, None)));

        // Copy 10 — dig for a better hand
        let ten = 58.0 + if other.is_pata_q() { 8.0 } else { 0.0 };
        cands.push((ten, AiMove::JokerCopy(idx, CopySpell::Ten, None, None)));

        // Copy J
        let jack_targets = self.valid_targets(pid, TargetKind::Jack);
        for target in jack_targets {
            if self.players[target].fire_shield {
                continue;
            }
            let Some(guess) = self.ai_choose_guess(pid, target) else {
                continue;
            };
            let known = self.card_is_known(pid, target);
            let score = match known {
                Some(card) if card.rank == Rank::Jack => 2.0,
                Some(card) => 88.0 + self.threat_of(pid, target) * 0.2
                    + if card.is_pata_q() { 12.0 } else { 0.0 },
                None => 56.0 + self.threat_of(pid, target) * 0.35,
            };
            cands.push((score, AiMove::JokerCopy(idx, CopySpell::Jack, Some(target), Some(guess))));
        }

        // Copy Q
        for target in self.valid_targets(pid, TargetKind::Queen) {
            let score = if self.card_is_known(pid, target).is_some() {
                8.0
            } else {
                45.0 + self.threat_of(pid, target) * 0.28
            };
            cands.push((score, AiMove::JokerCopy(idx, CopySpell::Queen, Some(target), None)));
        }

        // Copy K
        if !other.is_pata_q() {
            for target in self.valid_targets(pid, TargetKind::King) {
                let score = if let Some(known) = self.card_is_known(pid, target) {
                    let gain = keep_value(known) - other_val;
                    if gain > 10.0 {
                        48.0 + gain * 0.55
                    } else if gain > 0.0 {
                        20.0 + gain * 0.4
                    } else {
                        -8.0
                    }
                } else if other_val <= 35.0 {
                    40.0
                } else if other_val <= 46.0 {
                    24.0
                } else {
                    5.0
                };
                cands.push((score, AiMove::JokerCopy(idx, CopySpell::King, Some(target), None)));
            }
        }

        // Copy A (fireball)
        let other_copy = Some(other);
        for target in self.valid_targets(pid, TargetKind::Fireball) {
            let mut score = 41.0 + self.threat_of(pid, target) * 0.3;
            let thp = self.players[target].hp;
            if thp <= 1 {
                score += 23.0;
            }
            if hp <= 2 {
                score -= 25.0;
            }
            if let Some(card) = self.card_is_known(pid, target) {
                if card.is_pata_q() {
                    score = 124.0 + if thp <= 2 { 12.0 } else { 0.0 };
                } else if card.rank == Rank::Ace || card.is_joker() {
                    score = -175.0;
                } else if card.rank == Rank::King {
                    let ov = other_copy.map(keep_value).unwrap_or(52.0);
                    score += (56.0 - ov) * 0.55 - 3.0;
                    if other_copy.map(|c| c.is_pata_q()).unwrap_or(false) {
                        score -= 95.0;
                    }
                } else if card.rank == Rank::Jack {
                    score -= 9.0;
                } else if card.rank == Rank::Queen {
                    score -= 2.0;
                } else {
                    score += 6.0;
                }
            }
            cands.push((score, AiMove::JokerCopy(idx, CopySpell::Ace, Some(target), None)));
        }
    }

    fn add_pair_candidates(
        &mut self,
        pid: usize,
        info: &PairInfo,
        cands: &mut Vec<(f32, AiMove)>,
    ) {
        let hp = self.players[pid].hp;
        let sum = info.pip_sum;
        let cost = pip_sum_damage(sum);
        match info.color {
            PairColor::Red => {
                for spell in RedSpell::ALL {
                    if !self.red_spell_available(pid, spell) {
                        continue;
                    }
                    let score = match spell {
                        RedSpell::BubbleShield => 68.0 + if hp <= MAX_HP / 2 { 4.0 } else { 0.0 },
                        RedSpell::HovinTurva => {
                            45.0 + if self.alive_count() >= 3 { 4.0 } else { 0.0 }
                        }
                        RedSpell::Tulikilpi => 36.0 + if hp <= MAX_HP / 2 { 6.0 } else { 0.0 },
                    };
                    cands.push((score, AiMove::RedPair(info.indices, spell)));
                }
            }
            PairColor::Black => {
                let bm = self.valid_targets(pid, TargetKind::BlackMagic);

                // Kirottu Fireball: pay 1 HP, throw a fireball at two others.
                if bm.len() >= 2 && hp > 1 {
                    for i in 0..bm.len() {
                        for j in (i + 1)..bm.len() {
                            let (t1, t2) = (bm[i], bm[j]);
                            let mut score = 49.0 + (hp - 3) as f32 * 3.0;
                            for t in [t1, t2] {
                                let thp = self.players[t].hp;
                                if thp <= 1 {
                                    score += 20.0;
                                } else if thp <= 2 {
                                    score += 9.0;
                                }
                                match self.card_is_known(pid, t) {
                                    Some(c) if c.rank == Rank::Ace || c.is_joker() => {
                                        score -= 145.0;
                                    }
                                    Some(c) if c.is_pata_q() => {
                                        score += 47.0 + if thp <= 2 { 10.0 } else { 0.0 };
                                    }
                                    Some(c) if c.rank == Rank::Jack => {
                                        score -= 8.0;
                                        if thp > 1 {
                                            score -= 4.0;
                                        }
                                    }
                                    Some(c) if c.rank == Rank::Queen => {
                                        score -= 2.0;
                                    }
                                    Some(_) => {
                                        score += 5.0;
                                    }
                                    None => {
                                        // Unknown: be more careful when already wounded.
                                        if hp <= 3 {
                                            score -= 7.0;
                                        }
                                    }
                                }
                            }
                            if hp <= 2 {
                                score -= 14.0;
                            }
                            cands.push((
                                score,
                                AiMove::BlackPair(info.indices, BlackSpell::KirottuFireball, vec![t1, t2]),
                            ));
                        }
                    }
                }

                // Pikkupaha: pay 1–3 HP (pit-sum bucket), force one target to discard and redraw.
                for &t in &bm {
                    if hp <= cost {
                        // Would knock the caster out; only consider as a last resort.
                        cands.push((
                            -150.0,
                            AiMove::BlackPair(info.indices, BlackSpell::Pikkupaha, vec![t]),
                        ));
                        continue;
                    }
                    let margin = (hp - cost) as f32;
                    let mut score;
                    if let Some(card) = self.card_is_known(pid, t) {
                        if card.is_pata_q() {
                            score = 112.0 + margin * 4.0;
                        } else {
                            score = 22.0 + (keep_value(card) - 45.0) * 0.9 - cost as f32 * 6.0;
                            if card.is_joker() {
                                score += 24.0;
                            }
                        }
                    } else {
                        score = 18.0 + self.threat_of(pid, t) * 0.22 - cost as f32 * 6.0;
                    }
                    if margin <= 1.0 {
                        score -= 16.0;
                    }
                    cands.push((
                        score,
                        AiMove::BlackPair(info.indices, BlackSpell::Pikkupaha, vec![t]),
                    ));
                }

                // Veijariheitto: pay 1–3 HP, swap two other hands. Situational.
                if bm.len() >= 2 && hp > cost {
                    for i in 0..bm.len() {
                        for j in (i + 1)..bm.len() {
                            let (t1, t2) = (bm[i], bm[j]);
                            let margin = (hp - cost) as f32;
                            let mut score = 7.0 - cost as f32 * 4.0 + margin * 0.8;
                            if let (Some(c1), Some(c2)) =
                                (self.card_is_known(pid, t1), self.card_is_known(pid, t2))
                            {
                                let spread = (keep_value(c1) - keep_value(c2)).abs();
                                let threat_gap = (self.threat_of(pid, t1) - self.threat_of(pid, t2)).abs();
                                if spread > 20.0 || threat_gap > 15.0 {
                                    score += 14.0;
                                } else {
                                    score -= 4.0;
                                }
                            }
                            if margin <= 1.0 {
                                score -= 14.0;
                            }
                            cands.push((
                                score,
                                AiMove::BlackPair(info.indices, BlackSpell::VeijariHeitto, vec![t1, t2]),
                            ));
                        }
                    }
                }
            }
        }
    }

    /// Public entry point called by the game when it is an AI's turn.
    pub(crate) fn ai_play_best(&mut self, pid: usize) {
        // Forced 9 overrides everything else.
        if let Some(forced) = self.forced_nine_index(pid) {
            let is_nine = self.players[pid]
                .hand
                .get(forced)
                .map(|c| c.rank == Rank::Nine)
                .unwrap_or(false);
            if is_nine {
                self.play_plain(pid, forced);
                return;
            }
        }

        let hand = self.players[pid].hand.clone();
        let n = hand.len();
        if n == 0 {
            self.pass_turn(pid);
            return;
        }
        let persona = self.players[pid].persona;
        let hp = self.players[pid].hp;
        let low_hp = hp <= MAX_HP / 2;
        let mut cands: Vec<(f32, AiMove)> = Vec::new();

        if n == 2 {
            if let Some(info) = self.pair_info(pid) {
                self.add_pair_candidates(pid, &info, &mut cands);
            }
        }

        for idx in 0..n {
            let card = hand[idx];
            let is_pair_hand = n == 2 && self.pair_info(pid).is_some();

            if card.is_pata_q() {
                cands.push((-1000.0, AiMove::PataQ(idx)));
                continue;
            }
            if card.is_joker() {
                if self.joker_can_copy_spell(pid, idx) {
                    self.add_joker_candidates(pid, idx, &mut cands);
                }
                // If the Joker can neither copy nor pair, it is simply unplayable.
                continue;
            }
            if is_pair_hand {
                // Playing a single low card from a pair forgoes the spell.
                cands.push((9.0, AiMove::Plain(idx)));
                continue;
            }
            match card.rank {
                Rank::Ace => self.add_ace_candidates(pid, idx, &mut cands),
                Rank::Two => {
                    for target in self.valid_targets(pid, TargetKind::Compare2) {
                        let Some(other) = self.other_hand_card(pid, idx) else {
                            continue;
                        };
                        let score = self.score_compare(pid, other, target);
                        cands.push((score, AiMove::Two(idx, target)));
                    }
                }
                Rank::Three | Rank::Four | Rank::Five | Rank::Six | Rank::Seven => {
                    cands.push((8.0, AiMove::Plain(idx)));
                }
                Rank::Eight => {
                    let mut score = 33.0;
                    if low_hp {
                        score += 9.0;
                    }
                    if let Some(other) = self.other_hand_card(pid, idx) {
                        if other.is_pata_q() {
                            score += 19.0;
                        } else if other.is_joker()
                            && (n != 2
                                || !self.joker_can_copy_spell(pid, if idx == 0 { 1 } else { 0 }))
                        {
                            // Shielding while stuck with an unplayable Joker is fine.
                            score += 3.0;
                        } else if keep_value(other) >= 60.0 {
                            score += 4.0;
                        }
                    }
                    cands.push((score, AiMove::Plain(idx)));
                }
                Rank::Nine => {
                    cands.push((26.0, AiMove::Plain(idx)));
                }
                Rank::Ten => {
                    cands.push((65.0, AiMove::Ten(idx)));
                }
                Rank::Jack => self.add_jack_candidates(pid, idx, &mut cands),
                Rank::Queen => self.add_queen_candidates(pid, idx, &mut cands),
                Rank::King => self.add_king_candidates(pid, idx, &mut cands),
                Rank::Joker => {}
            }
        }

        // Moon likes shields and information; Ember likes damage.
        if persona == AiPersona::Moon {
            for (score, mv) in cands.iter_mut() {
                match mv {
                    AiMove::Plain(i) if hand.get(*i).map(|c| c.rank == Rank::Eight).unwrap_or(false) => {
                        *score += 5.0;
                    }
                    AiMove::RedPair(_, RedSpell::BubbleShield) => *score += 4.0,
                    AiMove::Queen(..) | AiMove::JokerCopy(_, CopySpell::Queen, ..) => *score += 2.0,
                    _ => {}
                }
            }
        }

        let mut best: Option<(f32, AiMove)> = None;
        for (score, mv) in cands {
            let jitter_amt = match persona {
                AiPersona::Veil => 8.0,
                AiPersona::Ember => 3.0,
                AiPersona::Moon => 2.0,
                AiPersona::Human => 0.0,
            };
            let total = score + Self::persona_bias(persona, &mv) + self.rng.jitter(jitter_amt);
            if best.as_ref().map(|(s, _)| total > *s).unwrap_or(true) {
                best = Some((total, mv));
            }
        }

        let Some((best_score, mv)) = best else {
            self.pass_turn(pid);
            return;
        };
        if best_score < -500.0 {
            // Only Pata Q (or worse) is available; pass rather than self-destruct.
            self.pass_turn(pid);
            return;
        }

        match mv {
            AiMove::Plain(idx) => self.play_plain(pid, idx),
            AiMove::Two(idx, target) => self.play_two(pid, idx, target),
            AiMove::Ten(idx) => self.play_ten(pid, idx),
            AiMove::Jack(idx, target, guess) => self.play_jack(pid, idx, target, guess),
            AiMove::Queen(idx, target) => self.play_queen(pid, idx, target),
            AiMove::King(idx, target) => self.play_king(pid, idx, target),
            AiMove::Ace(idx, target) => self.play_ace(pid, idx, target),
            AiMove::PataQ(idx) => self.play_pata_q(pid, idx),
            AiMove::JokerCopy(idx, copy, target, guess) => {
                self.play_joker_copy(pid, idx, copy, target, guess)
            }
            AiMove::BlackPair(indices, spell, targets) => {
                self.play_black_pair(pid, indices, spell, &targets)
            }
            AiMove::RedPair(indices, spell) => self.play_red_pair(pid, indices, spell),
        }
    }

    /// Pick a guess at `target`. Uses perfect memory when a card is known,
    /// otherwise guesses the rank with the most unseen copies.
    pub(crate) fn ai_choose_guess(&mut self, guesser: usize, target: usize) -> Option<Guess> {
        if let Some(card) = self.card_is_known(guesser, target) {
            return Guess::countering(card);
        }
        let mut best: Option<(f32, Guess)> = None;
        for g in Guess::ALL {
            let mut weight: f32 = match g {
                Guess::PataQ => 0.35,
                Guess::Joker => 2.0, // only two Jokers in the deck
                Guess::Queen => 3.0,
                _ => 4.0,
            };
            // Subtract literal copies visible in our own hand.
            for card in &self.players[guesser].hand {
                if !card.is_joker() && g.matches(*card) {
                    weight -= 1.0;
                }
            }
            // Subtract non-Ace cards already in the discard pile. (Aces can
            // return to the deck via Wastapallo, so we do not subtract them.
            // Jokers stay in the discard pile and are subtracted normally.)
            for card in &self.discard {
                if card.rank == Rank::Ace {
                    continue;
                }
                if g.matches(*card) {
                    weight -= 1.0;
                }
            }
            let total = weight.max(0.05) + self.rng.jitter(0.55);
            if best.as_ref().map(|(w, _)| total > *w).unwrap_or(true) {
                best = Some((total, g));
            }
        }
        best.map(|(_, g)| g)
    }

    /// Choose which cards to put on the bottom of the deck.
    pub(crate) fn ai_choose_bottom(&self, pid: usize, count: usize) -> Vec<usize> {
        let hand = &self.players[pid].hand;
        let mut order: Vec<usize> = (0..hand.len()).collect();
        order.sort_by(|&a, &b| {
            keep_value(hand[a])
                .partial_cmp(&keep_value(hand[b]))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
        order.truncate(count.min(hand.len().saturating_sub(1)));
        order
    }
}
