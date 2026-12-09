//! Parsing a `postgres://` or `postgresql://` URL into the connection fields
//! it carries, which then go through the settings table like any other value.
//!
//! A URL can hold a password, so no message here repeats any part of it.

use super::settings::duration;

/// The fields a URL sets, as `[database]` keys and text values, in the order
/// the loader applies them.
#[derive(Debug, Default)]
pub(crate) struct UrlParts {
    pub(crate) fields: Vec<(&'static str, String)>,
}

impl UrlParts {
    pub(crate) fn get(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.as_str())
    }

    fn set(&mut self, key: &'static str, value: String) {
        self.fields.retain(|(k, _)| *k != key);
        self.fields.push((key, value));
    }
}

/// Parses `url`. An error says what's wrong without repeating the URL.
pub(crate) fn parse(url: &str) -> Result<UrlParts, String> {
    let rest = url
        .strip_prefix("postgresql://")
        .or_else(|| url.strip_prefix("postgres://"))
        .ok_or("a URL must start with postgres:// or postgresql://")?;
    let (rest, query) = match rest.split_once('?') {
        Some((r, q)) => (r, Some(q)),
        None => (rest, None),
    };
    let (authority, path) = match rest.split_once('/') {
        Some((a, p)) => (a, Some(p)),
        None => (rest, None),
    };
    let mut parts = UrlParts::default();
    let netloc = match authority.rsplit_once('@') {
        Some((userinfo, netloc)) => {
            let (user, password) = match userinfo.split_once(':') {
                Some((u, p)) => (u, Some(p)),
                None => (userinfo, None),
            };
            if !user.is_empty() {
                parts.set("user", decode(user, "its user")?);
            }
            if let Some(password) = password {
                parts.set("password", decode(password, "its password")?);
            }
            netloc
        }
        None => authority,
    };
    if !netloc.is_empty() {
        let mut hosts = Vec::new();
        let mut ports = Vec::new();
        for entry in netloc.split(',') {
            let (host, port) = split_host_port(entry)?;
            hosts.push(decode(host, "a host")?);
            ports.push(port);
        }
        if hosts.iter().any(String::is_empty) {
            return Err("a host in it is empty".into());
        }
        parts.set("host", hosts.join(","));
        if ports.iter().any(Option::is_some) {
            let ports: Vec<String> = ports
                .into_iter()
                .map(|p| p.unwrap_or("5432").to_owned())
                .collect();
            parts.set("port", ports.join(","));
        }
    }
    if let Some(path) = path
        && !path.is_empty()
    {
        parts.set("name", decode(path, "its database name")?);
    }
    for pair in query.into_iter().flat_map(|q| q.split('&')) {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair
            .split_once('=')
            .ok_or("a query parameter in it has no '='")?;
        let value = decode(value, "a query parameter")?;
        let key = match key {
            "host" => "host",
            "port" => "port",
            "dbname" => "name",
            "user" => "user",
            "password" => "password",
            "sslmode" => "sslmode",
            "sslrootcert" => "sslrootcert",
            "sslcert" => "sslcert",
            "sslkey" => "sslkey",
            "target_session_attrs" => "target_session_attrs",
            "application_name" => "application_name",
            "connect_timeout" => {
                // libpq's form: whole seconds. morm's own "5s" form is taken too.
                let value = if value.bytes().all(|b| b.is_ascii_digit()) && !value.is_empty() {
                    format!("{value}s")
                } else {
                    duration(&value).map_err(|e| format!("its connect_timeout: {e}"))?;
                    value
                };
                parts.set("connect_timeout", value);
                continue;
            }
            other => {
                return Err(format!(
                    "morm doesn't read its query parameter `{other}`; it reads host, port, \
                     dbname, user, password, sslmode, sslrootcert, sslcert, sslkey, \
                     target_session_attrs, connect_timeout and application_name"
                ));
            }
        };
        parts.set(key, value);
    }
    Ok(parts)
}

fn split_host_port(entry: &str) -> Result<(&str, Option<&str>), String> {
    if let Some(rest) = entry.strip_prefix('[') {
        let (host, after) = rest
            .split_once(']')
            .ok_or("an IPv6 host in it has no closing ']'")?;
        return match after.strip_prefix(':') {
            Some(port) => Ok((host, Some(port))),
            None if after.is_empty() => Ok((host, None)),
            None => Err("a host in it is malformed".into()),
        };
    }
    match entry.rsplit_once(':') {
        Some((host, port)) => Ok((host, Some(port))),
        None => Ok((entry, None)),
    }
}

/// Percent-decodes `s`, naming `what` on an error.
fn decode(s: &str, what: &str) -> Result<String, String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = bytes
                .get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok())
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .ok_or_else(|| format!("{what} in it has a bad %-escape"))?;
            out.push(hex);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| format!("{what} in it isn't UTF-8 once %-decoded"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(url: &str) -> Vec<(&'static str, String)> {
        parse(url).unwrap().fields
    }

    // covers: R-0065
    #[test]
    fn a_url_gives_each_part_it_holds() {
        assert_eq!(
            fields(
                "postgres://app:s%40cret@db.internal:5433/shop?sslmode=disable&connect_timeout=3"
            ),
            vec![
                ("user", "app".into()),
                ("password", "s@cret".into()),
                ("host", "db.internal".into()),
                ("port", "5433".into()),
                ("name", "shop".into()),
                ("sslmode", "disable".into()),
                ("connect_timeout", "3s".into()),
            ]
        );
        assert_eq!(fields("postgresql://db"), vec![("host", "db".into())]);
        assert_eq!(
            fields("postgres://%2Frun%2Fpostgresql/app"),
            vec![("host", "/run/postgresql".into()), ("name", "app".into())]
        );
        assert_eq!(
            fields("postgres:///app?host=/run/postgresql&user=me"),
            vec![
                ("name", "app".into()),
                ("host", "/run/postgresql".into()),
                ("user", "me".into())
            ]
        );
        assert_eq!(
            fields("postgres://a:5432,[::1]:5433,b/app"),
            vec![
                ("host", "a,::1,b".into()),
                ("port", "5432,5433,5432".into()),
                ("name", "app".into())
            ]
        );
    }

    // covers: R-0111
    #[test]
    fn an_error_never_repeats_the_url() {
        for url in [
            "mysql://u:hunter2@h/db",
            "postgres://u:hunter2@h/db?options=x",
            "postgres://u:hunter2%zz@h/db",
            "postgres://u:hunter2@[h/db",
        ] {
            let e = parse(url).unwrap_err();
            assert!(!e.contains("hunter2"), "{e}");
        }
    }
}
