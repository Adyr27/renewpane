pub mod bundled_rates;
pub mod convert;
pub mod currencies;
pub mod staleness;

#[cfg(test)]
mod tests {
    use super::{bundled_rates, currencies};

    #[test]
    fn fx_has_160_currencies_and_matching_bundled_rates() {
        assert_eq!(currencies::CURRENCIES.len(), 160);
        assert_eq!(bundled_rates::BUNDLED_FX_RATES.len(), 160);
        assert_eq!(bundled_rates::bundled_rate("USD"), Some(1.0));
        assert!(currencies::is_known_currency_code("php"));
        assert!(currencies::is_known_currency_code("USD"));
        assert!(!currencies::is_known_currency_code("ZZZ"));
    }
}
