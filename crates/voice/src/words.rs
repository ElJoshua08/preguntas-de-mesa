//! Writes numbers out in words: the model garbles digits, above all years and decimals.

const UNITS: [&str; 30] = [
    "cero",
    "uno",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "once",
    "doce",
    "trece",
    "catorce",
    "quince",
    "dieciséis",
    "diecisiete",
    "dieciocho",
    "diecinueve",
    "veinte",
    "veintiuno",
    "veintidós",
    "veintitrés",
    "veinticuatro",
    "veinticinco",
    "veintiséis",
    "veintisiete",
    "veintiocho",
    "veintinueve",
];
const TENS: [&str; 10] = [
    "",
    "",
    "",
    "treinta",
    "cuarenta",
    "cincuenta",
    "sesenta",
    "setenta",
    "ochenta",
    "noventa",
];
const HUNDREDS: [&str; 10] = [
    "",
    "ciento",
    "doscientos",
    "trescientos",
    "cuatrocientos",
    "quinientos",
    "seiscientos",
    "setecientos",
    "ochocientos",
    "novecientos",
];
const ORDINALS: [&str; 11] = [
    "", "primero", "segundo", "tercero", "cuarto", "quinto", "sexto", "séptimo", "octavo",
    "noveno", "décimo",
];

/// Each word of `text`, split at its spaces, as it is to be read. There is one item per word, so
/// the interface can light them up.
pub fn spoken(text: &str) -> Vec<String> {
    let mut previous = "";
    text.split(' ')
        .map(|word| {
            let said = say_word(word, previous);
            previous = word;
            said
        })
        .collect()
}

fn say_word(word: &str, previous: &str) -> String {
    let start = word.find(char::is_alphanumeric).unwrap_or(word.len());
    let end = word.rfind(char::is_alphanumeric).map_or(start, |i| {
        i + word[i..].chars().next().map_or(0, char::len_utf8)
    });
    let core = &word[start..end];
    let said = number(core)
        .or_else(|| regnal(core, previous))
        .or_else(|| formula(core));
    match said {
        Some(said) => format!("{}{said}{}", &word[..start], &word[end..]),
        None => word.to_owned(),
    }
}

/// `1492`, `10.000` or `9,58`.
fn number(core: &str) -> Option<String> {
    let (whole, decimals) = match core.split_once(',') {
        Some((whole, decimals)) => (whole, Some(decimals)),
        None => (core, None),
    };
    let mut groups = whole.split('.');
    let first = groups.next()?;
    let grouped = groups.clone().next().is_some();
    if grouped && (first.len() > 3 || groups.any(|g| g.len() != 3)) {
        return None;
    }
    let mut said = cardinal(digits(&whole.replace('.', ""))?)?;
    if let Some(decimals) = decimals {
        let value = digits(decimals)?;
        let zeros = decimals.len() - decimals.trim_start_matches('0').len();
        said.push_str(" coma");
        said.push_str(&" cero".repeat(zeros));
        if value > 0 {
            said.push(' ');
            said.push_str(&cardinal(value)?);
        }
    }
    Some(said)
}

fn digits(text: &str) -> Option<u32> {
    let all_digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    all_digits.then(|| text.parse().ok()).flatten()
}

fn cardinal(n: u32) -> Option<String> {
    let part = |n: u32| cardinal(n);
    // `uno` loses its ending before `mil` and `millones`.
    let short = |n: u32| {
        part(n).map(|s| match s.strip_suffix("veintiuno") {
            Some(rest) => format!("{rest}veintiún"),
            None => s.strip_suffix("uno").map(|r| format!("{r}un")).unwrap_or(s),
        })
    };
    let join = |head: String, rest: u32| match rest {
        0 => Some(head),
        rest => Some(format!("{head} {}", part(rest)?)),
    };
    match n {
        0..30 => Some(UNITS[n as usize].to_owned()),
        30..100 => {
            let tens = TENS[(n / 10) as usize];
            match n % 10 {
                0 => Some(tens.to_owned()),
                unit => Some(format!("{tens} y {}", UNITS[unit as usize])),
            }
        }
        100 => Some("cien".to_owned()),
        101..1000 => join(HUNDREDS[(n / 100) as usize].to_owned(), n % 100),
        1000..2000 => join("mil".to_owned(), n % 1000),
        2000..1_000_000 => join(format!("{} mil", short(n / 1000)?), n % 1000),
        1_000_000..2_000_000 => join("un millón".to_owned(), n % 1_000_000),
        2_000_000..1_000_000_000 => {
            join(format!("{} millones", short(n / 1_000_000)?), n % 1_000_000)
        }
        _ => None,
    }
}

/// `Felipe II`, `Isabel I` or `siglo XIV`: ordinal up to ten and cardinal from there.
fn regnal(core: &str, previous: &str) -> Option<String> {
    // A lone C, D, L or M is a letter: vitamin C, Boney M.
    if core.len() == 1 && !matches!(core, "I" | "V" | "X") {
        return None;
    }
    let value = roman(core)?;
    let named = previous.chars().next().is_some_and(char::is_uppercase);
    if !named && previous != "siglo" {
        return None;
    }
    let Some(ordinal) = ORDINALS.get(value as usize) else {
        return cardinal(value);
    };
    let feminine = named && (previous.ends_with('a') || previous == "Isabel");
    Some(match ordinal.strip_suffix('o') {
        Some(stem) if feminine => format!("{stem}a"),
        _ => (*ordinal).to_owned(),
    })
}

fn roman(text: &str) -> Option<u32> {
    let values: Vec<u32> = text
        .chars()
        .map(|c| match c {
            'I' => Some(1),
            'V' => Some(5),
            'X' => Some(10),
            'L' => Some(50),
            'C' => Some(100),
            'D' => Some(500),
            'M' => Some(1000),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let total: i64 = values
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let subtracts = values.get(i + 1).is_some_and(|&next| v < next);
            if subtracts {
                -i64::from(v)
            } else {
                i64::from(v)
            }
        })
        .sum();
    u32::try_from(total).ok().filter(|&n| n > 0)
}

/// `H2O` or `K2`: letter by letter.
fn formula(core: &str) -> Option<String> {
    let mixed = core.chars().any(|c| c.is_ascii_digit())
        && core.chars().any(|c| c.is_ascii_uppercase())
        && core
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase());
    if !mixed {
        return None;
    }
    let mut parts = Vec::new();
    let mut rest = core;
    while let Some(first) = rest.chars().next() {
        let length = if first.is_ascii_digit() {
            rest.find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len())
        } else {
            1
        };
        let (piece, tail) = rest.split_at(length);
        parts.push(match digits(piece) {
            Some(value) => cardinal(value)?,
            None => letter(first).to_owned(),
        });
        rest = tail;
    }
    Some(parts.join(" "))
}

fn letter(c: char) -> &'static str {
    const NAMES: [&str; 26] = [
        "a",
        "be",
        "ce",
        "de",
        "e",
        "efe",
        "ge",
        "hache",
        "i",
        "jota",
        "ka",
        "ele",
        "eme",
        "ene",
        "o",
        "pe",
        "cu",
        "erre",
        "ese",
        "te",
        "u",
        "uve",
        "uve doble",
        "equis",
        "i griega",
        "zeta",
    ];
    NAMES[(c as u8 - b'A') as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> String {
        spoken(text).join(" ")
    }

    #[test]
    fn numbers_are_written_out() {
        for (written, said) in [
            (
                "¿Qué pasó en 1931?",
                "¿Qué pasó en mil novecientos treinta y uno?",
            ),
            (
                "en 9,58 segundos",
                "en nueve coma cincuenta y ocho segundos",
            ),
            ("5.000, 10.000 y", "cinco mil, diez mil y"),
            ("unas 267.000?", "unas doscientos sesenta y siete mil?"),
            ("el 100", "el cien"),
            ("1,05", "uno coma cero cinco"),
            ("21.000.000", "veintiún millones"),
            ("31.500", "treinta y un mil quinientos"),
            ("«2001: Una", "«dos mil uno: Una"),
            ("0", "cero"),
        ] {
            assert_eq!(read(written), said);
        }
    }

    #[test]
    fn roman_numerals_follow_a_name_or_a_century() {
        for (written, said) in [
            ("Felipe II", "Felipe segundo"),
            ("Isabel I de Castilla", "Isabel primera de Castilla"),
            ("Urraca I", "Urraca primera"),
            ("¿Y Felipe V?", "¿Y Felipe quinto?"),
            ("Luis XIV", "Luis catorce"),
            ("el siglo XIX", "el siglo diecinueve"),
            ("vitamina C", "vitamina C"),
            ("Boney M.", "Boney M."),
        ] {
            assert_eq!(read(written), said);
        }
    }

    #[test]
    fn formulas_are_spelled() {
        assert_eq!(read("H2O y CO2"), "hache dos o y ce o dos");
        assert_eq!(read("El K2"), "El ka dos");
    }

    #[test]
    fn there_is_one_item_per_word_and_the_rest_stays_as_it_was() {
        let text = "¿Quién  corrió los 100 metros, en 2009?";
        assert_eq!(spoken(text).len(), text.split(' ').count());
        assert_eq!(
            read("¿Quién escribió «Rayuela»?"),
            "¿Quién escribió «Rayuela»?"
        );
        assert_eq!(read(""), "");
    }
}
