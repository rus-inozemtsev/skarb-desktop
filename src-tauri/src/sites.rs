//! @see https://docs.rs/psl/latest/psl/fn.domain_str.html
//! @see https://docs.rs/url/latest/url/struct.Url.html
//! @see https://publicsuffix.org/learn/

use std::net::IpAddr;

use url::{Host, Url};

/// Address of a page or of an entry.
pub struct Site {
    url: Url,
    /// Whether the text had a scheme.
    has_scheme: bool,
}

impl Site {
    /// Reads the address of an entry. The scheme can be absent.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let has_scheme = text.contains("://");
        let url = if has_scheme {
            Url::parse(text)
        } else {
            Url::parse(&format!("https://{text}"))
        };
        let url = url.ok()?;
        let is_web = matches!(url.scheme(), "http" | "https") && url.host().is_some();
        is_web.then_some(Self { url, has_scheme })
    }

    /// Returns the scheme, the host and the port without the path.
    pub fn origin(&self) -> String {
        self.url.origin().ascii_serialization()
    }

    fn host(&self) -> &str {
        self.url
            .host_str()
            .unwrap_or_default()
            .trim_end_matches('.')
    }

    /// Checks that the pages come from this computer.
    fn is_loopback(&self) -> bool {
        match self.url.host() {
            Some(Host::Domain(name)) => name == "localhost" || name.ends_with(".localhost"),
            Some(Host::Ipv4(address)) => IpAddr::from(address).is_loopback(),
            Some(Host::Ipv6(address)) => IpAddr::from(address).is_loopback(),
            None => false,
        }
    }

    /// Returns the domain that one owner registered, or nothing for a computer name or an IP address.
    fn registrable_domain(&self) -> Option<&str> {
        match self.url.host()? {
            Host::Domain(_) => psl::domain_str(self.host()),
            _ => None,
        }
    }

    /// Checks that the saved address belongs to the same site as the page.
    ///
    /// - on a page without encryption accepts only an address that was saved without encryption
    /// - compares the registrable domains
    /// - compares the hosts and the ports if there is no registrable domain
    pub fn matches(&self, page: &Self) -> bool {
        if page.url.scheme() == "http"
            && !page.is_loopback()
            && !(self.has_scheme && self.url.scheme() == "http")
        {
            return false;
        }
        match (self.registrable_domain(), page.registrable_domain()) {
            (Some(own), Some(other)) => own == other,
            (None, None) => {
                self.host() == page.host()
                    && self.url.port_or_known_default() == page.url.port_or_known_default()
            }
            _ => false,
        }
    }

    /// Checks that the hosts are equal.
    pub fn has_same_host(&self, page: &Self) -> bool {
        self.host() == page.host()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(saved: &str, page: &str) -> bool {
        Site::parse(saved)
            .unwrap()
            .matches(&Site::parse(page).unwrap())
    }

    #[test]
    fn accepts_the_same_site() {
        assert!(matches("github.com", "https://github.com/login"));
        assert!(matches(
            "https://www.github.com/",
            "https://gist.github.com"
        ));
        assert!(matches("accounts.google.com", "https://mail.google.com"));
        assert!(matches("GitHub.com", "https://github.com."));
        assert!(matches("https://bank.co.uk", "https://login.bank.co.uk"));
        assert!(matches("пример.рф", "https://xn--e1afmkfd.xn--p1ai/"));
    }

    #[test]
    fn rejects_similar_sites() {
        assert!(!matches("github.com", "https://github.com.evil.com"));
        assert!(!matches("github.com", "https://evil-github.com"));
        assert!(!matches("github.com", "https://g\u{456}thub.com"));
        assert!(!matches("github.com", "https://github.com@evil.com"));
        assert!(!matches("github.com", "https://evil.com/github.com"));
        assert!(!matches("google.com", "https://gооgle.com"));
        assert!(!matches("bank.co.uk", "https://evil.co.uk"));
        assert!(!matches("me.github.io", "https://evil.github.io"));
        assert!(!matches("github.io", "https://evil.github.io"));
    }

    #[test]
    fn requires_encryption() {
        assert!(!matches("github.com", "http://github.com"));
        assert!(!matches("https://github.com", "http://github.com"));
        assert!(matches("http://router.example.com", "http://example.com"));
        assert!(matches("http://github.com", "https://github.com"));
    }

    #[test]
    fn compares_hosts_without_domains() {
        assert!(matches("localhost:3000", "http://localhost:3000/login"));
        assert!(matches("http://localhost:3000", "http://localhost:3000/a"));
        assert!(!matches("http://localhost:3000", "http://localhost:4000"));
        assert!(matches("http://192.168.0.1", "http://192.168.0.1/admin"));
        assert!(!matches("http://192.168.0.1", "http://192.168.0.2"));
        assert!(!matches("http://10.0.0.1", "https://0.0.1"));
    }

    #[test]
    fn rejects_other_addresses() {
        for text in ["", "chrome://settings", "file:///etc/passwd", "about:blank"] {
            assert!(Site::parse(text).is_none(), "{text}");
        }
    }
}
