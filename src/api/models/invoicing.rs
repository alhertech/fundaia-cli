use std::collections::BTreeMap;

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceKind {
    #[default]
    Invoice,
    CreditNote,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default, Deserialize)]
#[serde(from = "String")]
pub enum TaxTreatment {
    #[default]
    Domestic,
    EuBusinessReverseCharge,
    EuConsumer,
    OutsideEu,
    NotTaxed,
    Other(String),
}

impl From<String> for TaxTreatment {
    fn from(key: String) -> Self {
        match key.as_str() {
            "domestic" => Self::Domestic,
            "eu_business_reverse_charge" => Self::EuBusinessReverseCharge,
            "eu_consumer" => Self::EuConsumer,
            "outside_eu" => Self::OutsideEu,
            "not_taxed" => Self::NotTaxed,
            _ => Self::Other(key),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvoiceStanding {
    Current,
    Replaced,
    Corrective,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InvoiceView {
    pub id: String,
    pub kind: InvoiceKind,
    pub number: String,
    pub issued_at: String,
    pub total_micros: i64,
    pub currency: String,
    pub tax_treatment: TaxTreatment,
    pub replaced_by_document_id: Option<String>,
}

impl InvoiceView {
    pub fn standing(&self) -> InvoiceStanding {
        if self.kind == InvoiceKind::CreditNote {
            InvoiceStanding::Corrective
        } else if self.replaced_by_document_id.is_some() {
            InvoiceStanding::Replaced
        } else {
            InvoiceStanding::Current
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InvoicesPage {
    pub documents: Vec<InvoiceView>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxId {
    #[serde(rename = "type")]
    pub kind: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BillingDetails {
    pub name: String,
    pub email: Option<String>,
    pub line1: Option<String>,
    pub line2: Option<String>,
    pub postal_code: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub country: Option<String>,
    pub tax_id: Option<TaxId>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct BillingDetailsAnswer {
    pub details: Option<BillingDetails>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingDetailsChange {
    #[serde(flatten)]
    pub details: BillingDetails,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub replace_document_ids: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Replacement {
    pub original_id: String,
    pub credit_note_number: String,
    pub replacement_number: String,
    pub refunded_micros: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PendingVatCheck {
    pub message: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct BillingDetailsChanged {
    pub replacements: Vec<Replacement>,
    pub pending: Option<PendingVatCheck>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WorkspaceLink {
    pub url: String,
    pub expires_at: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WorkspaceLinkEmail {
    pub expires_at: String,
    pub to: String,
    pub subject: String,
    pub text: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct LinkRecipient {
    pub to: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TreatmentTotals {
    pub base_micros: i64,
    pub vat_micros: i64,
    pub total_micros: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LedgerTotals {
    pub base_micros: i64,
    pub vat_micros: i64,
    pub total_micros: i64,
    pub by_treatment: BTreeMap<TaxTreatment, TreatmentTotals>,
    pub fees_micros: i64,
    pub fees_vat_micros: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(from = "String")]
pub enum InvoiceJobKind {
    #[default]
    ArchivePdf,
    EmailCustomer,
    PublishLedger,
    Other(String),
}

impl From<String> for InvoiceJobKind {
    fn from(key: String) -> Self {
        match key.as_str() {
            "archive_pdf" => Self::ArchivePdf,
            "email_customer" => Self::EmailCustomer,
            "publish_ledger" => Self::PublishLedger,
            _ => Self::Other(key),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StuckJob {
    pub kind: InvoiceJobKind,
    pub document_number: Option<String>,
    pub attempts: u32,
    pub last_error: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ledger {
    pub documents: Vec<IgnoredAny>,
    pub fees: Vec<IgnoredAny>,
    pub totals: LedgerTotals,
    pub pending_jobs: u32,
    pub stuck_jobs: Vec<StuckJob>,
}
