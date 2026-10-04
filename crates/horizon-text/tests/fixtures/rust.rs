//! Crate docs are plain comments in the web grammar.
use std::collections::HashMap;

/// Looks up exchange rates.
#[derive(Clone, Debug)]
pub struct RateTable {
    rates: HashMap<String, f64>,
}

impl RateTable {
    /** Block doc. */
    pub fn lookup(&self, currency: &str) -> Option<f64> {
        // a comment
        self.rates.get(currency).copied()
    }
}

#![allow(dead_code)]
fn post(invoice: &Invoice) -> Result<Receipt, Error> {
    let rate = TABLE.lookup(&invoice.currency).ok_or(Error::Missing)?;
    let s = "escaped \" quote";
    let open = "unclosed
    /* multi
       line */ Ok(ledger.record(invoice, rate * 1_000.0, 0b1010, Self::MAX, None))
}
