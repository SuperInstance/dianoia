//! The candidate cache size is a setting. The default mind and its files must not change.

use dianoia_core::bits::Obs;
use dianoia_core::learn::{learn_step, SeenStep};
use dianoia_core::mind::MAX_CANDIDATE_SLOTS;
use dianoia_core::session::{run_session, SessionConfig};
use dianoia_core::world::world_id;
use dianoia_core::{Mind, MindConfig, CAND_SLOTS, FILE_VERSION};

const VERSION_BYTE: usize = 8;

fn mind(slots: usize) -> Mind {
    let mut m = Mind::blank(1);
    m.config.candidate_slots = slots;
    m
}

/// Show `contexts` two-symbol rules `rounds` times each, in turn, with misses between hits.
fn crowd(m: &mut Mind, contexts: usize, rounds: usize) {
    let cfg = m.config.as_ref();
    let f = m.new_facet(world_id("crowd", 1, &[]), "crowd");
    m.facets.push(f);
    for round in 0..rounds {
        for c in 0..contexts {
            let mut world_obs = Obs::ZERO;
            world_obs.set(c % 32);
            world_obs.set(32 + c / 32);
            let seen = SeenStep {
                world_obs,
                tag: 1,
                count: 2,
                active: Vec::new(),
            };
            learn_step(
                &mut m.facets[0],
                &seen,
                if round % 2 == 0 { 1 } else { -1 },
                &cfg,
            );
        }
    }
}

#[test]
fn the_default_is_the_old_size_and_the_old_file() {
    assert_eq!(MindConfig::DEFAULT.candidate_slots, CAND_SLOTS);
    let mut m = Mind::blank(1);
    crowd(&mut m, 8, 3);
    assert_eq!(m.facets[0].cands.len(), 512);
    assert_eq!(m.encode()[VERSION_BYTE], FILE_VERSION);
}

#[test]
fn a_larger_cache_keeps_counts_a_small_one_loses() {
    // 600 rules, each proposing several conjunctions, seen 10 times: nothing is judged yet.
    let full = |slots| {
        let mut m = mind(slots);
        crowd(&mut m, 600, 10);
        m.facets[0].cands.iter().filter(|c| c.seen == 10).count()
    };
    assert!(full(512) < 200, "{}", full(512));
    assert!(full(8192) > 1000, "{}", full(8192));
}

#[test]
fn a_resized_mind_survives_its_file_with_every_count() {
    for slots in [1, 64, 4096] {
        let mut m = mind(slots);
        crowd(&mut m, 40, 5);
        let back = Mind::decode(&m.encode()).unwrap();
        assert_eq!(back.config, m.config);
        assert_eq!(back.facets[0].cands, m.facets[0].cands);
        assert_eq!(back.identity_digest(), m.identity_digest());
        assert_eq!(m.encode()[VERSION_BYTE], FILE_VERSION + 1);
    }
}

#[test]
fn a_file_with_an_impossible_size_is_refused() {
    let good = mind(4096).encode();
    let at = good
        .windows(4)
        .rposition(|w| w == 4096u32.to_le_bytes())
        .unwrap();
    for bad in [0, MAX_CANDIDATE_SLOTS as u32 + 1, u32::MAX] {
        let mut file = good.clone();
        file[at..at + 4].copy_from_slice(&bad.to_le_bytes());
        assert!(Mind::decode(&file).is_err(), "{bad}");
    }
}

#[test]
fn a_setting_out_of_range_still_makes_a_readable_file() {
    for (asked, held) in [(0, 1), (usize::MAX, MAX_CANDIDATE_SLOTS)] {
        let mut m = mind(asked);
        crowd(&mut m, 4, 2);
        assert_eq!(m.facets[0].cands.len(), held);
        let back = Mind::decode(&m.encode()).unwrap();
        assert_eq!(back.config.candidate_slots, held);
    }
}

#[test]
fn a_session_and_first_contact_use_the_setting() {
    let world = || dianoia_core_test_world::Coin(0);
    let mut by_session = mind(64);
    run_session(
        &mut world(),
        &mut by_session,
        &SessionConfig {
            learn: true,
            ..SessionConfig::default()
        },
    );
    assert_eq!(by_session.facets[0].cands.len(), 64);
    let mut by_contact = mind(64);
    assert_eq!(by_contact.facet_for(&world()).cands.len(), 64);
}

mod dianoia_core_test_world {
    use dianoia_core::bits::Obs;
    use dianoia_core::world::{world_id, Step, World};
    pub struct Coin(pub u32);
    impl World for Coin {
        fn id(&self) -> plato_room_core::Digest {
            world_id("coin", 1, &[])
        }
        fn name(&self) -> &str {
            "coin"
        }
        fn observe(&self, out: &mut Obs) {
            out.set(self.0 as usize % 4);
        }
        fn action_count(&self) -> u16 {
            if self.0 >= 8 {
                0
            } else {
                2
            }
        }
        fn action_tag(&self, a: u16) -> u32 {
            1 << a
        }
        fn act(&mut self, _: u16) -> Step {
            self.0 += 1;
            if self.0 >= 8 {
                Step::terminal(1)
            } else {
                Step::reward(1)
            }
        }
        fn max_steps(&self) -> u32 {
            8
        }
        fn begin_episode(&mut self, _: u64) {
            self.0 = 0;
        }
    }
}

#[test]
fn a_resized_facet_under_default_settings_still_round_trips() {
    let mut m = mind(64);
    crowd(&mut m, 40, 5);
    m.config.candidate_slots = CAND_SLOTS;
    let back = Mind::decode(&m.encode()).unwrap();
    assert_eq!(back.facets[0].cands, m.facets[0].cands);
}

/// Two rules propose eight conjunctions. Eight slots hold them all only if a collision moves on.
#[test]
fn a_collision_takes_the_next_free_slot() {
    let mut m = mind(8);
    let cfg = m.config.as_ref();
    let f = m.new_facet(world_id("pair", 1, &[]), "pair");
    m.facets.push(f);
    for (a, b) in [(1, 2), (3, 4)] {
        let mut world_obs = Obs::ZERO;
        world_obs.set(a);
        world_obs.set(b);
        let seen = SeenStep {
            world_obs,
            tag: 1,
            count: 2,
            active: Vec::new(),
        };
        learn_step(&mut m.facets[0], &seen, 1, &cfg);
    }
    assert_eq!(m.facets[0].candidate_count(), 8);
}
