use crate::api::models::invoicing::{InvoiceJobKind, InvoiceStanding, TaxTreatment};
use crate::render::sanitise;
use crate::render::table::Cell;
use crate::render::theme;

const MICROS_PER_CENT: u64 = 10_000;

const HALF_A_CENT: u64 = MICROS_PER_CENT / 2;

const CENTS_PER_UNIT: u64 = 100;

pub fn amount_words(micros: i64, currency: &str) -> String {
    let cents = (micros.unsigned_abs() + HALF_A_CENT) / MICROS_PER_CENT;
    let sign = if micros < 0 && cents > 0 { "−" } else { "" };
    let units = cents / CENTS_PER_UNIT;
    let rest = cents % CENTS_PER_UNIT;
    format!(
        "{sign}{},{rest:02} {}",
        grouped(units),
        currency_symbol(currency)
    )
}

fn grouped(units: u64) -> String {
    let digits = units.to_string();
    let mut written = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            written.push('.');
        }
        written.push(digit);
    }
    written
}

fn currency_symbol(currency: &str) -> String {
    if currency.eq_ignore_ascii_case("eur") || currency.is_empty() {
        "€".to_owned()
    } else {
        sanitise::plain(&currency.to_uppercase())
    }
}

pub fn treatment_words(treatment: &TaxTreatment) -> String {
    match treatment {
        TaxTreatment::Domestic => "España".to_owned(),
        TaxTreatment::EuBusinessReverseCharge => "UE, inversión del sujeto pasivo".to_owned(),
        TaxTreatment::EuConsumer => "UE, particular".to_owned(),
        TaxTreatment::OutsideEu => "fuera de la UE".to_owned(),
        TaxTreatment::NotTaxed => "no sujeta".to_owned(),
        TaxTreatment::Other(key) => sanitise::plain(key),
    }
}

pub fn standing_cell(standing: InvoiceStanding) -> Cell {
    match standing {
        InvoiceStanding::Current => Cell::styled("vigente", theme::success()),
        InvoiceStanding::Replaced => Cell::styled("sustituida", theme::muted()),
        InvoiceStanding::Corrective => Cell::styled("rectificativa", theme::warning()),
    }
}

pub fn job_words(kind: &InvoiceJobKind) -> String {
    match kind {
        InvoiceJobKind::ArchivePdf => "guardar el PDF en Drive".to_owned(),
        InvoiceJobKind::EmailCustomer => "mandar el correo".to_owned(),
        InvoiceJobKind::PublishLedger => "publicar el registro".to_owned(),
        InvoiceJobKind::Other(key) => sanitise::plain(key),
    }
}

pub fn invoices_words(count: usize) -> String {
    if count == 1 {
        "1 factura".to_owned()
    } else {
        format!("{count} facturas")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_write_euros_with_a_comma_and_the_symbol() {
        assert_eq!(amount_words(12_100_000, "eur"), "12,10 €");
    }

    #[test]
    fn it_should_group_thousands_with_a_dot() {
        assert_eq!(amount_words(1_234_567_890_000, "eur"), "1.234.567,89 €");
    }

    #[test]
    fn it_should_round_half_a_cent_up() {
        assert_eq!(amount_words(15_000, "eur"), "0,02 €");
    }

    #[test]
    fn it_should_round_less_than_half_a_cent_down() {
        assert_eq!(amount_words(14_999, "eur"), "0,01 €");
    }

    #[test]
    fn it_should_write_a_negative_amount_with_a_minus_sign() {
        assert_eq!(amount_words(-12_100_000, "eur"), "−12,10 €");
    }

    #[test]
    fn it_should_write_zero_without_a_sign() {
        assert_eq!(amount_words(-4_000, "eur"), "0,00 €");
    }

    #[test]
    fn it_should_write_another_currency_by_its_code() {
        assert_eq!(amount_words(5_000_000, "usd"), "5,00 USD");
    }

    #[test]
    fn it_should_name_a_reverse_charge_in_spanish() {
        assert_eq!(
            treatment_words(&TaxTreatment::EuBusinessReverseCharge),
            "UE, inversión del sujeto pasivo"
        );
    }

    #[test]
    fn it_should_show_a_treatment_it_does_not_know_as_the_server_wrote_it() {
        assert_eq!(
            treatment_words(&TaxTreatment::Other("canary_islands".to_owned())),
            "canary_islands"
        );
    }

    #[test]
    fn it_should_count_one_invoice_in_the_singular() {
        assert_eq!(invoices_words(1), "1 factura");
    }
}
