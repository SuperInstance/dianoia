//! The mind: one container, many worlds, one evolving identity.
//!
//! A [`Mind`] is a seed, a configuration and a list of [`Facet`]s, one per
//! world it has ever been pointed at. This is the direct generalization of
//! the tiny chess agent's signature property — *one weight matrix, both
//! sides read it* — raised one level: **one mind, every world reads it**.
//! Point a mind at chess and at a grid world and at a bandit and it holds
//! distinct, namespaced knowledge of all three, and
//! [`Mind::identity_digest`] is the digest of everything it believes about
//! everything.
//!
//! # Identity
//!
//! The canonical encoding covers the seed, the configuration, and for
//! every facet: its world identity, its step and outcome totals, all 512
//! bit counters, and every admitted concept with its conjunction and
//! evidence. The candidate cache is deliberately **not** part of the
//! identity: it is pre-conscious scratch, and a mind's identity is what it
//! believes, not what it is currently wondering about. Version-3 mind
//! files still store that cache so growth can continue after a reload.
//!
//! Facets are encoded sorted by world id, so the identity of a mind does
//! not depend on the order in which it met its worlds. Two minds that lived
//! the same experiences have the same identity, whatever order the worlds
//! arrived in.
//!
//! # Persistence
//!
//! The identity digest covers that canonical encoding. The mind-file
//! format writes the same admitted evidence and also the candidate cache,
//! so a saved mind can keep counting the conjunctions it had not yet
//! judged. Version-2 files remain readable; they restore admitted evidence
//! and start with an empty cache. The identity stays a digest of admitted
//! evidence. Learning is counting, and counting is order-dependent, so a
//! mind file replayed into the same worlds continues growing — it never
//! "resets" to a canonical state, because understanding is a path, not a
//! point.

use alloc::vec::Vec;
use plato_room_core::{Canonical, DecodeError, Digest, Reader};

pub use crate::facet::MAX_CANDIDATE_SLOTS;
use crate::facet::{Facet, CAND_SLOTS};
use crate::learn::MindConfigRef;

/// Magic bytes at the start of the canonical mind encoding.
pub const CANONICAL_MAGIC: &[u8; 4] = b"DMND";

/// Version byte of the canonical identity encoding.
///
/// The identity covers admitted evidence. It does not cover the candidate
/// cache.
pub const CANONICAL_VERSION: u8 = 2;

/// Version byte of a mind file that also stores the candidate cache.
pub const FILE_VERSION: u8 = 3;

/// Version byte of a mind file whose candidate cache is not the default size.
///
/// It is version 3 with the cache sizes written down. A default mind still
/// writes version 3, so older readers can open it.
pub const SIZED_FILE_VERSION: u8 = 4;

/// Default concept budget per facet.
pub const DEFAULT_CONCEPT_BUDGET: usize = 512;

/// The mind's tunables, one set for every facet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MindConfig {
    /// Concept table budget per facet.
    pub concept_budget: usize,
    /// Minimum candidate support before admission is judged.
    pub min_support: u32,
    /// Absolute evidence threshold for admission, in 1/64 bits.
    pub mi_abs: i64,
    /// Evidence-per-observation threshold, in 1/64 bits.
    pub mi_density: i64,
    /// Eligibility records kept per side per episode.
    pub elig_cap: usize,
    /// Admit conjunctions that reliably predict failure, not only success.
    ///
    /// Off by default. On this Thor it lifted the sequence world and hurt
    /// the grid world, so a world opts in rather than inheriting it.
    pub admit_negative: bool,
    /// Candidate cache slots in each facet made from now on.
    ///
    /// A world with many useful conjunctions loses counts in a small cache.
    /// Each slot takes memory, so the default stays small. The identity
    /// digest covers neither the cache nor its size. A facet holds at least
    /// one slot and at most [`MAX_CANDIDATE_SLOTS`].
    pub candidate_slots: usize,
}

impl MindConfig {
    /// The shipped defaults.
    pub const DEFAULT: MindConfig = MindConfig {
        concept_budget: DEFAULT_CONCEPT_BUDGET,
        min_support: 24,
        mi_abs: 128,
        mi_density: 20,
        elig_cap: 2048,
        admit_negative: false,
        candidate_slots: CAND_SLOTS,
    };

    /// The growth-engine view of this config.
    pub const fn as_ref(&self) -> MindConfigRef {
        MindConfigRef {
            concept_budget: self.concept_budget,
            min_support: self.min_support,
            mi_abs: self.mi_abs,
            mi_density: self.mi_density,
            admit_negative: self.admit_negative,
        }
    }
}

impl Default for MindConfig {
    fn default() -> Self {
        MindConfig::DEFAULT
    }
}

/// The mind: a seed, a configuration, and one facet per world.
#[derive(Clone, Debug)]
pub struct Mind {
    /// The mind's seed. It drives every tie-break and every commitment salt.
    pub seed: u64,
    /// The configuration every facet grows under.
    pub config: MindConfig,
    /// The facets, in the order the worlds were first met.
    pub facets: Vec<Facet>,
}

impl Mind {
    /// A blank mind: no knowledge, no worlds, one seed.
    ///
    /// This is the tabula rasa — understanding has not started. It exists
    /// from the first step onwards only as counting.
    pub fn blank(seed: u64) -> Mind {
        Mind {
            seed,
            config: MindConfig::DEFAULT,
            facets: Vec::new(),
        }
    }

    /// An empty facet grown under this mind's configuration. It is not added to the mind.
    pub fn new_facet(&self, world: Digest, name: &str) -> Facet {
        let c = &self.config;
        Facet::with_slots(world, name, c.concept_budget, c.candidate_slots)
    }

    /// The facet for a world, creating it on first contact.
    ///
    /// First contact is the moment a mind starts developing understanding of
    /// a new world: from here on, every step in that world counts into this
    /// facet.
    pub fn facet_for(&mut self, world: &dyn crate::world::World) -> &mut Facet {
        let id = world.id();
        if let Some(i) = self.facets.iter().position(|f| f.world == id) {
            return &mut self.facets[i];
        }
        let facet = self.new_facet(id, world.name());
        self.facets.push(facet);
        let last = self.facets.len() - 1;
        &mut self.facets[last]
    }

    /// The facet for a world id, if the mind has met this world.
    pub fn facet_of(&self, id: &Digest) -> Option<&Facet> {
        self.facets.iter().find(|f| &f.world == id)
    }

    /// Facet indices sorted by world id, the canonical order.
    fn canonical_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.facets.len()).collect();
        order.sort_by(|&a, &b| {
            self.facets[a]
                .world
                .as_bytes()
                .cmp(self.facets[b].world.as_bytes())
        });
        order
    }

    /// Canonical byte encoding of the mind: magic, version, seed,
    /// configuration, then the facets in world-id order with every counter
    /// and every concept.
    ///
    /// The encoding is a pure function of what the mind believes (plus its
    /// seed and configuration), so the same beliefs always encode to the
    /// same bytes, in debug and in release builds alike. The candidate
    /// cache is omitted: it is scratch, not belief.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        self.encode_body(CANONICAL_VERSION, false)
    }

    fn encode_body(&self, version: u8, with_cache: bool) -> Vec<u8> {
        let mut c = Canonical::new();
        c.bytes(CANONICAL_MAGIC);
        c.u8(version);
        c.u64(self.seed);
        c.u32(self.config.concept_budget as u32);
        c.u32(self.config.min_support);
        c.u64(self.config.mi_abs as u64);
        c.u64(self.config.mi_density as u64);
        c.u32(self.config.elig_cap as u32);
        c.u8(u8::from(self.config.admit_negative));
        if version == SIZED_FILE_VERSION {
            c.u32(self.config.candidate_slots.clamp(1, MAX_CANDIDATE_SLOTS) as u32);
        }
        c.u32(self.facets.len() as u32);
        for &i in self.canonical_order().iter() {
            let f = &self.facets[i];
            c.digest_bytes(&f.world);
            c.str(&f.name);
            c.u32(f.steps);
            c.u32(f.pos_total);
            c.u32(f.neg_total);
            for &v in f.bit_pos.iter() {
                c.u32(v);
            }
            for &v in f.bit_neg.iter() {
                c.u32(v);
            }
            c.u32(f.concepts.len() as u32);
            for con in f.concepts.iter() {
                for &w in con.mask.words.iter() {
                    c.u64(w);
                }
                for &w in con.pattern.words.iter() {
                    c.u64(w);
                }
                c.u32(con.pos);
                c.u32(con.neg);
                c.u32(con.born);
                c.u32(con.seen);
            }
            if with_cache {
                if version == SIZED_FILE_VERSION {
                    c.u32(f.cands.len() as u32);
                }
                for cand in f.cands.iter() {
                    for &w in cand.mask.words.iter() {
                        c.u64(w);
                    }
                    for &w in cand.pattern.words.iter() {
                        c.u64(w);
                    }
                    c.u32(cand.seen);
                    c.u32(cand.pos);
                    c.u32(cand.neg);
                }
            }
        }
        c.finish()
    }

    /// SHA-256 digest of the canonical encoding: the mind's identity.
    ///
    /// The identity is a digest of what the mind currently believes. It
    /// changes with every counter that moves, so a growing mind has a
    /// moving identity, and a frozen mind (no learning) has a fixed one.
    pub fn identity_digest(&self) -> Digest {
        Digest::of(&self.canonical_bytes())
    }

    /// Lowercase hex of the identity digest.
    pub fn identity_hex(&self) -> alloc::string::String {
        self.identity_digest().to_hex()
    }

    /// Encode the mind for storage.
    ///
    /// Files of version 3 and 4 carry the candidate cache after each facet's
    /// concepts. The identity digest still hashes [`Mind::canonical_bytes`],
    /// which omits that cache.
    pub fn encode(&self) -> Vec<u8> {
        let default_size = self.config.candidate_slots == CAND_SLOTS
            && self.facets.iter().all(|f| f.cands.len() == CAND_SLOTS);
        let version = if default_size {
            FILE_VERSION
        } else {
            SIZED_FILE_VERSION
        };
        self.encode_body(version, true)
    }

    /// Decode a mind from file bytes.
    ///
    /// Version 2 restores admitted evidence and leaves the candidate cache
    /// empty. Version 3 also restores the cache, and version 4 its size. The decoded mind carries
    /// the same identity as the mind that was encoded: every counter and
    /// concept is restored, and the bit weights are recomputed from the
    /// counters (weights are always derived, never stored).
    pub fn decode(bytes: &[u8]) -> Result<Mind, DecodeError> {
        let mut r = Reader::new(bytes);
        if r.bytes()? != CANONICAL_MAGIC {
            return Err(DecodeError);
        }
        let version = r.u8()?;
        if !(CANONICAL_VERSION..=SIZED_FILE_VERSION).contains(&version) {
            return Err(DecodeError);
        }
        let with_cache = version != CANONICAL_VERSION;
        let read_slots = |r: &mut Reader| -> Result<usize, DecodeError> {
            if version != SIZED_FILE_VERSION {
                return Ok(CAND_SLOTS);
            }
            match r.u32()? as usize {
                slots @ 1..=MAX_CANDIDATE_SLOTS => Ok(slots),
                _ => Err(DecodeError),
            }
        };
        let seed = r.u64()?;
        let concept_budget = r.u32()? as usize;
        let min_support = r.u32()?;
        let mi_abs = r.u64()? as i64;
        let mi_density = r.u64()? as i64;
        let elig_cap = r.u32()? as usize;
        let admit_negative = r.u8()? != 0;
        let candidate_slots = read_slots(&mut r)?;
        let facet_count = r.u32()? as usize;
        let mut facets = Vec::with_capacity(facet_count.min(64));
        for _ in 0..facet_count {
            let world = r.digest_bytes()?;
            let name = alloc::string::String::from(r.str()?);
            let steps = r.u32()?;
            let pos_total = r.u32()?;
            let neg_total = r.u32()?;
            let mut bit_pos = [0u32; crate::bits::OBS_BITS];
            for b in bit_pos.iter_mut() {
                *b = r.u32()?;
            }
            let mut bit_neg = [0u32; crate::bits::OBS_BITS];
            for b in bit_neg.iter_mut() {
                *b = r.u32()?;
            }
            let concept_count = r.u32()? as usize;
            let mut concepts = Vec::with_capacity(concept_count.min(4096));
            for _ in 0..concept_count {
                let mut mask = crate::bits::Obs::ZERO;
                for w in mask.words.iter_mut() {
                    *w = r.u64()?;
                }
                let mut pattern = crate::bits::Obs::ZERO;
                for w in pattern.words.iter_mut() {
                    *w = r.u64()?;
                }
                let pos = r.u32()?;
                let neg = r.u32()?;
                let born = r.u32()?;
                let seen = r.u32()?;
                concepts.push(crate::facet::Concept {
                    mask,
                    pattern,
                    pos,
                    neg,
                    born,
                    seen,
                });
            }
            let slots = read_slots(&mut r)?;
            let mut f = Facet::with_slots(world, &name, concept_budget, slots);
            f.steps = steps;
            f.pos_total = pos_total;
            f.neg_total = neg_total;
            f.bit_pos = bit_pos;
            f.bit_neg = bit_neg;
            f.concepts = concepts;
            if with_cache {
                for cand in f.cands.iter_mut() {
                    let mut mask = crate::bits::Obs::ZERO;
                    for w in mask.words.iter_mut() {
                        *w = r.u64()?;
                    }
                    let mut pattern = crate::bits::Obs::ZERO;
                    for w in pattern.words.iter_mut() {
                        *w = r.u64()?;
                    }
                    cand.mask = mask;
                    cand.pattern = pattern;
                    cand.seen = r.u32()?;
                    cand.pos = r.u32()?;
                    cand.neg = r.u32()?;
                }
            }
            f.refresh_all_bits();
            facets.push(f);
        }
        if !r.is_done() {
            return Err(DecodeError);
        }
        let config = MindConfig {
            concept_budget,
            min_support,
            mi_abs,
            mi_density,
            elig_cap,
            admit_negative,
            candidate_slots,
        };
        Ok(Mind {
            seed,
            config,
            facets,
        })
    }

    /// Total concepts across every facet.
    pub fn concept_count(&self) -> usize {
        self.facets.iter().map(|f| f.concepts.len()).sum()
    }

    /// Total decision steps across every facet.
    pub fn step_count(&self) -> u64 {
        self.facets.iter().map(|f| u64::from(f.steps)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Mind, MindConfig, CANONICAL_MAGIC, CANONICAL_VERSION, DEFAULT_CONCEPT_BUDGET, FILE_VERSION,
    };
    use crate::bits::Obs;
    use crate::facet::Concept;
    use crate::world::{world_id, Step, World};
    use alloc::format;

    struct Grid1;

    impl World for Grid1 {
        fn id(&self) -> plato_room_core::Digest {
            world_id("grid", 1, &[])
        }
        fn name(&self) -> &str {
            "grid"
        }
        fn observe(&self, out: &mut Obs) {
            out.set(4);
        }
        fn action_count(&self) -> u16 {
            2
        }
        fn act(&mut self, action: u16) -> Step {
            Step::reward(action as i16)
        }
    }

    struct Bandit1;

    impl World for Bandit1 {
        fn id(&self) -> plato_room_core::Digest {
            world_id("bandit", 1, &[])
        }
        fn name(&self) -> &str {
            "bandit"
        }
        fn observe(&self, out: &mut Obs) {
            out.set(100);
        }
        fn action_count(&self) -> u16 {
            4
        }
        fn act(&mut self, action: u16) -> Step {
            Step::reward(action as i16)
        }
    }

    #[test]
    fn a_blank_mind_has_a_stable_identity() {
        let m = Mind::blank(7);
        assert_eq!(m.identity_hex(), m.identity_hex());
        assert_eq!(m.identity_hex().len(), 64);
        assert_eq!(m.facets.len(), 0);
        assert_eq!(m.concept_count(), 0);
        assert_eq!(m.step_count(), 0);
    }

    #[test]
    fn meeting_a_world_grows_a_facet() {
        let mut m = Mind::blank(1);
        let f = m.facet_for(&Grid1);
        assert_eq!(f.world, world_id("grid", 1, &[]));
        // Second contact returns the same facet.
        let before = m.facets.len();
        let _ = m.facet_for(&Grid1);
        assert_eq!(m.facets.len(), before);
        assert!(m.facets.len() == 1);
    }

    #[test]
    fn encode_decode_round_trips_identity() {
        let mut m = Mind::blank(3);
        {
            let f = m.facet_for(&Grid1);
            f.bit_pos[4] = 10;
            f.bit_neg[9] = 3;
            f.pos_total = 10;
            f.neg_total = 3;
            let mut mask = Obs::ZERO;
            mask.set(4);
            let mut pattern = Obs::ZERO;
            pattern.set(4);
            f.concepts.push(Concept {
                mask,
                pattern,
                pos: 5,
                neg: 1,
                born: 2,
                seen: 6,
            });
            f.refresh_all_bits();
        }
        let bytes = m.encode();
        let back = Mind::decode(&bytes).unwrap();
        assert_eq!(back.identity_digest(), m.identity_digest());
        assert_eq!(back.facets.len(), 1);
        assert!(back.facets[0].bit_w[4] > 0);
        assert_eq!(back.facets[0].concepts.len(), 1);
        assert_eq!(back.facets[0].concepts[0].pos, 5);
        // Trailing garbage is rejected.
        let mut stretched = bytes.clone();
        stretched.push(0);
        assert!(Mind::decode(&stretched).is_err());
        // Version-2 identity bytes still decode, with an empty cache.
        let v2 = Mind::decode(&m.canonical_bytes()).unwrap();
        assert_eq!(v2.identity_digest(), m.identity_digest());
        assert_eq!(v2.facets[0].candidate_count(), 0);
    }

    #[test]
    fn a_saved_mind_restores_in_flight_candidates() {
        let mut m = Mind::blank(3);
        {
            let f = m.facet_for(&Grid1);
            let mut mask = Obs::ZERO;
            mask.set(4);
            mask.set(9);
            let mut pattern = Obs::ZERO;
            pattern.set(4);
            pattern.set(9);
            f.cands[0] = crate::facet::Candidate {
                mask,
                pattern,
                seen: 7,
                pos: 5,
                neg: 2,
            };
        }
        let before = m.identity_digest();
        let back = Mind::decode(&m.encode()).unwrap();
        assert_eq!(back.identity_digest(), before);
        assert_eq!(back.facets[0].candidate_count(), 1);
        assert_eq!(back.facets[0].cands[0].seen, 7);
        assert_eq!(back.facets[0].cands[0].pos, 5);
        assert_eq!(back.facets[0].cands[0].neg, 2);
        let dropped = Mind::decode(&m.canonical_bytes()).unwrap();
        assert_eq!(dropped.identity_digest(), before);
        assert_eq!(dropped.facets[0].candidate_count(), 0);
    }

    #[test]
    fn the_magic_and_version_lead_the_encoding() {
        let m = Mind::blank(1);
        let bytes = m.canonical_bytes();
        // Length-prefixed magic, then version.
        assert_eq!(&bytes[..4], &[4u8, 0, 0, 0]);
        assert_eq!(&bytes[4..8], CANONICAL_MAGIC);
        assert_eq!(bytes[8], CANONICAL_VERSION);
        let file = m.encode();
        assert_eq!(&file[..4], &[4u8, 0, 0, 0]);
        assert_eq!(&file[4..8], CANONICAL_MAGIC);
        assert_eq!(file[8], FILE_VERSION);
    }

    #[test]
    fn identity_is_independent_of_meeting_order() {
        let mut a = Mind::blank(5);
        let _ = a.facet_for(&Grid1);
        let _ = a.facet_for(&Bandit1);
        let mut b = Mind::blank(5);
        let _ = b.facet_for(&Bandit1);
        let _ = b.facet_for(&Grid1);
        assert_eq!(a.identity_digest(), b.identity_digest());
    }

    #[test]
    fn evidence_changes_the_identity() {
        let mut m = Mind::blank(9);
        let _ = m.facet_for(&Grid1);
        let before = m.identity_digest();
        m.facets[0].bit_pos[4] = 2;
        let after = m.identity_digest();
        assert_ne!(before, after);
    }

    #[test]
    fn the_defaults_match_the_growth_engine() {
        let c = MindConfig::DEFAULT;
        assert_eq!(c.concept_budget, DEFAULT_CONCEPT_BUDGET);
        assert_eq!(
            c.as_ref().min_support,
            super::super::learn::MindConfigRef::DEFAULT.min_support
        );
        assert_eq!(c.mi_abs, 128);
        assert_eq!(c.mi_density, 20);
        assert_eq!(c.elig_cap, 2048);
        assert_eq!(format!("{}", c.min_support), "24");
    }
}
