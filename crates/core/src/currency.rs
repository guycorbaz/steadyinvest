//! The currencies that a bank account may hold: the active codes of ISO 4217 (list one), without the
//! fund codes, the precious metals, the special drawing right and the testing codes, which no bank
//! account of a group is kept in. A code that left the list (HRK, BGN, SLL, ANG, …) is left out too:
//! a bank account's currency never changes, so a typo such as "CFH" would stay for ever (E05-REQ-04).

/// Sorted, so that a binary search finds a code.
const ACTIVE: &[&str] = &[
    "AED", "AFN", "ALL", "AMD", "AOA", "ARS", "AUD", "AWG", "AZN", "BAM", "BBD", "BDT", "BHD",
    "BIF", "BMD", "BND", "BOB", "BRL", "BSD", "BTN", "BWP", "BYN", "BZD", "CAD", "CDF", "CHF",
    "CLP", "CNY", "COP", "CRC", "CUP", "CVE", "CZK", "DJF", "DKK", "DOP", "DZD", "EGP", "ERN",
    "ETB", "EUR", "FJD", "FKP", "GBP", "GEL", "GHS", "GIP", "GMD", "GNF", "GTQ", "GYD", "HKD",
    "HNL", "HTG", "HUF", "IDR", "ILS", "INR", "IQD", "IRR", "ISK", "JMD", "JOD", "JPY", "KES",
    "KGS", "KHR", "KMF", "KPW", "KRW", "KWD", "KYD", "KZT", "LAK", "LBP", "LKR", "LRD", "LSL",
    "LYD", "MAD", "MDL", "MGA", "MKD", "MMK", "MNT", "MOP", "MRU", "MUR", "MVR", "MWK", "MXN",
    "MYR", "MZN", "NAD", "NGN", "NIO", "NOK", "NPR", "NZD", "OMR", "PAB", "PEN", "PGK", "PHP",
    "PKR", "PLN", "PYG", "QAR", "RON", "RSD", "RUB", "RWF", "SAR", "SBD", "SCR", "SDG", "SEK",
    "SGD", "SHP", "SLE", "SOS", "SRD", "SSP", "STN", "SVC", "SYP", "SZL", "THB", "TJS", "TMT",
    "TND", "TOP", "TRY", "TTD", "TWD", "TZS", "UAH", "UGX", "USD", "UYU", "UZS", "VED", "VES",
    "VND", "VUV", "WST", "XAF", "XCD", "XCG", "XOF", "XPF", "YER", "ZAR", "ZMW", "ZWG",
];

/// PURE: whether `code`, as typed, is an active ISO 4217 currency that a bank account may hold.
/// Lower case is not folded: "chf" is no code.
pub fn is_active_currency(code: &str) -> bool {
    ACTIVE.binary_search(&code).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_sorted_and_made_of_three_capitals() {
        assert!(ACTIVE.windows(2).all(|w| w[0] < w[1]));
        assert!(
            ACTIVE
                .iter()
                .all(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()))
        );
    }

    #[test]
    fn only_active_currencies_are_taken() {
        for good in ["CHF", "EUR", "USD", "GBP", "JPY", "SEK", "XOF"] {
            assert!(is_active_currency(good), "{good}");
        }
        for bad in [
            "CFH", "chf", "GBX", "ILA", "HRK", "XAU", "XXX", "CHE", "BOV", "", "CH", "CHFX",
        ] {
            assert!(!is_active_currency(bad), "{bad}");
        }
    }
}
