//! The true entities: made-up Spanish companies and self-employed people,
//! each with valid identifiers, and the traps between them.

use std::collections::BTreeSet;

use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::ids;
use crate::manifest::Dataset;
use crate::words::{pick, Words};

/// Bank codes of the public register of the Spain pack: institutions, not
/// accounts. Branch and account numbers are drawn at random.
const BANKS: [u32; 12] = [49, 75, 81, 128, 182, 239, 487, 1465, 2038, 2080, 2100, 3058];

/// Domains of made-up free email providers.
pub const FREE_DOMAINS: [&str; 4] = [
    "correo-libre.example",
    "buzon.example",
    "mensajes.example",
    "postal-web.example",
];

/// The legal form of a company.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegalForm {
    /// Sociedad limitada.
    Sl,
    /// Sociedad anónima.
    Sa,
    /// Sociedad limitada unipersonal.
    Slu,
    /// Cooperativa.
    Coop,
    /// Comunidad de bienes.
    Cb,
}

impl LegalForm {
    /// How it is usually written after the name.
    pub fn short(self) -> &'static str {
        match self {
            LegalForm::Sl => "SL",
            LegalForm::Sa => "SA",
            LegalForm::Slu => "SLU",
            LegalForm::Coop => "S. Coop.",
            LegalForm::Cb => "CB",
        }
    }

    /// Other ways it is written, from dotted to spelled out.
    pub fn variants(self) -> &'static [&'static str] {
        match self {
            LegalForm::Sl => &["S.L.", "S.L", "SL", "Sociedad Limitada", "S. L."],
            LegalForm::Sa => &["S.A.", "SA", "Sociedad Anónima", "S. A."],
            LegalForm::Slu => &["S.L.U.", "SLU", "Sociedad Limitada Unipersonal"],
            LegalForm::Coop => &["S.Coop.", "Sociedad Cooperativa", "S. Coop."],
            LegalForm::Cb => &["C.B.", "CB", "Comunidad de Bienes"],
        }
    }

    fn cif_letter(self) -> char {
        match self {
            LegalForm::Sl | LegalForm::Slu => 'B',
            LegalForm::Sa => 'A',
            LegalForm::Coop => 'F',
            LegalForm::Cb => 'E',
        }
    }
}

/// An address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    /// `Calle`, `Avenida`…
    pub street_type: &'static str,
    /// The street name.
    pub street: String,
    /// The number.
    pub number: u32,
    /// Floor and door, such as `3º 2ª`, if any.
    pub floor: Option<String>,
    /// Postcode.
    pub postcode: String,
    /// City.
    pub city: String,
    /// Province code, two digits.
    pub province: String,
}

/// A true entity.
#[derive(Debug, Clone)]
pub struct Entity {
    /// Its id in the truth file, such as `E000001`.
    pub id: String,
    /// The name without legal form: `Construcciones García Moreno`, or the
    /// full name of a person.
    pub name: String,
    /// The legal form; `None` for a self-employed person.
    pub form: Option<LegalForm>,
    /// CIF, DNI or NIE.
    pub tax_id: String,
    /// Where it is.
    pub address: Address,
    /// Where it moved, which some sources have.
    pub moved: Option<Address>,
    /// Mobile phone.
    pub mobile: String,
    /// Landline.
    pub landline: String,
    /// Email.
    pub email: String,
    /// A second email domain it also uses.
    pub other_domain: String,
    /// Bank account.
    pub iban: String,
    /// The agency (gestoría) whose contacts some sources give for it.
    pub agency: Option<usize>,
    /// For a twin, the name of the entity it looks like.
    pub lookalike: Option<String>,
}

impl Entity {
    /// The name with its legal form, as the entity writes it.
    pub fn legal_name(&self) -> String {
        match self.form {
            Some(form) => format!("{} {}", self.name, form.short()),
            None => self.name.clone(),
        }
    }
}

/// An agency that manages the paperwork of many clients.
#[derive(Debug, Clone)]
pub struct Agency {
    /// Its email.
    pub email: String,
    /// Its phone.
    pub phone: String,
}

/// Two entities that look alike and are different: a trap.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Trap {
    /// One entity.
    pub left: String,
    /// The other.
    pub right: String,
    /// `name_collisions` or `shared_contacts`.
    pub kind: &'static str,
}

/// Makes entities one at a time, keeping names and ids unique.
pub struct World<'a> {
    words: &'a Words,
    dataset: &'a Dataset,
    names: BTreeSet<String>,
    tax_ids: BTreeSet<String>,
    next: u32,
    /// The agencies.
    pub agencies: Vec<Agency>,
    /// Clients each agency still takes.
    room: Vec<u32>,
    /// The traps so far.
    pub traps: Vec<Trap>,
}

fn chance(rng: &mut ChaCha8Rng, p: f64) -> bool {
    p > 0.0 && rng.random::<f64>() < p
}

/// Index from a table of shares, such as the legal forms.
fn weighted<'k>(rng: &mut ChaCha8Rng, shares: &'k [(&'k str, f64)]) -> &'k str {
    let total: f64 = shares.iter().map(|(_, share)| share).sum();
    let mut roll = rng.random::<f64>() * total;
    for (name, share) in shares {
        if roll < *share {
            return name;
        }
        roll -= share;
    }
    shares.last().map_or("SL", |(name, _)| name)
}

/// A slug for an email domain or local part: lower case ASCII letters and
/// digits, words joined by `sep`.
pub fn slug(text: &str, sep: &str) -> String {
    let plain: String = text
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'Á' => 'a',
            'é' | 'è' | 'É' => 'e',
            'í' | 'Í' => 'i',
            'ó' | 'ò' | 'Ó' => 'o',
            'ú' | 'ü' | 'Ú' => 'u',
            'ñ' | 'Ñ' => 'n',
            'ç' => 'c',
            other => other,
        })
        .collect();
    plain
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| {
            !word.is_empty() && !matches!(*word, "de" | "del" | "la" | "las" | "los" | "y" | "e")
        })
        .collect::<Vec<_>>()
        .join(sep)
}

impl<'a> World<'a> {
    /// A world for `dataset`, with its agencies.
    pub fn new(words: &'a Words, dataset: &'a Dataset, rng: &mut ChaCha8Rng) -> Self {
        let mut world = Self {
            words,
            dataset,
            names: BTreeSet::new(),
            tax_ids: BTreeSet::new(),
            next: 0,
            agencies: Vec::new(),
            room: Vec::new(),
            traps: Vec::new(),
        };
        for index in 0..dataset.traps.agencies {
            let name = format!("asesoria {} {}", pick(rng, &words.surnames), index + 1);
            world.agencies.push(Agency {
                email: format!("gestion@{}.example", slug(&name, "-")),
                phone: format!(
                    "9{:02}{:06}",
                    10 + index % 80,
                    100_000 + rng.random_range(0..800_000u32)
                ),
            });
            world.room.push(dataset.traps.clients_per_agency);
        }
        world
    }

    fn unique_name(
        &mut self,
        rng: &mut ChaCha8Rng,
        make: impl Fn(&mut ChaCha8Rng, &Words) -> String,
    ) -> String {
        for _ in 0..50 {
            let name = make(rng, self.words);
            if self.names.insert(slug(&name, " ")) {
                return name;
            }
        }
        // The space of names ran short: a number makes it unique.
        loop {
            let name = format!(
                "{} {}",
                make(rng, self.words),
                rng.random_range(2..10_000u32)
            );
            if self.names.insert(slug(&name, " ")) {
                return name;
            }
        }
    }

    fn company_name(rng: &mut ChaCha8Rng, words: &Words) -> String {
        let sector = pick(rng, &words.sectors);
        let surname = pick(rng, &words.surnames);
        match rng.random_range(0..10u32) {
            0..=3 => format!("{sector} {surname} {}", pick(rng, &words.surnames)),
            4 => format!("{sector} {surname}"),
            5 => format!("{sector} {}", pick(rng, &words.places)),
            6 => format!(
                "{sector} {} {}",
                pick(rng, &words.adjectives),
                pick(rng, &words.places)
            ),
            7 => format!("Hermanos {surname} {}", pick(rng, &words.surnames)),
            8 => format!("{sector} {surname} e Hijos"),
            _ => format!("{surname} y {} {sector}", pick(rng, &words.surnames)),
        }
    }

    fn person_name(rng: &mut ChaCha8Rng, words: &Words) -> String {
        format!(
            "{} {} {}",
            pick(rng, &words.given_names),
            pick(rng, &words.surnames),
            pick(rng, &words.surnames)
        )
    }

    fn unique_tax_id(
        &mut self,
        rng: &mut ChaCha8Rng,
        form: Option<LegalForm>,
        province: u32,
    ) -> String {
        loop {
            let id = match form {
                Some(form) => {
                    ids::cif(form.cif_letter(), province, rng.random_range(0..100_000u32))
                }
                None if chance(rng, 0.15) => {
                    let prefix = ['X', 'Y', 'Z'][rng.random_range(0..3u32) as usize];
                    ids::nie(prefix, rng.random_range(0..10_000_000u32))
                }
                None => ids::dni(rng.random_range(1_000_000..100_000_000u32)),
            };
            if !ids::is_filler(&id) && self.tax_ids.insert(id.clone()) {
                return id;
            }
        }
    }

    fn address(&self, rng: &mut ChaCha8Rng) -> Address {
        let city = pick(rng, &self.words.cities);
        let postcode = rng.random_range(city.first..=city.last);
        let street_type = [
            "Calle",
            "Calle",
            "Calle",
            "Avenida",
            "Plaza",
            "Paseo",
            "Carretera",
        ][rng.random_range(0..7u32) as usize];
        Address {
            street_type,
            street: pick(rng, &self.words.streets).to_string(),
            number: rng.random_range(1..200u32),
            floor: chance(rng, 0.3).then(|| {
                format!(
                    "{}º {}ª",
                    rng.random_range(1..9u32),
                    rng.random_range(1..5u32)
                )
            }),
            postcode: format!("{postcode:05}"),
            city: city.name.clone(),
            province: city.province.clone(),
        }
    }

    /// The next entity. With `twin_of`, a different company with almost the
    /// same name, another tax id and the same city.
    pub fn entity(&mut self, rng: &mut ChaCha8Rng, twin_of: Option<&Entity>) -> Entity {
        self.next += 1;
        let id = format!("E{:07}", self.next);
        let forms: Vec<(&str, f64)> = self
            .dataset
            .legal_forms
            .iter()
            .map(|(name, share)| (name.as_str(), *share))
            .collect();
        let form = match twin_of {
            // A twin keeps the kind of name, with another form or none.
            Some(original) => original.form.map(|form| match form {
                LegalForm::Sl => LegalForm::Sa,
                LegalForm::Sa | LegalForm::Slu => LegalForm::Sl,
                other => other,
            }),
            None => match weighted(rng, &forms) {
                "SA" => Some(LegalForm::Sa),
                "SLU" => Some(LegalForm::Slu),
                "self_employed" => None,
                "other" => Some(if chance(rng, 0.5) {
                    LegalForm::Coop
                } else {
                    LegalForm::Cb
                }),
                _ => Some(LegalForm::Sl),
            },
        };
        let name = match twin_of {
            Some(original) => {
                let base = original.name.clone();
                let words = self.words;
                self.unique_name(rng, move |rng, _| {
                    match rng.random_range(0..3u32) {
                        // The same name: only the legal form and tax id differ.
                        0 => base.clone(),
                        1 => format!("{base} {}", pick(rng, &words.places)),
                        _ => format!("{base} {}", pick(rng, &words.adjectives)),
                    }
                })
            }
            None if form.is_none() => self.unique_name(rng, Self::person_name),
            None => self.unique_name(rng, Self::company_name),
        };
        let address = match twin_of {
            Some(original) => Address {
                number: rng.random_range(1..200u32),
                street: pick(rng, &self.words.streets).to_string(),
                ..original.address.clone()
            },
            None => self.address(rng),
        };
        let province: u32 = address.province.parse().unwrap_or(28);
        let tax_id = self.unique_tax_id(rng, form, province);
        let moved = chance(rng, self.dataset.company_moves).then(|| self.address(rng));
        let domain = format!("{}.example", slug(&name, "-"));
        let other_domain = format!("{}.example", slug(&name, ""));
        let email = if form.is_none() || chance(rng, 0.15) {
            let free = FREE_DOMAINS[rng.random_range(0..FREE_DOMAINS.len() as u32) as usize];
            format!("{}{}@{free}", slug(&name, "."), rng.random_range(1..100u32))
        } else {
            let local = ["info", "administracion", "contacto", "ventas", "facturas"]
                [rng.random_range(0..5u32) as usize];
            format!("{local}@{domain}")
        };
        let bank = BANKS[rng.random_range(0..BANKS.len() as u32) as usize];
        let iban = ids::iban(
            bank,
            rng.random_range(0..10_000u32),
            rng.random_range(0..10_000_000_000u64),
        );
        let agency = (0..self.room.len())
            .filter(|&index| self.room[index] > 0)
            .find(|_| chance(rng, 0.02));
        if let Some(index) = agency {
            self.room[index] -= 1;
        }
        Entity {
            id,
            name,
            form,
            tax_id,
            // Mobiles start with 6 or 7, landlines with 9 and the province.
            mobile: if chance(rng, 0.1) {
                format!(
                    "7{}{:07}",
                    rng.random_range(1..5u32),
                    rng.random_range(0..10_000_000u32)
                )
            } else {
                format!("6{:08}", rng.random_range(0..100_000_000u32))
            },
            landline: format!(
                "9{}{:06}",
                address.province,
                rng.random_range(0..1_000_000u32)
            ),
            address,
            moved,
            email,
            other_domain,
            iban,
            agency,
            lookalike: twin_of.map(|original| original.name.clone()),
        }
    }

    /// Records the traps between the clients of each agency.
    pub fn agency_traps(&mut self, entities: &[Entity]) {
        for agency in 0..self.agencies.len() {
            let clients: Vec<&Entity> = entities
                .iter()
                .filter(|entity| entity.agency == Some(agency))
                .collect();
            for (index, left) in clients.iter().enumerate() {
                for right in &clients[index + 1..] {
                    self.traps.push(Trap {
                        left: left.id.clone(),
                        right: right.id.clone(),
                        kind: "shared_contacts",
                    });
                }
            }
        }
    }
}
