//! A web page as plain text, for a question about a link kept in the Files tab.
//!
//! The AI tools get no web access from us: a page could tell them to send
//! something to it. Instead Glowtune opens the page itself, once, when you
//! ask, without cookies or sign-in, and hands over only its text. Pages on this
//! PC or the home network are never opened.

use std::net::IpAddr;
use std::sync::OnceLock;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(12);
/// The most of a page that's read, bytes.
const MAX_PAGE: usize = 3 * 1024 * 1024;
/// The most text handed over, bytes (what a local model reads of a file).
const MAX_TEXT: usize = 46 * 1024;

/// The page's text; None if it can't be read (a sign-in, not a page, offline).
pub async fn of(url: &str) -> Option<String> {
    let url = reqwest::Url::parse(url).ok()?;
    if !public(&url) {
        return None;
    }
    let mut r = client().get(url).send().await.ok()?;
    if !r.status().is_success() || r.remote_addr().is_some_and(|a| home(a.ip())) {
        return None;
    }
    let kind = r
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/html")
        .to_ascii_lowercase();
    let html = kind.contains("html");
    if !html && !kind.starts_with("text/") && !kind.contains("json") {
        return None;
    }
    let mut body = Vec::new();
    while let Some(part) = r.chunk().await.ok()? {
        body.extend_from_slice(&part);
        if body.len() > MAX_PAGE {
            break;
        }
    }
    let body = String::from_utf8_lossy(&body);
    let mut text = if html { read(&body) } else { body.into_owned() };
    if text.len() > MAX_TEXT {
        let mut end = MAX_TEXT;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    // A page that's only a script has next to nothing to read.
    (text.trim().len() > 40).then_some(text)
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(TIMEOUT)
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
            .redirect(reqwest::redirect::Policy::custom(|a| {
                if a.previous().len() < 6 && public(a.url()) {
                    a.follow()
                } else {
                    a.stop()
                }
            }))
            .build()
            .unwrap_or_default()
    })
}

/// A web address that isn't this PC or the home network by name.
fn public(url: &reqwest::Url) -> bool {
    let host = url.host_str().unwrap_or("").trim_matches(['[', ']']);
    let ip = host.parse::<IpAddr>();
    matches!(url.scheme(), "http" | "https")
        && match ip {
            Ok(ip) => !home(ip),
            Err(_) => {
                host.contains('.')
                    && ![".localhost", ".local", ".lan", ".internal", ".home.arpa"]
                        .iter()
                        .any(|end| host.trim_end_matches('.').ends_with(end))
            }
        }
}

fn home(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            v.is_loopback()
                || v.is_private()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
        }
        IpAddr::V6(v) => {
            v.to_ipv4_mapped().is_some_and(|v| home(IpAddr::V4(v)))
                || v.is_loopback()
                || v.is_unspecified()
                || v.is_unique_local()
                || v.is_unicast_link_local()
        }
    }
}

/// Everything inside these is left out.
const SKIP: [&str; 7] = [
    "script", "style", "noscript", "svg", "template", "iframe", "select",
];
/// These end a line.
const BLOCK: [&str; 22] = [
    "p",
    "div",
    "br",
    "li",
    "tr",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "title",
    "section",
    "article",
    "header",
    "footer",
    "blockquote",
    "pre",
    "td",
    "dd",
    "dt",
    "figcaption",
];

/// The words of a page, a line per block.
fn read(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push_str(&words(&rest[..at]));
        rest = &rest[at..];
        if let Some(note) = rest.strip_prefix("<!--") {
            rest = note.find("-->").map_or("", |e| &note[e + 3..]);
            continue;
        }
        let name: String = rest[1..]
            .trim_start_matches('/')
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase();
        if name.is_empty() && !rest[1..].starts_with(['!', '?', '/']) {
            out.push('<');
            rest = &rest[1..];
            continue;
        }
        let closing = rest[1..].starts_with('/');
        rest = rest.find('>').map_or("", |e| &rest[e + 1..]);
        if !closing && SKIP.contains(&name.as_str()) {
            rest = after(rest, &name);
        }
        if BLOCK.contains(&name.as_str()) {
            out.push('\n');
        }
    }
    out.push_str(&words(rest));
    let mut lines: Vec<String> = Vec::new();
    for l in out.lines() {
        let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if !l.is_empty() {
            lines.push(l);
        }
    }
    lines.join("\n")
}

/// What follows the end of an element that's left out.
fn after<'a>(rest: &'a str, name: &str) -> &'a str {
    let mut from = 0;
    while let Some(i) = rest[from..].find("</") {
        let at = from + i + 2;
        if rest
            .get(at..at + name.len())
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
        {
            return rest[at..].find('>').map_or("", |e| &rest[at + e + 1..]);
        }
        from = at;
    }
    ""
}

/// Text between tags: a line break there is only a space, and `&amp;` is "&".
fn words(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.bytes().take(10).position(|b| b == b';');
        match end.and_then(|e| Some((entity(&rest[1..e])?, e))) {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out.replace(['\n', '\r', '\t'], " ")
}

fn entity(name: &str) -> Option<char> {
    if let Some(n) = name.strip_prefix('#') {
        let code = match n.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => n.parse(),
        };
        return char::from_u32(code.ok()?);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_becomes_its_words() {
        let page = "<!doctype html><html><head><title>Desk\n lamps</title><style>p{}</style>\
            <script>if (a < b) document.write('</p>')</script></head><body><!-- a > b -->\
            <h1>Three &amp; a half</h1><p>Sit it <b>above</b> your eyes&nbsp;&#8211; not\n below.</p>\
            <svg><text>no</text></svg><ul><li>One<li>Two</ul>5 < 6 &unknown; x</body>";
        assert_eq!(
            read(page),
            "Desk lamps\nThree & a half\nSit it above your eyes – not below.\nOne\nTwo5 < 6 &unknown; x"
        );
        // Cut off anywhere, it still ends.
        for i in 0..page.len() {
            if page.is_char_boundary(i) {
                read(&page[..i]);
            }
        }
        read("é<é>é</é &é; <script>é</é");
    }

    #[test]
    fn nothing_on_this_pc_or_at_home_is_opened() {
        let ok = |u: &str| public(&reqwest::Url::parse(u).unwrap());
        assert!(ok("https://lamps.example/guide"));
        for no in [
            "http://localhost:8080/",
            "http://app.localhost/",
            "http://127.0.0.1/",
            "http://192.168.1.1/admin",
            "http://10.0.0.4/",
            "http://169.254.169.254/latest",
            "http://[::1]/",
            "http://[::ffff:192.168.1.1]/",
            "http://router/",
            "http://nas.local/",
            "ftp://a.example/",
        ] {
            assert!(!ok(no), "{no}");
        }
    }

    #[tokio::test]
    #[ignore = "goes online"]
    async fn a_real_page() {
        let text = of("https://example.com/").await.expect("a page");
        assert!(text.contains("Example Domain") && !text.contains('<'));
        assert!(of("https://example.com/no.png").await.is_none());
    }
}
