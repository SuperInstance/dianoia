//! The reason layer: the mind's speech, in a closed grammar.
//!
//! The tiny chess agent explains moves in a hand-written vocabulary of chess
//! rules ("white p12 capture pawn"). A domain-blind mind cannot borrow a
//! domain vocabulary, so it speaks in the only things it actually owns:
//! **discovered concepts, bit addresses and evidence counts**. Nothing in a
//! reason is hand-written; every word after the world name is produced from
//! the facet's own tables.
//!
//! # Grammar
//!
//! ```text
//! reason := world SP step SP stance SP basis
//! world  := WORD                 (the world's own name, e.g. "grid")
//! step   := "p" DIGITS           (the decision step)
//! stance := "seek" | "avoid" | "explore"
//! basis  := "concept" SP DIGITS SP "bits" SP bitlist SP "evidence" SP DIGITS "-" DIGITS
//!         | "signal" SP bitlist SP "evidence" SP DIGITS "-" DIGITS
//!         | "blank"
//! bitlist := bit ("," bit)*      (no spaces)
//! bit     := "b" DIGITS           (world bit, 0..447)
//!         | "a" DIGITS           (action bit, 0..63)
//! ```
//!
//! Example: `grid p12 seek concept 7 bits b4,b9,a2 evidence 18-7`.
//!
//! The stance is the sign of the strongest contributor to the chosen
//! action's score: the mind says *seek* when its strongest belief pulls
//! toward the action, *avoid* when it picks the least bad action, and
//! *explore* when the tie-break, not any belief, decided (honest ignorance).
//! The basis names the strongest active concept (with its conjunction and
//! its evidence counts), or, before any concept exists, the strongest
//! single bit, or `blank` when the mind has no signal at all.
//!
//! Reasons are committed with a salted SHA-256 in the PLATO room format
//! (`plato-room-core::Commitment`); the grammar is closed so a room can
//! parse what a mind says about any world with one parser.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::facet::{render_bit_list, Concept, Facet};
use crate::policy::ScoredAction;

/// The stance of a decision: what the mind was doing when it chose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stance {
    /// The strongest belief pulled toward the chosen action.
    Seek,
    /// The strongest belief pushed away; the mind took the least bad path.
    Avoid,
    /// No belief was strong enough; the seeded tie-break decided.
    Explore,
}

impl Stance {
    /// The stance word.
    pub const fn name(self) -> &'static str {
        match self {
            Stance::Seek => "seek",
            Stance::Avoid => "avoid",
            Stance::Explore => "explore",
        }
    }

    /// Parse a stance word.
    pub fn from_name(name: &str) -> Option<Stance> {
        match name {
            "seek" => Some(Stance::Seek),
            "avoid" => Some(Stance::Avoid),
            "explore" => Some(Stance::Explore),
            _ => None,
        }
    }
}

/// What the mind leaned on for the decision.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReasonBasis {
    /// A discovered concept, with its id, conjunction and evidence.
    Concept {
        id: usize,
        bits: String,
        pos: u32,
        neg: u32,
    },
    /// A single bit signal, with the bit list of the strongest bits and the
    /// evidence of the strongest one.
    Signal { bits: String, pos: u32, neg: u32 },
    /// Nothing: the mind had no signal at all.
    Blank,
}

/// One parsed reason.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Reason {
    /// The world's name.
    pub world: String,
    /// The decision step.
    pub step: u32,
    /// The stance.
    pub stance: Stance,
    /// The basis.
    pub basis: ReasonBasis,
}

impl Reason {
    /// Render the reason text.
    pub fn render(&self) -> String {
        match &self.basis {
            ReasonBasis::Concept { id, bits, pos, neg } => format!(
                "{} p{} {} concept {} bits {} evidence {}-{}",
                self.world,
                self.step,
                self.stance.name(),
                id,
                bits,
                pos,
                neg
            ),
            ReasonBasis::Signal { bits, pos, neg } => format!(
                "{} p{} {} signal bits {} evidence {}-{}",
                self.world,
                self.step,
                self.stance.name(),
                bits,
                pos,
                neg
            ),
            ReasonBasis::Blank => {
                format!("{} p{} {} blank", self.world, self.step, self.stance.name())
            }
        }
    }
}

/// The evidence shape the explanation reads out: the strongest contributor
/// to the chosen action's score, concept or bit.
enum Lead {
    Concept(usize),
    Bit(usize),
    None,
}

/// Explain the chosen action from the facet's current beliefs.
///
/// `chosen_obs` is the decided observation (world bits plus the chosen
/// action's tag and count); `chosen` is the scored action it selected. The
/// explanation is a pure function of the facet, the observation and the
/// step: the same beliefs always explain the same way.
pub fn explain(
    facet: &Facet,
    chosen_obs: &crate::bits::Obs,
    chosen: &ScoredAction,
    step: u32,
) -> Reason {
    let lead = strongest_lead(facet, chosen_obs, chosen);

    let (stance, basis) = match lead {
        Lead::Concept(id) => {
            let c = &facet.concepts[id];
            let w = c.weight();
            let stance = if w > 0 {
                Stance::Seek
            } else if w < 0 {
                Stance::Avoid
            } else {
                Stance::Explore
            };
            (
                stance,
                ReasonBasis::Concept {
                    id,
                    bits: c.render_bits(),
                    pos: c.pos,
                    neg: c.neg,
                },
            )
        }
        Lead::Bit(b) => {
            let w = facet.bit_w[b];
            let stance = if w > 0 { Stance::Seek } else { Stance::Avoid };
            let mut top = Vec::new();
            collect_top_bits(facet, chosen_obs, &mut top, 3);
            (
                stance,
                ReasonBasis::Signal {
                    bits: render_bit_list(&top),
                    pos: facet.bit_pos[b],
                    neg: facet.bit_neg[b],
                },
            )
        }
        Lead::None => (Stance::Explore, ReasonBasis::Blank),
    };

    Reason {
        world: facet.name.clone(),
        step,
        stance,
        basis,
    }
}

/// The strongest contributor to the chosen observation's score: the active
/// concept with the largest `|weight|`, or, if no concept is active, the
/// set bit with the largest `|weight|`.
fn strongest_lead(facet: &Facet, obs: &crate::bits::Obs, chosen: &ScoredAction) -> Lead {
    let mut best_c: Option<usize> = None;
    let mut best_cw = 0i32;
    for &id in chosen.active.iter() {
        if let Some(c) = facet.concepts.get(id) {
            let w = c.weight().abs();
            if w > best_cw {
                best_cw = w;
                best_c = Some(id);
            }
        }
    }
    if let Some(id) = best_c {
        return Lead::Concept(id);
    }
    let mut best_b: Option<usize> = None;
    let mut best_bw = 0i32;
    let mut set = Vec::new();
    obs.set_bits(&mut set);
    for b in set {
        let w = facet.bit_w[b].abs();
        if w > best_bw {
            best_bw = w;
            best_b = Some(b);
        }
    }
    match best_b {
        Some(b) => Lead::Bit(b),
        None => Lead::None,
    }
}

/// The `n` set bits of `obs` with the largest `|weight|`, by descending
/// weight then ascending index.
fn collect_top_bits(facet: &Facet, obs: &crate::bits::Obs, out: &mut Vec<usize>, n: usize) {
    let mut set = Vec::new();
    obs.set_bits(&mut set);
    let mut pairs: Vec<(i32, usize)> = set.into_iter().map(|b| (facet.bit_w[b].abs(), b)).collect();
    pairs.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    pairs.truncate(n);
    out.extend(pairs.into_iter().map(|(_, b)| b));
}

/// A parsed bit reference: world (`b`) or action (`a`) region.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BitKind {
    /// World bit `0..447`.
    World(u16),
    /// Action bit `0..63`.
    Action(u8),
}

/// Parse a rendered bit list (`b4,b9,a2`) into bit indices.
pub fn parse_bit_list(text: &str) -> Option<Vec<usize>> {
    let mut out = Vec::new();
    if text.is_empty() {
        return Some(out);
    }
    for tok in text.split(',') {
        let bit = parse_bit(tok)?;
        out.push(bit);
    }
    Some(out)
}

/// Parse one rendered bit (`b4` or `a2`) into its absolute index.
pub fn parse_bit(tok: &str) -> Option<usize> {
    let (kind, num) = tok.split_at(1);
    let n: usize = num.parse().ok()?;
    match kind {
        "b" if n < crate::bits::WORLD_BITS => Some(n),
        "a" if n < crate::bits::ACTION_BITS => Some(crate::bits::ACTION_BASE + n),
        _ => None,
    }
}

/// The reason's stance word in a small enum, exposed for parsers.
pub type ReasonStance = Stance;

/// Parse a rendered reason back into its parts.
///
/// The inverse of [`Reason::render`]: a reason that round-trips through this
/// parser is a well-formed utterance. The parser is deliberately strict —
/// unknown words, out-of-range bits or wrong shapes are `None`, never
/// guesses.
pub fn parse_reason(text: &str) -> Option<Reason> {
    let mut it = text.split(' ');
    let world = it.next()?.to_string();
    let step_tok = it.next()?;
    if !step_tok.starts_with('p') {
        return None;
    }
    let step: u32 = step_tok[1..].parse().ok()?;
    let stance = Stance::from_name(it.next()?)?;
    let kind = it.next()?;
    let basis = match kind {
        "concept" => {
            let id: usize = it.next()?.parse().ok()?;
            if it.next()? != "bits" {
                return None;
            }
            let bits = it.next()?.to_string();
            parse_bit_list(&bits)?;
            if it.next()? != "evidence" {
                return None;
            }
            let ev = it.next()?;
            let (pos, neg) = parse_evidence(ev)?;
            ReasonBasis::Concept { id, bits, pos, neg }
        }
        "signal" => {
            if it.next()? != "bits" {
                return None;
            }
            let bits = it.next()?.to_string();
            parse_bit_list(&bits)?;
            if it.next()? != "evidence" {
                return None;
            }
            let (pos, neg) = parse_evidence(it.next()?)?;
            ReasonBasis::Signal { bits, pos, neg }
        }
        "blank" => ReasonBasis::Blank,
        _ => return None,
    };
    if it.next().is_some() {
        return None;
    }
    Some(Reason {
        world,
        step,
        stance,
        basis,
    })
}

/// Parse `pos-neg` evidence.
fn parse_evidence(text: &str) -> Option<(u32, u32)> {
    let (a, b) = text.split_once('-')?;
    let pos: u32 = a.parse().ok()?;
    let neg: u32 = b.parse().ok()?;
    Some((pos, neg))
}

/// Render a concept for the census report: `c7 bits b4,b9,a2 evidence 18-7
/// born 112` — one line, machine-parseable.
pub fn census_line(id: usize, c: &Concept) -> String {
    format!(
        "c{} bits {} evidence {}-{} born {}",
        id,
        c.render_bits(),
        c.pos,
        c.neg,
        c.born
    )
}

/// Render one bit of a facet for the census: its address, evidence and
/// weight.
pub fn census_bit_line(b: usize, facet: &Facet) -> String {
    let addr = if b >= crate::bits::ACTION_BASE {
        format!("a{}", b - crate::bits::ACTION_BASE)
    } else {
        format!("b{b}")
    };
    format!(
        "{} evidence {}-{} weight {}",
        addr, facet.bit_pos[b], facet.bit_neg[b], facet.bit_w[b]
    )
}

#[cfg(test)]
mod tests {
    use super::{
        census_line, explain, parse_bit, parse_bit_list, parse_reason, ReasonBasis, Stance,
    };
    use crate::bits::Obs;
    use crate::facet::Facet;
    use crate::policy::ScoredAction;
    use crate::world::world_id;
    use alloc::format;
    use alloc::vec;
    use alloc::vec::Vec;

    fn facet() -> Facet {
        let mut f = Facet::new(world_id("grid", 1, &[]), "grid", 512);
        f.bit_pos[4] = 40;
        f.bit_neg[4] = 4;
        f.bit_neg[200] = 50;
        f.refresh_all_bits();
        f
    }

    fn chosen() -> ScoredAction {
        ScoredAction {
            action: 0,
            tag: 1,
            score: 0,
            active: Vec::new(),
        }
    }

    #[test]
    fn reasons_round_trip() {
        let texts = [
            "grid p12 seek concept 7 bits b4,b9,a2 evidence 18-7",
            "grid p0 avoid signal bits b4,b200 evidence 40-4",
            "grid p3 explore blank",
        ];
        for t in texts {
            let r = parse_reason(t).unwrap_or_else(|| panic!("parse {t}"));
            assert_eq!(r.render(), t, "round trip {t}");
        }
    }

    #[test]
    fn bad_reasons_are_rejected() {
        assert!(parse_reason("grid p12 seek concept 7 bits b4 evidence 1-2 extra").is_none());
        assert!(parse_reason("grid x12 seek blank").is_none());
        assert!(parse_reason("grid p-1 seek blank").is_none());
        assert!(parse_reason("grid p1 maybe blank").is_none());
        assert!(parse_reason("grid p1 seek concept x bits b4 evidence 1-2").is_none());
        assert!(parse_reason("grid p1 seek concept 7 bits q4 evidence 1-2").is_none());
        assert!(parse_reason("grid p1 seek signal bits b448 evidence 1-2").is_none());
        assert!(parse_reason("grid p1 seek signal bits a64 evidence 1-2").is_none());
    }

    #[test]
    fn bit_parsers_respect_the_regions() {
        assert_eq!(parse_bit("b0"), Some(0));
        assert_eq!(parse_bit("b447"), Some(447));
        assert_eq!(parse_bit("b448"), None);
        assert_eq!(parse_bit("a0"), Some(448));
        assert_eq!(parse_bit("a63"), Some(511));
        assert_eq!(parse_bit("a64"), None);
        assert_eq!(parse_bit("z1"), None);
        assert_eq!(parse_bit_list("b4,b9,a2"), Some(vec![4, 9, 450]));
        assert_eq!(parse_bit_list(""), Some(Vec::new()));
        assert_eq!(parse_bit_list("b4,b"), None);
    }

    #[test]
    fn the_mind_explains_with_its_strongest_signal() {
        let f = facet();
        let mut obs = Obs::ZERO;
        obs.set(4);
        let r = explain(&f, &obs, &chosen(), 12);
        // Bit 4 (evidence 40-4) dominates; the stance is seek.
        assert_eq!(r.stance, Stance::Seek);
        match r.basis {
            ReasonBasis::Signal { ref bits, pos, neg } => {
                assert_eq!(bits, "b4");
                assert_eq!(pos, 40);
                assert_eq!(neg, 4);
            }
            _ => panic!("expected a signal basis"),
        }
        let text = r.render();
        assert_eq!(text, "grid p12 seek signal bits b4 evidence 40-4");
    }

    #[test]
    fn a_blank_mind_explores() {
        let f = Facet::new(world_id("grid", 1, &[]), "grid", 512);
        let r = explain(&f, &Obs::ZERO, &chosen(), 0);
        assert_eq!(r.stance, Stance::Explore);
        assert_eq!(r.basis, ReasonBasis::Blank);
        assert_eq!(r.render(), "grid p0 explore blank");
    }

    #[test]
    fn census_lines_render() {
        let f = facet();
        let line = super::census_bit_line(4, &f);
        assert_eq!(line, format!("b4 evidence 40-4 weight {}", f.bit_w[4]));
        let mut mask = Obs::ZERO;
        mask.set(4);
        let mut pattern = Obs::ZERO;
        pattern.set(4);
        let c = crate::facet::Concept {
            mask,
            pattern,
            pos: 18,
            neg: 7,
            born: 112,
            seen: 25,
        };
        assert_eq!(census_line(7, &c), "c7 bits b4 evidence 18-7 born 112");
    }
}
