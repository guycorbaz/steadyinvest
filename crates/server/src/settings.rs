//! Settings, read from the environment. They never go to the database.

use std::net::SocketAddr;
use std::path::PathBuf;
use steadyinvest_services::{Access, Backups};

const PREFIX: &str = "STEADYINVEST_";

pub struct Settings {
    pub database: Access,
    pub public_address: PublicAddress,
    pub listen: SocketAddr,
    pub web_folder: PathBuf,
    /// For the SMTP password, which an administrator types in the application.
    pub private_folder: PathBuf,
    pub backup_folder: PathBuf,
    /// The folder of `pg_dump`, `pg_restore` and `psql`, when the system does not find the right ones.
    pub postgres_tools: Option<PathBuf>,
    /// Another address of EODHD, such as a stand-in for the tests of the image. The key goes there.
    pub eodhd_address: Option<String>,
}

/// The address members type in their browser, as `scheme://host[:port]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicAddress {
    origin: String,
    https: bool,
}

impl PublicAddress {
    /// Written as a browser writes an origin: lower case, without the default port.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        let (https, host) = match text.split_once("://")? {
            ("http", host) => (false, host),
            ("https", host) => (true, host),
            _ => return None,
        };
        let host = host.strip_suffix('/').unwrap_or(host);
        let authority: axum::http::uri::Authority = host.parse().ok()?;
        if authority.host().is_empty() || host.contains('@') {
            return None;
        }
        // `Authority` accepts a port that is not a number: refuse it here.
        let after_host = &host[authority.host().len()..];
        if !after_host.is_empty() && authority.port_u16().is_none() {
            return None;
        }
        let default_port = if https { 443 } else { 80 };
        let port = authority.port_u16().filter(|p| *p != default_port);
        let scheme = if https { "https" } else { "http" };
        let port = port.map(|p| format!(":{p}")).unwrap_or_default();
        Some(Self {
            origin: format!("{scheme}://{}{port}", authority.host()),
            https,
        })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub fn is_https(&self) -> bool {
        self.https
    }
}

impl Settings {
    pub fn backups(&self) -> Backups {
        Backups {
            folder: self.backup_folder.clone(),
            tools: self.postgres_tools.clone(),
            access: self.database.clone(),
        }
    }

    /// Every problem at once, each naming its setting and never its value.
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Result<Self, Vec<String>> {
        let mut problems = Vec::new();
        let value = |name: &str| get(&format!("{PREFIX}{name}")).filter(|v| !v.trim().is_empty());
        let mut required = |name: &str, found: Option<String>| {
            found.unwrap_or_else(|| {
                problems.push(format!("{PREFIX}{name} is missing"));
                String::new()
            })
        };
        let host = required("DATABASE_HOST", value("DATABASE_HOST"));
        let address = required("PUBLIC_ADDRESS", value("PUBLIC_ADDRESS"));
        // A secret comes from its setting, or from the file that `<setting>_FILE` names.
        let secret = |name: &str| match value(&format!("{name}_FILE")) {
            None => Ok(value(name)),
            Some(file) => std::fs::read_to_string(file)
                .ok()
                .map(|p| p.trim_end_matches(['\r', '\n']).to_string())
                .filter(|p| !p.is_empty())
                .map(Some)
                .ok_or(format!(
                    "{PREFIX}{name}_FILE names a file that is empty or cannot be read"
                )),
        };
        let password = match secret("DATABASE_PASSWORD") {
            Ok(password) => required("DATABASE_PASSWORD", password),
            Err(problem) => {
                problems.push(problem);
                String::new()
            }
        };

        let mut invalid = |name: &str, expected: &str| {
            problems.push(format!("{PREFIX}{name} is not valid: expected {expected}"));
        };
        let port = value("DATABASE_PORT").unwrap_or("5432".to_string());
        let port = port.trim().parse().unwrap_or_else(|_| {
            invalid("DATABASE_PORT", "a port number");
            0
        });
        let database = value("DATABASE_NAME").unwrap_or("steadyinvest".to_string());
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
        if !database.chars().all(plain) || database.len() > 50 {
            invalid(
                "DATABASE_NAME",
                "at most 50 lower-case letters, digits or underscores",
            );
        }
        let listen = value("LISTEN").unwrap_or("0.0.0.0:8080".to_string());
        let listen = listen.trim().parse().unwrap_or_else(|_| {
            invalid("LISTEN", "an address and a port, such as 0.0.0.0:8080");
            SocketAddr::from(([0, 0, 0, 0], 0))
        });
        let public_address = PublicAddress::parse(&address);
        if public_address.is_none() && !address.is_empty() {
            invalid(
                "PUBLIC_ADDRESS",
                "http:// or https:// with a host and nothing after it",
            );
        }
        match public_address {
            Some(public_address) if problems.is_empty() => Ok(Self {
                database: Access {
                    host,
                    port,
                    database,
                    user: value("DATABASE_USER").unwrap_or("steadyinvest".to_string()),
                    password,
                },
                public_address,
                listen,
                web_folder: value("WEB_FOLDER").unwrap_or("web".to_string()).into(),
                private_folder: value("PRIVATE_FOLDER")
                    .unwrap_or("private".to_string())
                    .into(),
                backup_folder: value("BACKUP_FOLDER")
                    .unwrap_or("backups".to_string())
                    .into(),
                postgres_tools: value("POSTGRES_TOOLS").map(PathBuf::from),
                eodhd_address: value("EODHD_ADDRESS"),
            }),
            _ => Err(problems),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pairs: &[(&str, &str)]) -> Result<Settings, Vec<String>> {
        Settings::read(|name| {
            pairs
                .iter()
                .find(|(n, _)| name == format!("{PREFIX}{n}"))
                .map(|(_, v)| (*v).to_string())
        })
    }

    const GOOD: [(&str, &str); 3] = [
        ("DATABASE_HOST", "database"),
        ("DATABASE_PASSWORD", "s3cret"),
        ("PUBLIC_ADDRESS", "http://localhost:8080"),
    ];

    /// E02-REQ-03
    #[test]
    fn each_missing_or_invalid_setting_is_named_and_no_value_shown() {
        let settings = read(&GOOD).ok().unwrap();
        assert_eq!(settings.database.database, "steadyinvest");
        assert_eq!(settings.database.port, 5432);

        let all = read(&[]).err().unwrap();
        for name in ["DATABASE_HOST", "DATABASE_PASSWORD", "PUBLIC_ADDRESS"] {
            assert!(
                all.contains(&format!("{PREFIX}{name} is missing")),
                "{all:?}"
            );
        }
        let blank = [GOOD[0], ("DATABASE_PASSWORD", " "), GOOD[2]];
        assert_eq!(
            read(&blank).err().unwrap(),
            ["STEADYINVEST_DATABASE_PASSWORD is missing"]
        );
        for (name, wrong) in [
            ("DATABASE_PORT", "s3cret"),
            ("DATABASE_NAME", "My base"),
            ("LISTEN", "nonsense"),
            ("PUBLIC_ADDRESS", "localhost:8080"),
            ("DATABASE_PASSWORD_FILE", "/does/not/exist"),
        ] {
            let mut pairs = vec![(name, wrong)];
            pairs.extend(GOOD);
            let problems = read(&pairs).err().unwrap();
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(problems[0].starts_with(&format!("{PREFIX}{name} ")));
            assert!(!problems[0].contains(wrong), "{problems:?}");
        }
    }

    #[test]
    fn the_public_address_reads_as_a_browser_writes_it() {
        let origin = |t: &str| PublicAddress::parse(t).map(|a| (a.origin, a.https));
        let some = |o: &str, https| Some((o.to_string(), https));
        assert_eq!(
            origin("http://Invest.Home.Arpa/"),
            some("http://invest.home.arpa", false)
        );
        assert_eq!(
            origin("https://invest.example:443"),
            some("https://invest.example", true)
        );
        assert_eq!(
            origin("http://[::1]:8080"),
            some("http://[::1]:8080", false)
        );
        for wrong in [
            "",
            "invest.home.arpa",
            "ftp://a",
            "http://",
            "http://a/b",
            "http://a?b",
            "http://u@a",
            "http://a:b",
            "http://a:",
        ] {
            assert_eq!(origin(wrong), None, "{wrong}");
        }
    }
}
