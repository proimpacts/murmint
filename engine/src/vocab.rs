use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

pub const MIN_KEY: usize = 5;

#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub term: String,
    pub sounds: Vec<String>,
    pub note: String,
    pub trained: bool,
}

pub fn entries(personal: &Value) -> Vec<Entry> {
    personal["vocabulary"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| {
                    let term = v["term"].as_str()?.to_string();
                    Some(Entry {
                        term,
                        sounds: v["sounds"]
                            .as_array()
                            .map(|s| s.iter().filter_map(|x| x.as_str().map(|x| x.to_string())).collect())
                            .unwrap_or_default(),
                        note: v["note"].as_str().unwrap_or("").to_string(),
                        trained: v["trained"].as_bool().unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn phonetic_key(s: &str) -> String {
    let t: String = s
        .to_lowercase()
        .nfd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .filter(|c| c.is_ascii_lowercase())
        .collect();
    if t.is_empty() {
        return String::new();
    }
    let mut t = t.replace("ph", "f").replace("ck", "k").replace("gh", "");
    for (a, b) in [("kn", "n"), ("wr", "r"), ("ps", "s")] {
        if t.starts_with(a) {
            t = format!("{b}{}", &t[a.len()..]);
        }
    }
    let chars: Vec<char> = t.chars().collect();
    let mut u = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c == 'c' {
            u.push(if chars.get(i + 1).is_some_and(|n| "eiy".contains(*n)) { 's' } else { 'k' });
        } else {
            u.push(c);
        }
    }
    let u = u
        .replace('q', "k")
        .replace('x', "ks")
        .replace('z', "s")
        .replace("sch", "sk")
        .replace("sh", "x")
        .replace("ch", "x")
        .replace("th", "t");
    let u: String = u.chars().filter(|c| !"aeiouyhw".contains(*c)).collect();
    let mut out = String::new();
    for ch in u.chars() {
        let g = match ch {
            'b' | 'p' => 'p',
            'f' | 'v' => 'f',
            'g' | 'j' | 'k' => 'k',
            's' => 's',
            'd' | 't' => 't',
            'l' => 'l',
            'm' | 'n' => 'n',
            'r' => 'r',
            'x' => 'x',
            o => o,
        };
        if !out.ends_with(g) {
            out.push(g);
        }
    }
    out
}

pub fn letters_of(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

pub fn entry_keys(v: &Entry) -> Vec<String> {
    let mut keys: Vec<String> = vec![];
    let mut add = |k: String| {
        if k.len() >= MIN_KEY && !keys.contains(&k) {
            keys.push(k);
        }
    };
    add(phonetic_key(&v.term));
    for s in &v.sounds {
        add(phonetic_key(s));
    }
    keys
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
}

pub fn fuzzy_replace(text: &str, vocabulary: &[Entry]) -> String {
    struct E {
        term: String,
        keys: Vec<String>,
        len: usize,
    }
    let entries: Vec<E> = vocabulary
        .iter()
        .map(|v| E { term: v.term.clone(), keys: entry_keys(v), len: letters_of(&v.term).len() })
        .filter(|e| !e.keys.is_empty())
        .collect();
    if entries.is_empty() {
        return text.to_string();
    }
    let mut parts: Vec<String> = vec![];
    let (mut cur, mut in_ws) = (String::new(), false);
    for c in text.chars() {
        if c.is_whitespace() != in_ws {
            parts.push(std::mem::take(&mut cur));
            in_ws = !in_ws;
        }
        cur.push(c);
    }
    parts.push(cur);
    if !parts.is_empty() && text.chars().next().is_some_and(|c| c.is_whitespace()) {}
    let idx: Vec<usize> =
        parts.iter().enumerate().filter(|(i, p)| i % 2 == 0 && !p.is_empty()).map(|(i, _)| i).collect();
    let mut out = String::new();
    let mut w = 0;
    if text.chars().next().is_some_and(|c| c.is_whitespace()) {}
    if let Some(&first) = idx.first() {
        for p in &parts[..first] {
            out.push_str(p);
        }
    }
    while w < idx.len() {
        let mut hit: Option<(usize, String)> = None;
        let mut size = 3.min(idx.len() - w);
        while size >= 1 && hit.is_none() {
            let slice: Vec<&String> = idx[w..w + size].iter().map(|i| &parts[*i]).collect();
            let lead: String = slice[0].chars().take_while(|c| !is_word_char(*c)).collect();
            let tail_rev: String = slice[size - 1].chars().rev().take_while(|c| !is_word_char(*c)).collect();
            let tail: String = tail_rev.chars().rev().collect();
            let words: Vec<String> = slice
                .iter()
                .enumerate()
                .map(|(k, x)| {
                    let mut x = x.to_string();
                    if k == 0 {
                        x = x[lead.len().min(x.len())..].to_string();
                    }
                    if k == size - 1 && x.len() >= tail.len() {
                        x.truncate(x.len() - tail.len());
                    }
                    x
                })
                .collect();
            let joined = words.join(" ");
            let key = phonetic_key(&joined);
            if key.len() >= MIN_KEY {
                let letters = letters_of(&joined).len();
                for e in &entries {
                    if joined == e.term {
                        continue;
                    }
                    if !e.keys.contains(&key) {
                        continue;
                    }
                    if (letters as f64) < e.len as f64 * 0.6 || (letters as f64) > e.len as f64 * 1.8 {
                        continue;
                    }
                    hit = Some((size, format!("{lead}{}{tail}", e.term)));
                    break;
                }
            }
            size -= 1;
        }
        if let Some((size, replacement)) = hit {
            out.push_str(&replacement);
            let last = idx[w + size - 1];
            if let Some(&next) = idx.get(w + size) {
                for p in &parts[last + 1..next] {
                    out.push_str(p);
                }
            } else {
                for p in &parts[last + 1..] {
                    out.push_str(p);
                }
            }
            w += size;
        } else {
            out.push_str(&parts[idx[w]]);
            if let Some(&next) = idx.get(w + 1) {
                for p in &parts[idx[w] + 1..next] {
                    out.push_str(p);
                }
            } else {
                for p in &parts[idx[w] + 1..] {
                    out.push_str(p);
                }
            }
            w += 1;
        }
    }
    out
}

pub fn clean_heard(heard: &str, term: &str) -> Option<(bool, Option<String>)> {
    let trim_start = |c: char| c.is_whitespace() || "\"'“”‘’".contains(c);
    let trim_end = |c: char| c.is_whitespace() || "\"'“”‘’.,!?;:…".contains(c);
    let h = heard
        .trim_start_matches(trim_start)
        .trim_end_matches(trim_end)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if h.is_empty() {
        return None;
    }
    if h.split(' ').count() > 6 {
        return None;
    }
    if letters_of(&h) == letters_of(term) {
        return Some((true, None));
    }
    Some((false, Some(h.to_lowercase())))
}

#[allow(dead_code)]
pub fn merge_sounds(existing: &[String], variants: &[String], term: &str) -> Vec<String> {
    let mut seen: Vec<String> = vec![letters_of(term)];
    seen.extend(existing.iter().map(|s| letters_of(s)));
    let mut out: Vec<String> = existing.to_vec();
    for v in variants {
        let k = letters_of(v);
        if !k.is_empty() && !seen.contains(&k) {
            seen.push(k);
            out.push(v.clone());
        }
    }
    out
}


// ---------- learning how you say your words ----------
//
// Each word in the vocabulary can carry `heard`: the forms the speech model wrote when you said it, each with a score
// and when it was last heard. A form heard about twice lately becomes one of the word's `sounds`, which turn it into
// your spelling straight away. Scores fade, so a way of saying a word you've stopped using is forgotten, and a form you
// removed by hand is listed in `notHeardAs` and never learned again.

/// The score at which a heard form starts being corrected to your word.
pub const PROMOTE: f64 = 1.8;
/// A score halves for every this many days the form isn't heard.
const HALF_LIFE_DAYS: f64 = 30.0;
/// A learned form that fades below this is dropped.
const FORGET: f64 = 0.25;

/// A score after time has passed since it was last raised.
pub fn faded(score: f64, last: u64, now: u64) -> f64 {
    let days = now.saturating_sub(last) as f64 / 86_400_000.0;
    score * 0.5f64.powf(days / HALF_LIFE_DAYS)
}

fn heard_key(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn has_sound(entry: &Value, form: &str) -> bool {
    entry["sounds"].as_array().is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|x| letters_of(x) == letters_of(form))))
}

fn drop_sound(entry: &mut Value, form: &str) {
    if let Some(a) = entry["sounds"].as_array_mut() {
        a.retain(|x| !x.as_str().is_some_and(|x| letters_of(x) == letters_of(form)));
    }
}

/// Records that the speech model wrote `heard` when you said your word `term`. Returns true when the vocabulary changed.
pub fn record_heard(personal: &mut Value, heard: &str, term: &str, now: u64) -> bool {
    let form = heard_key(heard);
    if form.is_empty() || letters_of(&form) == letters_of(term) {
        return false;
    }
    let Some(list) = personal["vocabulary"].as_array_mut() else { return false };
    let Some(at) = list.iter().position(|e| e["term"].as_str().is_some_and(|t| t == term))
        .or_else(|| list.iter().position(|e| e["term"].as_str().is_some_and(|t| t.eq_ignore_ascii_case(term))))
    else {
        return false;
    };
    if list[at]["notHeardAs"].as_array().is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|x| heard_key(x) == form))) {
        return false;
    }
    // the same form meant another word before: that mapping loses half its weight, and stops being used once it's weak
    for (i, e) in list.iter_mut().enumerate() {
        if i == at {
            continue;
        }
        let mut weak = false;
        for h in e["heard"].as_array_mut().into_iter().flatten() {
            if h["as"].as_str() == Some(form.as_str()) {
                let score = faded(h["score"].as_f64().unwrap_or(0.0), h["last"].as_u64().unwrap_or(now), now) * 0.5;
                h["score"] = serde_json::json!(score);
                h["last"] = serde_json::json!(now);
                weak = h["learned"] == serde_json::json!(true) && score < PROMOTE;
            }
        }
        if weak {
            drop_sound(e, &form);
        }
    }
    let entry = &mut list[at];
    if !entry["heard"].is_array() {
        entry["heard"] = serde_json::json!([]);
    }
    let heard_list = entry["heard"].as_array_mut().unwrap();
    let pos = heard_list.iter().position(|h| h["as"].as_str() == Some(form.as_str()));
    let h = match pos {
        Some(i) => &mut heard_list[i],
        None => {
            heard_list.push(serde_json::json!({ "as": form, "score": 0.0, "last": now }));
            heard_list.last_mut().unwrap()
        }
    };
    let score = faded(h["score"].as_f64().unwrap_or(0.0), h["last"].as_u64().unwrap_or(now), now) + 1.0;
    h["score"] = serde_json::json!(score);
    h["last"] = serde_json::json!(now);
    h["count"] = serde_json::json!(h["count"].as_u64().unwrap_or(0) + 1);
    if score >= PROMOTE && !has_sound(entry, &form) {
        entry["heard"].as_array_mut().unwrap().iter_mut().filter(|h| h["as"].as_str() == Some(form.as_str())).for_each(|h| h["learned"] = serde_json::json!(true));
        if !entry["sounds"].is_array() {
            entry["sounds"] = serde_json::json!([]);
        }
        entry["sounds"].as_array_mut().unwrap().push(Value::String(form));
    }
    true
}

/// Drops heard forms that have faded away; a learned one stops being corrected too. Returns true when anything changed.
pub fn forget_faded(personal: &mut Value, now: u64) -> bool {
    let mut changed = false;
    for e in personal["vocabulary"].as_array_mut().into_iter().flatten() {
        let Some(list) = e["heard"].as_array().cloned() else { continue };
        let (keep, gone): (Vec<Value>, Vec<Value>) = list.into_iter()
            .partition(|h| faded(h["score"].as_f64().unwrap_or(0.0), h["last"].as_u64().unwrap_or(now), now) >= FORGET);
        if gone.is_empty() {
            continue;
        }
        for h in &gone {
            if h["learned"] == serde_json::json!(true) {
                if let Some(form) = h["as"].as_str() {
                    drop_sound(e, form);
                }
            }
        }
        e["heard"] = Value::Array(keep);
        changed = true;
    }
    changed
}

/// How many letters must change to turn one spelling into the other.
fn letter_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (letters_of(a).chars().collect(), letters_of(b).chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut prev = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let cur = row[j];
            row[j] = (row[j] + 1).min(row[j - 1] + 1).min(prev + usize::from(a[i - 1] != b[j - 1]));
            prev = cur;
        }
    }
    row[b.len()]
}

/// What adding a word by voice did.
#[derive(Debug, PartialEq)]
pub enum Added {
    New,
    Known,
    /// It sounds like a word you already have, spelled another way: that word now takes this spelling.
    Respelled(String),
}

/// Adds a word, or, when it sounds just like one you have but is spelled differently, changes that word's spelling.
/// The old spelling is kept as a heard form, so it's corrected to the new one.
pub fn add_or_respell(personal: &mut Value, term: &str, id: String, now: u64) -> Added {
    if !personal["vocabulary"].is_array() {
        personal["vocabulary"] = serde_json::json!([]);
    }
    let list = personal["vocabulary"].as_array_mut().unwrap();
    if list.iter().any(|e| e["term"].as_str().is_some_and(|t| t.eq_ignore_ascii_case(term))) {
        return Added::Known;
    }
    // it must sound the same and be spelled almost the same, so two different short names are never merged
    let key = phonetic_key(term);
    let same = (key.len() >= 3).then(|| list.iter().position(|e| e["term"].as_str().is_some_and(|t| phonetic_key(t) == key && letter_distance(t, term) <= 2))).flatten();
    if let Some(i) = same {
        let old = list[i]["term"].as_str().unwrap_or("").to_string();
        let e = &mut list[i];
        e["term"] = Value::String(term.to_string());
        let form = heard_key(&old);
        if !e["heard"].is_array() {
            e["heard"] = serde_json::json!([]);
        }
        e["heard"].as_array_mut().unwrap().push(serde_json::json!({ "as": form, "score": PROMOTE, "last": now, "count": 1, "learned": true }));
        if !e["sounds"].is_array() {
            e["sounds"] = serde_json::json!([]);
        }
        if !has_sound(e, &form) {
            e["sounds"].as_array_mut().unwrap().push(Value::String(form));
        }
        return Added::Respelled(old);
    }
    list.push(serde_json::json!({ "id": id, "term": term, "sounds": [], "note": "voice" }));
    Added::New
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 86_400_000;
    fn personal_with(term: &str) -> Value {
        serde_json::json!({ "vocabulary": [{ "id": "1", "term": term, "sounds": [], "note": "manual" }] })
    }

    #[test]
    fn a_way_of_saying_a_word_is_learned_after_it_is_heard_twice() {
        let mut p = personal_with("Kubernetes");
        assert!(record_heard(&mut p, "Cooper Nettys", "Kubernetes", 0));
        assert!(p["vocabulary"][0]["sounds"].as_array().unwrap().is_empty(), "once is not enough");
        record_heard(&mut p, "cooper  nettys", "Kubernetes", DAY);
        assert_eq!(p["vocabulary"][0]["sounds"], serde_json::json!(["cooper nettys"]));
        assert_eq!(p["vocabulary"][0]["heard"][0]["count"], 2);
        let e = &entries(&p)[0];
        assert_eq!(fuzzy_replace("deploy it on cooper nettys", &[e.clone()]), "deploy it on Kubernetes");
        assert!(!record_heard(&mut p, "kubernetes", "Kubernetes", DAY), "the right spelling is not a variant");
    }

    #[test]
    fn forms_fade_and_a_learned_one_is_forgotten() {
        let mut p = personal_with("Kubernetes");
        record_heard(&mut p, "cooper nettys", "Kubernetes", 0);
        record_heard(&mut p, "cooper nettys", "Kubernetes", 0);
        assert!(!forget_faded(&mut p, 30 * DAY), "a month later it is still there");
        assert!(forget_faded(&mut p, 200 * DAY));
        assert!(p["vocabulary"][0]["sounds"].as_array().unwrap().is_empty());
        assert!(p["vocabulary"][0]["heard"].as_array().unwrap().is_empty());
    }

    #[test]
    fn a_form_that_now_means_another_word_moves_to_it() {
        let mut p = serde_json::json!({ "vocabulary": [
            { "id": "1", "term": "Shaun", "sounds": [] }, { "id": "2", "term": "Sean", "sounds": [] } ] });
        for _ in 0..2 { record_heard(&mut p, "shawn", "Shaun", 0); }
        assert_eq!(p["vocabulary"][0]["sounds"], serde_json::json!(["shawn"]));
        for _ in 0..2 { record_heard(&mut p, "shawn", "Sean", DAY); }
        assert!(p["vocabulary"][0]["sounds"].as_array().unwrap().is_empty(), "no longer used for the old word");
        assert_eq!(p["vocabulary"][1]["sounds"], serde_json::json!(["shawn"]));
    }

    #[test]
    fn a_form_you_removed_is_never_learned_again() {
        let mut p = personal_with("Siobhan");
        p["vocabulary"][0]["notHeardAs"] = serde_json::json!(["shiv on"]);
        assert!(!record_heard(&mut p, "Shiv on", "Siobhan", 0));
        assert!(p["vocabulary"][0].get("heard").is_none());
    }

    #[test]
    fn adding_a_word_that_sounds_like_one_you_have_changes_its_spelling() {
        let mut p = personal_with("Jonathon");
        assert_eq!(add_or_respell(&mut p, "Jonathan", "2".into(), 0), Added::Respelled("Jonathon".into()));
        assert_eq!(p["vocabulary"].as_array().unwrap().len(), 1);
        assert_eq!(p["vocabulary"][0]["term"], "Jonathan");
        assert_eq!(p["vocabulary"][0]["sounds"], serde_json::json!(["jonathon"]), "the old spelling is corrected to the new one");
        assert_eq!(add_or_respell(&mut p, "jonathan", "3".into(), 0), Added::Known);
        assert_eq!(add_or_respell(&mut p, "Kubernetes", "4".into(), 0), Added::New);
    }
    fn v(term: &str, sounds: &[&str]) -> Entry {
        Entry {
            term: term.into(),
            sounds: sounds.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn words_that_sound_alike_share_a_key() {
        assert_eq!(phonetic_key("Kubernetes"), phonetic_key("cooper nettys"));
        assert_eq!(phonetic_key("Kubernetes"), phonetic_key("kuber netties"));
        assert_eq!(phonetic_key("Photograph"), phonetic_key("fotograf"));
        assert_ne!(phonetic_key("Kubernetes"), phonetic_key("Terraform"));
        assert_eq!(phonetic_key(""), "");
    }

    #[test]
    fn mishearings_map_back_and_punctuation_is_kept() {
        let voc = vec![v("Kubernetes", &["cooper nettys"]), v("Terraform", &[])];
        let f = |t: &str| fuzzy_replace(t, &voc);
        assert_eq!(f("We deploy to cooper netties every day."), "We deploy to Kubernetes every day.");
        assert_eq!(f("Roll it out on kuber netties, then check."), "Roll it out on Kubernetes, then check.");
        assert_eq!(f("we use terra form for that"), "we use Terraform for that");
        assert_eq!(f("We deploy to Kubernetes already."), "We deploy to Kubernetes already.");
        assert_eq!(f("The cat sat on the mat."), "The cat sat on the mat.");
        assert_eq!(f("  leading space"), "  leading space");
    }

    #[test]
    fn short_names_are_only_matched_exactly() {
        let voc = vec![v("Sam", &[])];
        assert_eq!(fuzzy_replace("some same seem sum", &voc), "some same seem sum");
    }

    #[test]
    fn training_takes() {
        assert_eq!(
            clean_heard(" Cooper Nettys. ", "Kubernetes"),
            Some((false, Some("cooper nettys".into())))
        );
        assert_eq!(clean_heard("Kubernetes.", "Kubernetes"), Some((true, None)));
        assert_eq!(clean_heard("", "x"), None);
        assert_eq!(
            clean_heard("this is a long sentence that is not just the word at all", "Kubernetes"),
            None
        );
        assert_eq!(
            merge_sounds(
                &["cooper nettys".into()],
                &["Cooper Nettys".into(), "kuber netties".into(), "Kubernetes".into()],
                "Kubernetes"
            ),
            vec!["cooper nettys", "kuber netties"]
        );
    }
}
