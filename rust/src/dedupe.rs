// Pure Rust duplicate-book identity normalization and Union-Find grouping.
// Mirrors dedupe.js semantics with zero external crates.

use std::collections::HashMap;

/// Fold common Latin diacritics to ASCII base letters and strip Unicode combining marks.
pub fn fold_char(c: char) -> Option<char> {
    if ('\u{0300}'..='\u{036f}').contains(&c) {
        return None;
    }
    let lower = match c {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'Ç' | 'ç' => 'c',
        'È' | 'É' | 'Ê' | 'Ë' | 'è' | 'é' | 'ê' | 'ë' => 'e',
        'Ì' | 'Í' | 'Î' | 'Ï' | 'ì' | 'í' | 'î' | 'ï' => 'i',
        'Ñ' | 'ñ' => 'n',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'Ù' | 'Ú' | 'Û' | 'Ü' | 'ù' | 'ú' | 'û' | 'ü' => 'u',
        'Ý' | 'Ÿ' | 'ý' | 'ÿ' => 'y',
        'Ž' | 'ž' => 'z',
        'Š' | 'š' => 's',
        'Č' | 'č' => 'c',
        'Ř' | 'ř' => 'r',
        'Ł' | 'ł' => 'l',
        'Ń' | 'ń' => 'n',
        'Ć' | 'ć' => 'c',
        'Ś' | 'ś' => 's',
        'Ź' | 'ź' | 'Ż' | 'ż' => 'z',
        other => return other.to_lowercase().next(),
    };
    Some(lower)
}

pub fn normalize_identity(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut prev_space = true;
    for c in value.chars() {
        if c.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
            continue;
        }
        if let Some(folded) = fold_char(c) {
            out.push(folded);
            prev_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

pub fn normalize_name(value: &str) -> String {
    let norm = normalize_identity(value);
    if let Some(dot) = norm.rfind('.') {
        if dot < norm.len() - 1 {
            return norm[..dot].trim().to_string();
        }
    }
    norm
}

pub struct DedupeEntry {
    pub orig_index: usize,
    pub hidden: bool,
    pub size: f64,
    pub ext: String,
    pub name: String,
    pub title: String,
    pub author: String,
    pub metadata_ready: bool,
    pub priority: u8,
    pub updated: f64,
    pub id: String,
}

fn entry_keys(e: &DedupeEntry, metadata_only: bool) -> Vec<String> {
    if e.hidden || !e.size.is_finite() || e.size <= 0.0 {
        return Vec::new();
    }
    let name = normalize_name(&e.name);
    let title = normalize_identity(&e.title);
    let ext = normalize_identity(&e.ext);
    let scope = if e.size.fract() == 0.0 {
        format!("{ext}:{}", e.size as u64)
    } else {
        format!("{ext}:{}", e.size)
    };
    let metadata_title = e.metadata_ready && !title.is_empty() && title != name;
    let author = normalize_identity(&e.author);
    let mut out = Vec::with_capacity(3);
    if !name.is_empty() {
        out.push(format!("n:{scope}:{name}"));
    }
    if !title.is_empty() && (!metadata_only || metadata_title) {
        out.push(format!("t:{scope}:{title}"));
    }
    if !metadata_only && metadata_title && !author.is_empty() {
        out.push(format!("x:{title}|{author}"));
    }
    out
}

/// Union-Find grouping over duplicate entries.
/// Returns a list of `(keeper_orig_index, drop_orig_indices)` groups.
pub fn group_duplicates(entries: &[DedupeEntry]) -> Vec<(usize, Vec<usize>)> {
    let mut parent: Vec<usize> = Vec::new();
    let mut rank: Vec<u8> = Vec::new();
    let mut kept_entries: Vec<&DedupeEntry> = Vec::new();
    let mut identities: HashMap<String, usize> = HashMap::new();

    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    fn join(parent: &mut [usize], rank: &mut [u8], a: usize, b: usize) {
        let mut ra = find(parent, a);
        let mut rb = find(parent, b);
        if ra == rb {
            return;
        }
        if rank[ra] < rank[rb] {
            std::mem::swap(&mut ra, &mut rb);
        }
        parent[rb] = ra;
        if rank[ra] == rank[rb] {
            rank[ra] += 1;
        }
    }

    for entry in entries {
        let keys = entry_keys(entry, false);
        if keys.is_empty() {
            continue;
        }
        let idx = kept_entries.len();
        kept_entries.push(entry);
        parent.push(idx);
        rank.push(0);
        for key in keys {
            if let Some(&prev) = identities.get(&key) {
                join(&mut parent, &mut rank, idx, prev);
            } else {
                identities.insert(key, idx);
            }
        }
    }

    let mut bucket_order: Vec<usize> = Vec::new();
    let mut buckets: HashMap<usize, Vec<&DedupeEntry>> = HashMap::new();
    for (idx, &entry) in kept_entries.iter().enumerate() {
        let root = find(&mut parent, idx);
        let list = buckets.entry(root).or_insert_with(|| {
            bucket_order.push(root);
            Vec::new()
        });
        list.push(entry);
    }

    let reflowable = |e: &DedupeEntry| -> u8 { if normalize_identity(&e.ext) == "pdf" { 0 } else { 1 } };
    let better = |a: &DedupeEntry, b: &DedupeEntry| -> bool {
        let ra = reflowable(a);
        let rb = reflowable(b);
        if ra != rb {
            return ra > rb;
        }
        if a.priority != b.priority {
            return a.priority > b.priority;
        }
        let ua = if a.updated.is_finite() { a.updated } else { 0.0 };
        let ub = if b.updated.is_finite() { b.updated } else { 0.0 };
        if ua != ub {
            return ua > ub;
        }
        a.id < b.id
    };

    let mut result = Vec::new();
    for root in bucket_order {
        let group = &buckets[&root];
        if group.len() < 2 {
            continue;
        }
        let mut keeper = group[0];
        for &cand in &group[1..] {
            if better(cand, keeper) {
                keeper = cand;
            }
        }
        let drops: Vec<usize> = group
            .iter()
            .filter(|e| e.orig_index != keeper.orig_index)
            .map(|e| e.orig_index)
            .collect();
        result.push((keeper.orig_index, drops));
    }
    result
}

/// Compact TSV wire protocol for WASM bridge:
/// Each line: orig_index \t hidden(0|1) \t size \t ext \t name \t title \t author \t metadataReady(0|1) \t priority(0|1|2) \t updated \t id
/// Output lines: keeper_orig_index \t drop1,drop2,...
pub fn group_duplicates_wire(input: &str) -> String {
    let mut entries = Vec::new();
    for line in input.split('\n') {
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 11 {
            continue;
        }
        let orig_index = parts[0].parse::<usize>().unwrap_or(0);
        let hidden = parts[1] == "1";
        let size = parts[2].parse::<f64>().unwrap_or(0.0);
        let ext = parts[3].to_string();
        let name = parts[4].to_string();
        let title = parts[5].to_string();
        let author = parts[6].to_string();
        let metadata_ready = parts[7] == "1";
        let priority = parts[8].parse::<u8>().unwrap_or(0);
        let updated = parts[9].parse::<f64>().unwrap_or(0.0);
        let id = parts[10].to_string();
        entries.push(DedupeEntry {
            orig_index,
            hidden,
            size,
            ext,
            name,
            title,
            author,
            metadata_ready,
            priority,
            updated,
            id,
        });
    }
    let groups = group_duplicates(&entries);
    let mut out = String::new();
    for (keeper, drops) in groups {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&keeper.to_string());
        out.push('\t');
        for (i, d) in drops.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&d.to_string());
        }
    }
    out
}
