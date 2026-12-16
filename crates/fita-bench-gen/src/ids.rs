//! Identifiers with valid check digits, made up: they follow the real
//! algorithms but are drawn at random, so they belong to no one known.

/// Letters of a DNI or NIE, by the number modulo 23.
const DNI_LETTERS: &[u8; 23] = b"TRWAGMYFPDXBNJZSQVHLCKE";

/// Control letters of a CIF whose control is a letter.
const CIF_LETTERS: &[u8; 10] = b"JABCDEFGHI";

/// Whether the digits of an id look like filler: the same digit, or digits
/// counting up or down (`12345678`). Real systems treat those as
/// placeholders, so the generator never makes them for an entity.
pub fn is_filler(id: &str) -> bool {
    let digits: Vec<i16> = id
        .chars()
        .filter_map(|c| c.to_digit(10))
        .map(|digit| digit as i16)
        .collect();
    let body = &digits[..digits.len().saturating_sub(1).max(7).min(digits.len())];
    body.len() >= 7 && {
        let step = body[1] - body[0];
        (-1..=1).contains(&step) && body.windows(2).all(|pair| pair[1] - pair[0] == step)
    }
}

/// The DNI of `number` (below 100,000,000): eight digits and the letter.
pub fn dni(number: u32) -> String {
    let number = number % 100_000_000;
    let letter = DNI_LETTERS[(number % 23) as usize] as char;
    format!("{number:08}{letter}")
}

/// The NIE with `prefix` (`X`, `Y` or `Z`) and `number` (below
/// 10,000,000).
pub fn nie(prefix: char, number: u32) -> String {
    let number = number % 10_000_000;
    let lead = match prefix {
        'Y' => 1,
        'Z' => 2,
        _ => 0,
    };
    let whole = lead * 10_000_000 + number;
    let letter = DNI_LETTERS[(whole % 23) as usize] as char;
    format!("{prefix}{number:07}{letter}")
}

/// The control of the seven digits of a CIF, as a digit from 0 to 9.
fn cif_control(digits: &str) -> u32 {
    let mut sum = 0;
    for (index, digit) in digits.chars().filter_map(|c| c.to_digit(10)).enumerate() {
        if index % 2 == 0 {
            let double = digit * 2;
            sum += double / 10 + double % 10;
        } else {
            sum += digit;
        }
    }
    (10 - sum % 10) % 10
}

/// The CIF with organization `letter` (such as `B` for an SL), province
/// `province` (two digits) and `number` (five digits).
pub fn cif(letter: char, province: u32, number: u32) -> String {
    let digits = format!("{:02}{:05}", province % 100, number % 100_000);
    let control = cif_control(&digits);
    // A, B, E and H take a digit; N, P, Q, R, S and W a letter; the rest
    // either: a digit here.
    let control = match letter {
        'N' | 'P' | 'Q' | 'R' | 'S' | 'W' => (CIF_LETTERS[control as usize] as char).to_string(),
        _ => control.to_string(),
    };
    format!("{letter}{digits}{control}")
}

/// The two national control digits of a Spanish account: one over the
/// bank and branch, one over the account number.
fn account_controls(bank: &str, branch: &str, account: &str) -> String {
    const WEIGHTS: [u32; 10] = [1, 2, 4, 8, 5, 10, 9, 7, 3, 6];
    let control = |digits: &str| {
        let sum: u32 = digits
            .chars()
            .filter_map(|c| c.to_digit(10))
            .zip(WEIGHTS)
            .map(|(digit, weight)| digit * weight)
            .sum();
        match 11 - sum % 11 {
            11 => 0,
            10 => 1,
            other => other,
        }
    };
    format!(
        "{}{}",
        control(&format!("00{bank}{branch}")),
        control(account)
    )
}

/// The IBAN of a Spanish account at `bank` (four digits), `branch` (four
/// digits) and `account` (ten digits), with valid national and IBAN check
/// digits.
pub fn iban(bank: u32, branch: u32, account: u64) -> String {
    let bank = format!("{:04}", bank % 10_000);
    let branch = format!("{:04}", branch % 10_000);
    let account = format!("{:010}", account % 10_000_000_000);
    let bban = format!(
        "{bank}{branch}{}{account}",
        account_controls(&bank, &branch, &account)
    );
    let check = fita_pack_api::iban::check_digits("ES", &bban).unwrap_or_else(|| "00".into());
    format!("ES{check}{bban}")
}
