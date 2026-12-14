pub fn decimal(value: f64, digits: usize) -> String {
    format!("{value:.digits$}").replace('.', ",")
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
