//! The errors of the profiles, each a function of a value and the random
//! generator.

use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::world::{Address, Entity};

/// Keys next to each other on a Spanish QWERTY keyboard, row by row.
const ROWS: [&str; 3] = ["qwertyuiop", "asdfghjklñ", "zxcvbnm"];

fn neighbour(rng: &mut ChaCha8Rng, c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    for row in ROWS {
        let keys: Vec<char> = row.chars().collect();
        if let Some(at) = keys.iter().position(|&key| key == lower) {
            let left = at.checked_sub(1).map(|i| keys[i]);
            let right = keys.get(at + 1).copied();
            let chosen = match (left, right) {
                (Some(l), Some(r)) => {
                    if rng.random::<bool>() {
                        l
                    } else {
                        r
                    }
                }
                (Some(l), None) => l,
                (None, Some(r)) => r,
                (None, None) => lower,
            };
            return if c.is_uppercase() {
                chosen.to_uppercase().next().unwrap_or(chosen)
            } else {
                chosen
            };
        }
    }
    c
}

/// One typo: a letter replaced by its neighbour on the keyboard, a letter
/// added, a letter lost, or two letters swapped.
pub fn typo(rng: &mut ChaCha8Rng, value: &str) -> String {
    let mut chars: Vec<char> = value.chars().collect();
    let letters: Vec<usize> = (0..chars.len())
        .filter(|&i| chars[i].is_alphabetic())
        .collect();
    if letters.len() < 4 {
        return value.to_string();
    }
    let at = letters[rng.random_range(0..letters.len() as u32) as usize];
    match rng.random_range(0..4u32) {
        0 => chars[at] = neighbour(rng, chars[at]),
        1 => {
            let extra = neighbour(rng, chars[at]);
            chars.insert(at, extra);
        }
        2 => {
            chars.remove(at);
        }
        _ => {
            if at + 1 < chars.len() && chars[at + 1].is_alphabetic() {
                chars.swap(at, at + 1);
            } else if at > 0 {
                chars.swap(at - 1, at);
            }
        }
    }
    chars.into_iter().collect()
}

/// The legal name with its legal form written another way, or without it.
pub fn legal_form_variant(rng: &mut ChaCha8Rng, entity: &Entity) -> String {
    match entity.form {
        None => entity.name.clone(),
        Some(_) if rng.random_range(0..4u32) == 0 => entity.name.clone(),
        Some(form) => {
            let variants = form.variants();
            let variant = variants[rng.random_range(0..variants.len() as u32) as usize];
            let comma = if rng.random_range(0..3u32) == 0 {
                ","
            } else {
                ""
            };
            format!("{}{comma} {variant}", entity.name)
        }
    }
}

/// Common abbreviations of words in company names.
const ABBREVIATIONS: [(&str, &str); 10] = [
    ("Hermanos", "Hnos."),
    ("Construcciones", "Const."),
    ("Distribuciones", "Distrib."),
    ("Instalaciones", "Instal."),
    ("Transportes", "Transp."),
    ("Suministros", "Sumin."),
    ("Climatización", "Climat."),
    ("Telecomunicaciones", "Telecom."),
    ("Asesoría", "Ases."),
    ("e Hijos", "e Hijos"),
];

/// The name with the words it can abbreviate abbreviated.
pub fn abbreviate(value: &str) -> String {
    let mut out = value.to_string();
    for (word, short) in ABBREVIATIONS {
        out = out.replace(word, short);
    }
    out
}

/// The value without accents.
pub fn strip_accents(value: &str) -> String {
    value
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' => 'u',
            'Á' => 'A',
            'É' => 'E',
            'Í' => 'I',
            'Ó' => 'O',
            'Ú' => 'U',
            other => other,
        })
        .collect()
}

/// UTF-8 read as windows-1252: `é` becomes `Ã©`.
pub fn mojibake(value: &str) -> String {
    let (text, _, _) = encoding_rs::WINDOWS_1252.decode(value.as_bytes());
    text.into_owned()
}

/// The value in upper case, lower case, without accents, or with its
/// accents mangled by a wrong encoding.
pub fn case_and_accents(rng: &mut ChaCha8Rng, value: &str) -> String {
    match rng.random_range(0..10u32) {
        0..=4 => value.to_uppercase(),
        5..=6 => strip_accents(&value.to_uppercase()),
        7 => value.to_lowercase(),
        8 => strip_accents(value),
        _ => mojibake(value),
    }
}

/// The street line of `address`, written as usual.
pub fn street_line(address: &Address) -> String {
    let mut line = format!(
        "{} {}, {}",
        address.street_type, address.street, address.number
    );
    if let Some(floor) = &address.floor {
        line.push_str(&format!(", {floor}"));
    }
    line
}

/// The street line written another way: another form of the street type,
/// the number elsewhere, the floor left out.
pub fn address_format(rng: &mut ChaCha8Rng, address: &Address) -> String {
    let kind = match address.street_type {
        "Calle" => ["C/", "C/ ", "Calle", "Carrer", "C."][rng.random_range(0..5u32) as usize],
        "Avenida" => ["Avda.", "Av.", "Avenida", "Avinguda"][rng.random_range(0..4u32) as usize],
        "Plaza" => ["Pza.", "Pl.", "Plaza", "Plaça"][rng.random_range(0..4u32) as usize],
        "Paseo" => ["Pº", "P.º", "Paseo", "Passeig"][rng.random_range(0..4u32) as usize],
        other => other,
    };
    let separator = if kind.ends_with('/') { "" } else { " " };
    let street = format!("{kind}{separator}{}", address.street);
    let number = address.number;
    let mut line = match rng.random_range(0..3u32) {
        0 => format!("{street} {number}"),
        1 => format!("{street}, nº {number}"),
        _ => format!("{street}, {number}"),
    };
    if let Some(floor) = &address.floor {
        if rng.random::<bool>() {
            line.push_str(&format!(" {floor}"));
        }
    }
    line
}

/// The tax id with noise: dashes or spaces, its letter lost or in lower
/// case, leading zeros lost, a placeholder, or the id of `other`.
pub fn tax_id_noise(rng: &mut ChaCha8Rng, value: &str, other: &str) -> String {
    match rng.random_range(0..20u32) {
        0..=5 => {
            let (head, tail) = value.split_at(value.len().saturating_sub(1));
            if rng.random::<bool>() {
                format!("{head}-{tail}")
            } else {
                format!("{} {}", &head[..1], &value[1..])
            }
        }
        6..=8 => format!("ES{value}"),
        9..=10 => value[..value.len().saturating_sub(1)].to_string(),
        11..=12 => value.to_lowercase(),
        13..=14 => value.trim_start_matches('0').to_string(),
        15..=17 => ["00000000T", "B00000000", "X", "11111111H"][rng.random_range(0..4u32) as usize]
            .to_string(),
        // The worst: the id of another entity.
        _ => other.to_string(),
    }
}

/// A Spanish phone written another way.
pub fn phone_format(rng: &mut ChaCha8Rng, phone: &str) -> String {
    if phone.len() != 9 {
        return phone.to_string();
    }
    let (a, b, c, d) = (&phone[..3], &phone[3..5], &phone[5..7], &phone[7..]);
    match rng.random_range(0..6u32) {
        0 => format!("+34 {a} {b} {c} {d}"),
        1 => format!("0034{phone}"),
        2 => format!("{a} {b} {c} {d}"),
        3 => format!("{a}.{b}.{c}.{d}"),
        4 => format!("+34{phone}"),
        _ => format!("{a} {}{} {d}", b, c),
    }
}

/// The email with another domain of the entity, an alias or in upper case.
pub fn email_change(rng: &mut ChaCha8Rng, email: &str, other_domain: &str) -> String {
    let Some((local, domain)) = email.split_once('@') else {
        return email.to_string();
    };
    match rng.random_range(0..3u32) {
        0 if !crate::world::FREE_DOMAINS.contains(&domain) => format!("{local}@{other_domain}"),
        1 => format!("{local}+facturas@{domain}"),
        _ => email.to_uppercase(),
    }
}
