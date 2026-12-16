//! The word lists of the generator, in `data/words/`, built into the
//! binary so a dataset does not depend on files around it.

use rand::Rng;
use rand_chacha::ChaCha8Rng;

/// A city with the postcodes of its centre.
#[derive(Debug, Clone)]
pub struct City {
    /// Province code, two digits.
    pub province: String,
    /// Its name.
    pub name: String,
    /// First postcode.
    pub first: u32,
    /// Last postcode.
    pub last: u32,
}

/// Every word list.
#[derive(Debug, Clone)]
pub struct Words {
    /// Kinds of business: `Construcciones`, `Transportes`…
    pub sectors: Vec<String>,
    /// Frequent surnames.
    pub surnames: Vec<String>,
    /// Frequent given names.
    pub given_names: Vec<String>,
    /// Generic place words: `del Norte`, `de la Vega`…
    pub places: Vec<String>,
    /// Adjectives for company names.
    pub adjectives: Vec<String>,
    /// Generic street names.
    pub streets: Vec<String>,
    /// Cities with real postcodes, which are not personal data.
    pub cities: Vec<City>,
}

fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

impl Words {
    /// The lists built into the generator.
    pub fn builtin() -> Self {
        let cities = lines(include_str!("../data/words/cities.txt"))
            .iter()
            .filter_map(|line| {
                let mut parts = line.split(',');
                Some(City {
                    province: parts.next()?.to_string(),
                    name: parts.next()?.to_string(),
                    first: parts.next()?.parse().ok()?,
                    last: parts.next()?.parse().ok()?,
                })
            })
            .collect();
        Self {
            sectors: lines(include_str!("../data/words/sectors.txt")),
            surnames: lines(include_str!("../data/words/surnames.txt")),
            given_names: lines(include_str!("../data/words/given_names.txt")),
            places: lines(include_str!("../data/words/places.txt")),
            adjectives: lines(include_str!("../data/words/adjectives.txt")),
            streets: lines(include_str!("../data/words/streets.txt")),
            cities,
        }
    }
}

/// One item of `list` at random. The index is drawn as a `u64`, so the
/// pick is the same on 32 and 64 bit machines.
pub fn pick<'a, T>(rng: &mut ChaCha8Rng, list: &'a [T]) -> &'a T {
    let index = rng.random_range(0..list.len() as u64) as usize;
    &list[index]
}
