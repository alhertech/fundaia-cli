pub fn decimal(value: f64, digits: usize) -> String {
    format!("{value:.digits$}").replace('.', ",")
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;

    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{} {}", decimal(size, 1), UNITS[unit])
    }
}

pub fn thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut written = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            written.push('.');
        }
        written.push(digit);
    }
    written
}

pub fn grouped(value: u64) -> String {
    if value < 10_000 {
        value.to_string()
    } else {
        thousands(value)
    }
}

#[cfg(test)]
mod tests {
    use super::decimal;

    #[test]
    fn it_should_write_a_decimal_comma() {
        assert_eq!(decimal(1.5, 1), "1,5");
    }

    #[test]
    fn it_should_round_to_the_digits_asked() {
        assert_eq!(decimal(0.31416, 2), "0,31");
    }

    #[test]
    fn it_should_write_no_comma_without_digits() {
        assert_eq!(decimal(42.4, 0), "42");
    }
}
