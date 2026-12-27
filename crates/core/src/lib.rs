use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Actor {
    pub did: String,
    pub handle: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentDestination {
    pub scheme: String,
    pub address: String,
}

/// Syntactic allow-list only. This does NOT prove ownership, validity on-chain,
/// invoice status, or safety. Resolve/verify destinations in a dedicated wallet.
pub fn validate_payment_uri(input: &str) -> Result<PaymentDestination, &'static str> {
    let value = input.trim();
    if value.is_empty() || value.len() > 512 || value.chars().any(char::is_whitespace) {
        return Err("empty, oversized, or whitespace-containing destination");
    }
    if let Some((scheme, address)) = value.split_once(':') {
        let allowed = ["bitcoin", "lightning", "lnurl", "ethereum", "payto"];
        if !allowed.contains(&scheme) || address.is_empty() {
            return Err("unsupported payment URI scheme");
        }
        return Ok(PaymentDestination {
            scheme: scheme.into(),
            address: address.into(),
        });
    }
    if let Some((name, domain)) = value.split_once('@') {
        if !name.is_empty() && domain.contains('.') && !domain.starts_with('.') {
            return Ok(PaymentDestination {
                scheme: "lightning-address".into(),
                address: value.into(),
            });
        }
    }
    Err("expected supported wallet URI or Lightning Address")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_lightning_address() {
        let result = validate_payment_uri("creator@example.org").unwrap();
        assert_eq!(result.scheme, "lightning-address");
        assert_eq!(result.address, "creator@example.org");
    }

    #[test]
    fn accepts_supported_wallet_schemes() {
        for uri in [
            "bitcoin:bc1qexample",
            "lightning:lnbc123",
            "lnurl:example",
            "ethereum:0x1234",
            "payto:example",
        ] {
            assert!(validate_payment_uri(uri).is_ok(), "rejected: {uri}");
        }
    }

    #[test]
    fn rejects_unknown_scheme() {
        assert!(validate_payment_uri("javascript:alert(1)").is_err());
    }

    #[test]
    fn rejects_empty_and_whitespace_inputs() {
        assert!(validate_payment_uri("").is_err());
        assert!(validate_payment_uri("   ").is_err());
        assert!(validate_payment_uri("bitcoin:address with spaces").is_err());
    }

    #[test]
    fn rejects_oversized_destinations() {
        let uri = format!("bitcoin:{}", "a".repeat(512));
        assert!(validate_payment_uri(&uri).is_err());
    }

    #[test]
    fn rejects_empty_supported_scheme_addresses() {
        for uri in ["bitcoin:", "lightning:", "lnurl:", "ethereum:", "payto:"] {
            assert!(validate_payment_uri(uri).is_err(), "accepted: {uri}");
        }
    }

    #[test]
    fn rejects_malformed_lightning_addresses() {
        for address in ["@example.org", "creator@", "creator@.example.org"] {
            assert!(
                validate_payment_uri(address).is_err(),
                "accepted: {address}"
            );
        }
    }

    #[test]
    fn trims_outer_whitespace() {
        let result = validate_payment_uri("  bitcoin:bc1qexample  ").unwrap();
        assert_eq!(result.scheme, "bitcoin");
        assert_eq!(result.address, "bc1qexample");
    }
}
