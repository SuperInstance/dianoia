//! Read a mind file and report what the mind currently understands.
//!
//! Usage:
//!
//! ```text
//! dianoia-census --mind PATH [--bits N] [--concepts N]
//! ```
//!
//! One section per facet (per world the mind has ever met): steps lived,
//! outcome totals, the strongest bit signals with their evidence, and the
//! concept table with each concept's conjunction and evidence. The mind's
//! identity digest closes the report. This is the honest window into the
//! mind: nothing here is hand-written, everything was counted.

use dianoia_core::bits::OBS_BITS;
use dianoia_core::mind::Mind;
use dianoia_core::reason::{census_bit_line, census_line};
use dianoia_host::Args;

fn main() {
    let args = Args::parse(std::env::args().skip(1));
    let path = match args.get("mind") {
        Some(p) => p,
        None => {
            eprintln!("usage: dianoia-census --mind PATH [--bits N] [--concepts N]");
            std::process::exit(2);
        }
    };
    let bits = args.get_u32("bits").unwrap_or(16) as usize;
    let concepts = args.get_u32("concepts").unwrap_or(32) as usize;
    let mind = match dianoia_host::load_mind(Some(path), 0) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("mind load failed: {e}");
            std::process::exit(2);
        }
    };
    print_census(&mind, bits, concepts);
}

/// Print the census of a mind.
pub fn print_census(mind: &Mind, bits: usize, concepts: usize) {
    println!("mind {}", mind.identity_digest().to_hex());
    println!(
        "seed {} facets {} concepts {} steps {}",
        mind.seed,
        mind.facets.len(),
        mind.concept_count(),
        mind.step_count()
    );
    for f in mind.facets.iter() {
        println!();
        println!("facet {} steps {}", f.world.to_hex(), f.steps);
        println!(
            "world {} outcomes {}-{} concepts {}/{}",
            f.name,
            f.pos_total,
            f.neg_total,
            f.concepts.len(),
            f.concept_budget
        );
        // Strongest bits by |weight|, descending, tie: lower index.
        let mut ranked: Vec<usize> = (0..OBS_BITS).collect();
        ranked.sort_by(|&a, &b| f.bit_w[b].abs().cmp(&f.bit_w[a].abs()).then(a.cmp(&b)));
        let shown = ranked.into_iter().filter(|&b| f.bit_w[b] != 0).take(bits);
        println!("bits");
        for b in shown {
            println!("  {}", census_bit_line(b, f));
        }
        println!("concepts");
        let take = f.concepts.len().min(concepts);
        for (id, c) in f.concepts.iter().take(take).enumerate() {
            println!("  {}", census_line(id, c));
        }
    }
}
