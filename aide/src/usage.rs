//! How much of the account and of each agent's context is used, from what Claude Code tells its
//! status line.

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meter {
    pub percent: f64,
    /// When it starts over, in seconds since 1970. 0 if that is not known.
    pub resets: i64,
}

impl Meter {
    fn read(v: &Value) -> Option<Self> {
        let resets = v["resets_at"].as_f64().unwrap_or(0.0) as i64;
        Some(Self { percent: v["used_percentage"].as_f64()?, resets })
    }

    /// Nothing is used any more once the time is up, even if no session has said so yet.
    pub fn at(self, now: i64) -> f64 {
        if self.resets != 0 && self.resets <= now { 0.0 } else { self.percent }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Account {
    pub five_hours: Option<Meter>,
    pub week: Option<Meter>,
    /// Where a company sets a limit in money.
    pub spend: Option<Meter>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Session {
    pub model: String,
    /// How much it thinks, as in "high". Empty if the model has no such levels.
    pub effort: String,
    /// Not known before the first answer.
    pub context: Option<f64>,
    /// The same in tokens.
    pub tokens: Option<u64>,
    /// The file with the session's record.
    pub record: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Usage {
    pub account: Account,
    pub sessions: [Session; 4],
}

impl Account {
    pub fn parse(text: &str) -> Self {
        let v: Value = serde_json::from_str(text).unwrap_or_default();
        let limit = |name: &str| Meter::read(&v["rate_limits"][name]);
        Self { five_hours: limit("five_hour"), week: limit("seven_day"), spend: limit("spend_limit") }
    }
}

impl Session {
    pub fn parse(text: &str) -> Self {
        let v: Value = serde_json::from_str(text).unwrap_or_default();
        Self {
            model: v["model"]["display_name"].as_str().unwrap_or_default().to_owned(),
            effort: v["effort"]["level"].as_str().unwrap_or_default().to_owned(),
            context: v["context_window"]["used_percentage"].as_f64(),
            tokens: v["context_window"]["total_input_tokens"].as_u64().filter(|t| *t > 0),
            record: v["transcript_path"].as_str().unwrap_or_default().to_owned(),
        }
    }
}

/// 39,625tk
pub fn tokens(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(d);
    }
    out + "tk"
}

/// A time when plans get more than usual. Announced by Anthropic; nothing in Claude Code says so.
struct Promotion {
    label: &'static str,
    start: i64,
    end: i64,
    plans: &'static [&'static str],
    /// Only for accounts made before this.
    before: &'static str,
}

/// support.claude.com/en/articles/19096155-holiday-2026-usage-promotion
const PROMOTIONS: [Promotion; 1] = [Promotion {
    label: "2x usage",
    start: 1_797_879_600,
    end: 1_799_020_800,
    plans: &["pro", "max", "ultra", "team", "enterprise"],
    before: "2026-12-21T18:00:00",
}];

/// What decides which promotions the user takes part in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    name: String,
    tier: String,
    /// When the account was made, in UTC, so that these sort by time.
    since: String,
}

impl Plan {
    /// Asks Claude Code. Slow.
    pub fn ask() -> Self {
        let out = terminal::path::command("claude").args(["auth", "status", "--json"]).output();
        let auth: Value = out.ok().and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or_default();
        let word = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let account = crate::trust::file().and_then(|f| std::fs::read_to_string(f).ok());
        let account: Value = account.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Self {
            name: word(&auth["subscriptionType"]),
            tier: word(&auth["planTier"]),
            since: word(&account["oauthAccount"]["accountCreatedAt"]),
        }
    }

    pub fn promotion(&self, now: i64) -> Option<(&'static str, i64)> {
        let special = ["usage_based", "hipaa", "higher_ed", "gov"].iter().any(|t| self.tier.contains(t));
        let found = PROMOTIONS.iter().find(|p| {
            (p.start..p.end).contains(&now)
                && p.plans.contains(&self.name.as_str())
                && !special
                && (self.since.is_empty() || self.since.as_str() < p.before)
        })?;
        Some((found.label, found.end))
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs() as i64)
}

/// A moment in the user's own time: the clock if it is within a day, or else the weekday, or the date.
pub fn moment(at: i64, now: i64) -> String {
    let format = match at - now {
        ..86_400 => c"%H:%M",
        86_400..604_800 => c"%a",
        _ => c"%b %-d",
    };
    when(at, format)
}

/// A moment in the user's own time zone, taken apart.
pub fn local(at: i64) -> libc::tm {
    // SAFETY: a `tm` of zeros is valid, and both pointers are to values that live here.
    unsafe {
        let mut parts: libc::tm = std::mem::zeroed();
        libc::localtime_r(&at, &mut parts);
        parts
    }
}

pub fn when(at: i64, format: &std::ffi::CStr) -> String {
    let (parts, mut out) = (local(at), [0u8; 32]);
    // SAFETY: strftime gets the real length of `out`.
    let length = unsafe { libc::strftime(out.as_mut_ptr().cast(), out.len(), format.as_ptr(), &parts) };
    String::from_utf8_lossy(&out[..length]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_claude_code_says() {
        let text = r#"{"transcript_path":"/a.jsonl","model":{"display_name":"Opus 5.6"},"effort":{"level":"high"},"context_window":{"used_percentage":42,"total_input_tokens":39625},
            "rate_limits":{"five_hour":{"used_percentage":6.5,"resets_at":1000},"seven_day":{"used_percentage":13}}}"#;
        let a = Account::parse(text);
        assert_eq!(a.five_hours, Some(Meter { percent: 6.5, resets: 1000 }));
        assert_eq!((a.week.unwrap().at(5000), a.spend), (13.0, None));
        assert_eq!((a.five_hours.unwrap().at(999), a.five_hours.unwrap().at(1000)), (6.5, 0.0));
        assert_eq!(Session::parse(text), Session { model: "Opus 5.6".into(), effort: "high".into(), context: Some(42.0), tokens: Some(39_625), record: "/a.jsonl".into() });
        assert_eq!(Session::parse(r#"{"context_window":{"used_percentage":null}}"#), Session::default());
        assert_eq!(Account::parse("half a fi"), Account::default());
    }

    #[test]
    fn promotions_need_the_right_plan_and_time() {
        let plan = |name: &str, since: &str| Plan { name: name.into(), since: since.into(), ..Plan::default() };
        let during = PROMOTIONS[0].start + 60;
        assert!(plan("pro", "2024-05-01T10:00:00Z").promotion(during).is_some());
        assert!(plan("pro", "2024-05-01T10:00:00Z").promotion(PROMOTIONS[0].end).is_none());
        assert!(plan("pro", "2026-12-25T10:00:00Z").promotion(during).is_none());
        assert!(plan("free", "").promotion(during).is_none());
    }

    #[test]
    fn tokens_are_easy_to_read() {
        assert_eq!([7, 999, 39_625, 1_000_000].map(tokens), ["7tk", "999tk", "39,625tk", "1,000,000tk"]);
    }
}
