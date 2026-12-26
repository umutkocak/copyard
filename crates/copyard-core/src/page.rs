//! The page something was copied from. Browsers put its address next to a copy.

use crate::{
    classify::link_host,
    secrets::{self, Secret},
    transform,
};

/// The longest address that is kept.
const MAX_BYTES: usize = 2_048;

/// An address the way it is kept: that of a web page, without what could sign someone in or
/// follow them around. `None` for everything else, such as `file:///report.html`.
pub fn keep(address: &str) -> Option<String> {
    let address = address.trim();
    if address.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (scheme, rest) = address.split_once("://")?;
    let scheme = ["https", "http"].into_iter().find(|web| scheme.eq_ignore_ascii_case(web))?;
    let (authority, rest) = split_before(rest, &['/', '?', '#']);
    // A name and a password can stand in front of the host.
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let site = format!("{scheme}://{host}");
    link_host(&site)?;

    let (rest, fragment) = split_before(rest, &['#']);
    let (whole_path, query) = split_before(rest, &['?']);
    let path = before_ticket(whole_path);
    let (query, fragment) = match path.len() == whole_path.len() {
        true => (without_keys(query), harmless_fragment(fragment)),
        false => Default::default(),
    };
    let shorter_and_shorter =
        [format!("{path}{query}{fragment}"), format!("{path}{query}"), path.to_owned(), String::new()];
    let rest = shorter_and_shorter.into_iter().find(|rest| site.len() + rest.len() <= MAX_BYTES)?;
    Some(transform::without_trackers(&(site + &rest)))
}

fn split_before<'a>(text: &'a str, ends: &[char]) -> (&'a str, &'a str) {
    text.split_at(text.find(ends).unwrap_or(text.len()))
}

/// Words in a path after which something random signs someone in: `/reset-password/8fK2…`.
const DOORS: &[&str] = &[
    "activat",
    "auth",
    "confirm",
    "invit",
    "login",
    "magic",
    "password",
    "recover",
    "reset",
    "session",
    "signin",
    "sign-in",
    "token",
    "unsubscribe",
    "verif",
];

/// The start of a path, up to what works like a key.
fn before_ticket(path: &str) -> &str {
    let mut at = 0;
    let mut is_behind_door = false;
    for step in path.split('/') {
        let is_ticket =
            is_known_key(step) || is_behind_door && step.len() >= 16 && secrets::looks_random(step);
        if is_ticket {
            return &path[..at];
        }
        let name = step.to_ascii_lowercase();
        is_behind_door |= DOORS.iter().any(|door| name.contains(door));
        at += step.len() + 1;
    }
    path
}

fn harmless_fragment(fragment: &str) -> String {
    let Some(place) = fragment.strip_prefix('#') else {
        return String::new();
    };
    if place.contains('=') {
        return without_keys(fragment);
    }
    // Some sites keep the key to what they show here, because browsers do not send it.
    let is_key = secrets::detect(place).is_some() || before_ticket(place).len() < place.len();
    if is_key { String::new() } else { fragment.to_owned() }
}

/// A query, or a fragment that looks like one, without the parameters that can sign someone
/// in.
fn without_keys(parameters: &str) -> String {
    let Some(sign) = parameters.chars().next() else {
        return String::new();
    };
    let kept: Vec<&str> =
        parameters[sign.len_utf8()..].split('&').filter(|parameter| !is_key(parameter)).collect();
    if kept.is_empty() { String::new() } else { format!("{sign}{}", kept.join("&")) }
}

/// Names of parameters that carry a key, in lower case and without `-` and `_`.
const KEYS: &[&str] =
    &["assertion", "auth", "code", "jwt", "key", "otp", "pass", "pw", "pwd", "sid", "sig", "ticket"];

/// The same, for names that contain them.
const PARTS_OF_KEYS: &[&str] = &[
    "accesskey",
    "apikey",
    "authcode",
    "authorization",
    "credential",
    "invit",
    "magiclink",
    "oobcode",
    "passcode",
    "passwd",
    "password",
    "saml",
    "secret",
    "session",
    "signature",
    "token",
    "xamz",
    "xgoog",
];

/// What looks random but only names a video, a list or a document.
const NAMES_OF_THINGS: &[&str] = &["docid", "id", "list", "v"];

fn is_key(parameter: &str) -> bool {
    let (name, value) = parameter.split_once('=').unwrap_or(("", parameter));
    let name: String =
        name.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect();
    KEYS.contains(&&*name)
        || PARTS_OF_KEYS.iter().any(|part| name.contains(part))
        || is_known_key(value)
        || secrets::detect(value) == Some(Secret::Password) && !NAMES_OF_THINGS.contains(&&*name)
}

fn is_known_key(text: &str) -> bool {
    matches!(secrets::detect(text), Some(Secret::Key | Secret::PrivateKey | Secret::Token))
}

/// What people call the site with this host: `github` for `github.com`, `bbc` for `bbc.co.uk`
/// and `docs.google` for `docs.google.com`.
pub fn site_name(host: &str) -> &str {
    let Some((name, ending)) = host.rsplit_once('.') else {
        return host;
    };
    if ending.bytes().all(|byte| byte.is_ascii_digit()) {
        return host;
    }
    match name.rsplit_once('.') {
        Some((name, "ac" | "co" | "com" | "edu" | "gen" | "gov" | "net" | "org")) if ending.len() == 2 => {
            name
        }
        _ => name,
    }
}

/// Stands around the parts of a site's name in the search index, so that the search for
/// `goo.gl` does not find what is from `google.com`. Nobody types it.
const EDGE: &str = "⌂";

/// A host the way the search index knows it: `⌂docs⌂google⌂` for `docs.google.com`.
pub(crate) fn for_index(host: &str) -> String {
    let name = site_name(host);
    let parts = if name.len() < host.len() { name.replace('.', EDGE) } else { host.to_owned() };
    format!("{EDGE}{parts}{EDGE}")
}

/// What the search index has for the pages of a site, if a word of a search is its host.
pub(crate) fn sought(word: &str) -> Option<String> {
    let host = word.strip_prefix("www.").unwrap_or(word);
    let (name, ending) = host.rsplit_once('.')?;
    let is_part = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_alphanumeric() || c == '-');
    let is_host = ending.len() > 1 && ending.chars().all(char::is_alphabetic) && name.split('.').all(is_part);
    is_host.then(|| for_index(host))
}

/// Whether an address belongs to a password manager: its extension, its page, or the
/// passwords a browser keeps itself. Not all of them mark what is copied there as private.
pub fn is_vault(address: &str) -> bool {
    let Some((scheme, rest)) = address.trim().split_once("://") else {
        return false;
    };
    let (host, path) = split_before(rest, &['/', '?', '#']);
    let [scheme, host, path] = [scheme, host, path].map(str::to_ascii_lowercase);
    match &*scheme {
        "chrome-extension" => EXTENSIONS.contains(&&*host),
        "brave" | "chrome" | "edge" | "opera" | "vivaldi" => {
            host == "password-manager" || path.starts_with("/passwords")
        }
        "https" => {
            let is_there = |(vault, start): &(&str, &str)| host == *vault && path.starts_with(start);
            VAULTS.iter().any(is_there) || is_one_password(&host)
        }
        _ => false,
    }
}

const VAULTS: &[(&str, &str)] = &[
    ("app.dashlane.com", ""),
    ("app.nordpass.com", ""),
    ("keepersecurity.ca", "/vault"),
    ("keepersecurity.com", "/vault"),
    ("keepersecurity.com.au", "/vault"),
    ("keepersecurity.eu", "/vault"),
    ("keepersecurity.jp", "/vault"),
    ("lastpass.com", "/vault"),
    ("my.lastpass.com", "/vault"),
    ("pass.proton.me", ""),
    ("passwords.google.com", ""),
    ("vault.bitwarden.com", ""),
    ("vault.bitwarden.eu", ""),
    ("vault.zoho.com", ""),
    ("vault.zoho.eu", ""),
];

/// Every family and team has a host of its own there.
fn is_one_password(host: &str) -> bool {
    let team =
        ["com", "ca", "eu"].iter().find_map(|ending| host.strip_suffix(ending)?.strip_suffix(".1password."));
    team.is_some_and(|team| !["blog", "developer", "releases", "status", "support", "www"].contains(&team))
}

/// The extensions of password managers, by their id in the stores of Chrome and Edge.
const EXTENSIONS: &[&str] = &[
    "aeblfdkhhhdcdjpifhhbdiojplfjncoa", // 1Password
    "dppgmdbiimibapkepcbdbmkaabgiofem", // 1Password, Edge
    "nngceckbapebfimnlniiiahkandclblb", // Bitwarden
    "jbkfoedolllekgbhcbcoahefnbanhhlh", // Bitwarden, Edge
    "naepdomgkenhinolocfifgehidddafch", // Browserpass
    "dphoaaiomekdhacmfoblfblmncpnbahm", // ChromeKeePass
    "fdjamakpfbbddfjaooikfcpapjohcfmg", // Dashlane
    "gehmmocbbkpblljhkekmfhjpfbkclbph", // Dashlane, Edge
    "kmcfomidfpdkfieipokbalgegidffkal", // Enpass
    "oboonakemofpalcgghocfoadofidjkkk", // KeePassXC
    "pdffhmdngciaglkoonimfcmckehcpafo", // KeePassXC, Edge
    "bfogiafebfohielmmehodmfbbebbbpei", // Keeper
    "lfochlioelphaglamdcakfjemolpichk", // Keeper, Edge
    "hdokiejnpimakedhajhdlcegeplioahd", // LastPass
    "bbcinlkgjjkejfdpemiealijmmooekmp", // LastPass, Edge
    "eiaeiblijfjekdanodkjadfinkhbfgcd", // NordPass
    "admmjipmmciaobhojoghlmleefbicajg", // Norton
    "didegimhafipceonhjepacocaffmoppf", // Passbolt
    "ghmbeldphafepmbegfdlkpapadhbakde", // Proton Pass
    "gcllgfdnfnllodcaambdaknbipemelie", // Proton Pass, Edge
    "pnlccmojcmeohlpggmfnbbiapkmbliob", // RoboForm
    "igkpcodhieompeloncfnbekccinhapdb", // Zoho Vault
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Shaped like a key of AWS, in two parts so that nobody takes it for a leak.
    const KEY: &str = concat!("AKIA", "Z7QK3MXV9TR2WLPD");
    const RANDOM: &str = "q8Zt3LmX7vRb2NcK9wYd";

    fn kept(address: &str) -> String {
        keep(address).unwrap_or_default()
    }

    #[test]
    fn pages_stay_as_they_are() {
        for address in [
            "https://github.com/umutkocak/copyard/issues?q=is%3Aopen&state=open",
            "http://localhost:3000/settings#profile",
            "https://docs.google.com/document/d/1BxiMVs0XRA5nFMdKvBdBZjgmUUqptlbs74OgvE2upms/edit",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PLrAXtmErZgOeiKm4sgNOknGvNjby9efdf",
            "https://example.com/password-managers/the-10-best-password-managers-of-2026",
            "https://github.com/rust-lang/rust/commit/8f1b2c3d4e5f60718293a4b5c6d7e8f901234567#diff",
            "https://tr.wikipedia.org/wiki/Çay#Tarihçe",
            "https://example.com",
        ] {
            assert_eq!(kept(address), address);
        }
        assert_eq!(kept("  HTTPS://Example.com/a \n"), "https://Example.com/a");
    }

    #[test]
    fn only_web_pages_are_kept() {
        for address in [
            "",
            "github.com/umutkocak",
            "file:///C:/Users/name/report.html",
            "about:blank",
            "chrome://settings",
            "chrome-extension://nngceckbapebfimnlniiiahkandclblb/popup.html",
            "javascript:alert(1)",
            "https://",
            "https:///a",
            "https://exa mple.com",
            "https://example.com/a b",
        ] {
            assert_eq!(keep(address), None, "{address}");
        }
    }

    #[test]
    fn what_signs_someone_in_is_left_out() {
        // In pieces, so that scanners for leaked keys do not take it for a real one.
        let token = concat!(
            "eyJhbGciOiJIUzI1NiJ9",
            ".eyJzdWIiOiIxMjM0NTY3ODkwIn0",
            ".dozjgNryP4J3jVmNHl0w5N_XgL0n3I9P",
        );
        for (address, expected) in [
            ("https://me:pass@example.com/a".to_owned(), "https://example.com/a"),
            (format!("https://example.com/back?code={RANDOM}&state=1"), "https://example.com/back?state=1"),
            (format!("https://example.com/a?access_token={RANDOM}"), "https://example.com/a"),
            (format!("https://example.com/a#access_token={RANDOM}&type=x"), "https://example.com/a#type=x"),
            (format!("https://example.com/a?next=/b&x={token}"), "https://example.com/a?next=/b"),
            (format!("https://example.com/a?who={KEY}"), "https://example.com/a"),
            (
                format!("https://example.com/f.pdf?X-Amz-Date=20261226&X-Amz-Signature={RANDOM}"),
                "https://example.com/f.pdf",
            ),
            (
                format!("https://example.com/reset-password/{RANDOM}?lang=en"),
                "https://example.com/reset-password/",
            ),
            (format!("https://example.com/app#/invite/{RANDOM}"), "https://example.com/app"),
            (format!("https://example.com/{token}/a"), "https://example.com/"),
            (
                format!("https://paste.example.com/?8e3cb8f1#{RANDOM}{RANDOM}"),
                "https://paste.example.com/?8e3cb8f1",
            ),
        ] {
            assert_eq!(kept(&address), expected, "{address}");
        }
    }

    #[test]
    fn trackers_are_left_out() {
        let address = "https://example.com/shoes?id=5&utm_source=mail&fbclid=x#sizes";
        assert_eq!(kept(address), "https://example.com/shoes?id=5#sizes");
    }

    #[test]
    fn long_addresses_lose_their_end() {
        let long = "a".repeat(MAX_BYTES);
        for (address, expected) in [
            (format!("https://example.com/a?b=1#{long}"), "https://example.com/a?b=1"),
            (format!("https://example.com/a?b={long}#c"), "https://example.com/a"),
            (format!("https://example.com/{long}?b=1#c"), "https://example.com"),
        ] {
            assert_eq!(kept(&address), expected);
        }
        assert_eq!(keep(&format!("https://{long}.com/")), None);
    }

    #[test]
    fn a_site_is_called_by_its_name() {
        for (host, name) in [
            ("github.com", "github"),
            ("docs.google.com", "docs.google"),
            ("bbc.co.uk", "bbc"),
            ("n11.com.tr", "n11"),
            ("t.co", "t"),
            ("com.tr", "com"),
            ("localhost", "localhost"),
            ("192.168.1.20", "192.168.1.20"),
        ] {
            assert_eq!(site_name(host), name);
        }
    }

    #[test]
    fn a_host_finds_its_site() {
        for (host, site) in [
            ("github.com", "⌂github⌂"),
            ("www.bbc.co.uk", "⌂bbc⌂"),
            ("docs.google.com", "⌂docs⌂google⌂"),
            ("notion.so", "⌂notion⌂"),
        ] {
            assert_eq!(sought(host).as_deref(), Some(site));
        }
        for word in
            ["github", "v1.2", "192.168.1.20", ".com", "a.", "a..de", "https://a.de", "a.de/b", "me@a.de"]
        {
            assert_eq!(sought(word), None, "{word}");
        }
        assert!(for_index("docs.google.com").contains(&sought("google.com").unwrap()));
        assert!(!for_index("google.com").contains(&sought("goo.gl").unwrap()));
        assert_eq!(for_index("localhost"), "⌂localhost⌂");
        assert_eq!(for_index("192.168.1.20"), "⌂192.168.1.20⌂");
    }

    #[test]
    fn password_managers_are_known() {
        for address in [
            "chrome-extension://nngceckbapebfimnlniiiahkandclblb/popup/index.html#/tabs/vault",
            "chrome://password-manager/passwords",
            "edge://settings/passwords",
            "edge://wallet/passwords",
            "https://vault.bitwarden.com/#/vault",
            "https://my.1password.com/vaults/all",
            "https://a-team.1password.eu/home",
            "https://lastpass.com/vault/",
            "https://passwords.google.com/",
        ] {
            assert!(is_vault(address), "{address}");
        }
        for address in [
            "chrome-extension://cjpalhdlnbpafiamejdnhcphjbkeiagm/dashboard.html",
            "chrome://settings",
            "https://support.1password.com/import/",
            "https://www.1password.com/",
            "https://1password.com/",
            "https://lastpass.com/pricing",
            "https://example.com/?from=https://vault.bitwarden.com/",
            "",
        ] {
            assert!(!is_vault(address), "{address}");
        }
    }
}
