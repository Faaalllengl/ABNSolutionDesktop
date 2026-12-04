use chrono::{Datelike, NaiveDate};

pub fn python_round(value: f64, digits: usize) -> f64 {
    if !value.is_finite() {
        return value;
    }
    // Rust's decimal formatter rounds the exact binary float to the requested
    // number of decimal places using ties-to-even, matching Python round(x, n).
    let rounded = format!("{value:.digits$}");
    rounded.parse::<f64>().unwrap_or(value)
}

fn date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok()
}

pub fn format_date_ru(value: &str) -> String {
    date(value)
        .map(|d| d.format("%d.%m.%Y").to_string())
        .unwrap_or_else(|| value.trim().to_owned())
}

pub fn format_date_ru_contract(value: &str) -> String {
    const MONTHS: [&str; 12] = [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ];
    match date(value) {
        Some(d) => format!(
            "«{:02}» {} {} г.",
            d.day(),
            MONTHS[d.month0() as usize],
            d.year()
        ),
        None => value.trim().to_owned(),
    }
}

pub fn format_date_en(value: &str) -> String {
    match date(value) {
        Some(d) => {
            let suffix = if (11..=13).contains(&(d.day() % 100)) {
                "th"
            } else {
                match d.day() % 10 {
                    1 => "st",
                    2 => "nd",
                    3 => "rd",
                    _ => "th",
                }
            };
            format!("{} {}{}, {}", d.format("%B"), d.day(), suffix, d.year())
        }
        None => value.trim().to_owned(),
    }
}

pub fn format_date_en_contract(value: &str) -> String {
    date(value)
        .map(|d| format!("{} {}, {}", d.format("%B"), d.day(), d.year()))
        .unwrap_or_else(|| value.trim().to_owned())
}

fn words_en(n: u64) -> String {
    const ONES: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = [
        "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if n < 20 {
        return ONES[n as usize].into();
    }
    if n < 100 {
        return if n % 10 == 0 {
            TENS[(n / 10) as usize].into()
        } else {
            format!("{}-{}", TENS[(n / 10) as usize], ONES[(n % 10) as usize])
        };
    }
    if n < 1000 {
        let rest = n % 100;
        return if rest == 0 {
            format!("{} hundred", ONES[(n / 100) as usize])
        } else {
            format!("{} hundred {}", ONES[(n / 100) as usize], words_en(rest))
        };
    }
    for (divisor, label) in [(1_000_000, "million"), (1_000, "thousand")] {
        if n >= divisor {
            let head = words_en(n / divisor);
            let rest = n % divisor;
            return if rest == 0 {
                format!("{head} {label}")
            } else {
                format!("{head} {label} {}", words_en(rest))
            };
        }
    }
    n.to_string()
}

fn words_ru(n: u64) -> String {
    const ONES: [&str; 20] = [
        "ноль",
        "один",
        "два",
        "три",
        "четыре",
        "пять",
        "шесть",
        "семь",
        "восемь",
        "девять",
        "десять",
        "одиннадцать",
        "двенадцать",
        "тринадцать",
        "четырнадцать",
        "пятнадцать",
        "шестнадцать",
        "семнадцать",
        "восемнадцать",
        "девятнадцать",
    ];
    const TENS: [&str; 10] = [
        "",
        "",
        "двадцать",
        "тридцать",
        "сорок",
        "пятьдесят",
        "шестьдесят",
        "семьдесят",
        "восемьдесят",
        "девяносто",
    ];
    const HUNDREDS: [&str; 10] = [
        "",
        "сто",
        "двести",
        "триста",
        "четыреста",
        "пятьсот",
        "шестьсот",
        "семьсот",
        "восемьсот",
        "девятьсот",
    ];
    if n < 20 {
        return ONES[n as usize].into();
    }
    if n < 100 {
        return if n % 10 == 0 {
            TENS[(n / 10) as usize].into()
        } else {
            format!("{} {}", TENS[(n / 10) as usize], ONES[(n % 10) as usize])
        };
    }
    if n < 1000 {
        let rest = n % 100;
        return if rest == 0 {
            HUNDREDS[(n / 100) as usize].into()
        } else {
            format!("{} {}", HUNDREDS[(n / 100) as usize], words_ru(rest))
        };
    }
    for (divisor, forms) in [
        (1_000_000, ["миллион", "миллиона", "миллионов"]),
        (1_000, ["тысяча", "тысячи", "тысяч"]),
    ] {
        if n >= divisor {
            let head = n / divisor;
            let rest = n % divisor;
            let last_two = head % 100;
            let last = head % 10;
            let form = if last == 1 && last_two != 11 {
                forms[0]
            } else if (2..=4).contains(&last) && !(12..=14).contains(&last_two) {
                forms[1]
            } else {
                forms[2]
            };
            return if rest == 0 {
                format!("{} {form}", words_ru(head))
            } else {
                format!("{} {form} {}", words_ru(head), words_ru(rest))
            };
        }
    }
    n.to_string()
}

fn grouped(value: f64) -> String {
    let raw = format!("{value:.2}");
    let (whole, fraction) = raw.split_once('.').unwrap_or((&raw, "00"));
    let mut out = String::new();
    for (index, ch) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{out}.{fraction}")
}

pub fn money_words(value: f64) -> (String, String) {
    let amount = python_round(value, 2);
    let whole = amount.trunc() as i64;
    let cents = python_round((amount - whole as f64) * 100.0, 0).trunc() as i64;
    let ru_whole = words_ru(whole.unsigned_abs());
    let en_whole = words_en(whole.unsigned_abs());
    let ru = format!("{} долларов США {:02} центов", capitalize(&ru_whole), cents);
    let en = format!(
        "{} US dollars and {} cents.",
        capitalize(&en_whole),
        words_en(cents.unsigned_abs())
    );
    (ru, en)
}

fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().chain(chars).collect(),
    }
}

pub fn safe_filename(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for ch in value.trim().chars() {
        if "<>:\"/\\|?*".contains(ch) {
            output.push('_');
        } else {
            output.push(ch);
        }
    }
    output.trim_matches([' ', '.']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_round_uses_decimal_ties_and_binary_float_value() {
        assert_eq!(python_round(2.5, 0), 2.0);
        assert_eq!(python_round(3.5, 0), 4.0);
        assert_eq!(python_round(2.675, 2), 2.67);
        assert_eq!(python_round(10.555, 2), 10.55);
    }
}
