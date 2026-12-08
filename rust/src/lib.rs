pub mod autocat;
pub mod dedupe;
pub mod lookup;
pub mod nalicht;

use std::alloc::{alloc as std_alloc, dealloc as std_dealloc, Layout};
use std::slice;
use std::sync::Mutex;

static OUT_BUF: Mutex<Vec<u8>> = Mutex::new(Vec::new());

fn set_out(s: String) -> usize {
    let bytes = s.into_bytes();
    let len = bytes.len();
    *OUT_BUF.lock().unwrap() = bytes;
    len
}

#[no_mangle]
pub extern "C" fn wasm_version() -> u32 {
    1
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return std::ptr::null_mut();
    }
    let layout = Layout::from_size_align(len, 1).unwrap();
    unsafe { std_alloc(layout) }
}

#[no_mangle]
pub extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    let layout = Layout::from_size_align(len, 1).unwrap();
    unsafe { std_dealloc(ptr, layout) }
}

#[no_mangle]
pub extern "C" fn out_ptr() -> *const u8 {
    OUT_BUF.lock().unwrap().as_ptr()
}

#[no_mangle]
pub extern "C" fn out_len() -> usize {
    OUT_BUF.lock().unwrap().len()
}

// --- Nalicht Geometry C-ABI ---

#[no_mangle]
pub extern "C" fn nalicht_pattern_count() -> u32 {
    nalicht::PATTERN_COUNT
}

#[no_mangle]
pub extern "C" fn nalicht_seg_buf_ptr() -> *const f32 {
    nalicht::seg_buf_ptr()
}

#[no_mangle]
pub extern "C" fn nalicht_cir_buf_ptr() -> *const f32 {
    nalicht::cir_buf_ptr()
}

#[no_mangle]
pub extern "C" fn nalicht_seg_count() -> usize {
    nalicht::last_counts().0
}

#[no_mangle]
pub extern "C" fn nalicht_cir_count() -> usize {
    nalicht::last_counts().1
}

#[no_mangle]
pub extern "C" fn nalicht_build(pattern_idx: u32, t: f64, rot: f64, scale: f64, weight: f64) -> usize {
    nalicht::build_pattern(pattern_idx, t, rot, scale, weight).0
}

#[no_mangle]
pub extern "C" fn nalicht_hash(ptr: *const u8, len: usize) -> u32 {
    if ptr.is_null() || len == 0 {
        return nalicht::fnv1a_hash(&[]);
    }
    let bytes = unsafe { slice::from_raw_parts(ptr, len) };
    nalicht::fnv1a_hash(bytes)
}

// --- Dedupe, Autocat, Lookup C-ABI ---

fn read_str<'a>(ptr: *const u8, len: usize) -> &'a str {
    if ptr.is_null() || len == 0 {
        return "";
    }
    let bytes = unsafe { slice::from_raw_parts(ptr, len) };
    std::str::from_utf8(bytes).unwrap_or("")
}

#[no_mangle]
pub extern "C" fn dedupe_normalize_identity(ptr: *const u8, len: usize) -> usize {
    set_out(dedupe::normalize_identity(read_str(ptr, len)))
}

#[no_mangle]
pub extern "C" fn dedupe_normalize_name(ptr: *const u8, len: usize) -> usize {
    set_out(dedupe::normalize_name(read_str(ptr, len)))
}

#[no_mangle]
pub extern "C" fn dedupe_group_wire(ptr: *const u8, len: usize) -> usize {
    set_out(dedupe::group_duplicates_wire(read_str(ptr, len)))
}

#[no_mangle]
pub extern "C" fn autocat_normalize(ptr: *const u8, len: usize) -> usize {
    set_out(autocat::normalize_category(read_str(ptr, len)))
}

#[no_mangle]
pub extern "C" fn autocat_match_wire(ptr: *const u8, len: usize) -> usize {
    set_out(autocat::auto_category_wire(read_str(ptr, len)))
}

#[no_mangle]
pub extern "C" fn lookup_truncate(ptr: *const u8, len: usize, max_chars: usize) -> usize {
    set_out(lookup::truncate(read_str(ptr, len), max_chars))
}

#[no_mangle]
pub extern "C" fn lookup_plain_snippet(ptr: *const u8, len: usize) -> usize {
    set_out(lookup::plain_snippet(read_str(ptr, len)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_12_nalicht_patterns_produce_valid_finite_primitives() {
        for idx in 0..nalicht::PATTERN_COUNT {
            let (segs, cirs) = nalicht::build_pattern(idx, 1.35, 0.2, 0.92, 1.0);
            assert!(segs + cirs > 0, "pattern {idx} produced zero primitives");
            assert!(segs <= nalicht::MAX_SEGS);
            assert!(cirs <= nalicht::MAX_CIRS);
            let seg_ptr = nalicht::seg_buf_ptr();
            let seg_slice = unsafe { slice::from_raw_parts(seg_ptr, segs * 5) };
            for &v in seg_slice {
                assert!(v.is_finite(), "non-finite segment coordinate in pattern {idx}");
            }
            let cir_ptr = nalicht::cir_buf_ptr();
            let cir_slice = unsafe { slice::from_raw_parts(cir_ptr, cirs * 4) };
            for &v in cir_slice {
                assert!(v.is_finite(), "non-finite circle coordinate in pattern {idx}");
            }
        }
    }

    #[test]
    fn exact_higher_dimensional_structures() {
        let e8 = nalicht::get_e8();
        assert_eq!(e8.z_table.len(), 240 * 8);
        assert_eq!(e8.edges.len(), 840 * 2);

        let h4 = nalicht::get_h4();
        assert_eq!(h4.verts.len(), 120);
        assert_eq!(h4.edges.len(), 720 * 2);

        let f4 = nalicht::get_f4();
        assert_eq!(f4.a.len(), 24);
        assert_eq!(f4.b.len(), 24);
        assert_eq!(f4.rays.len(), 96);

        let geods = nalicht::get_gulden_geodesics();
        assert!(geods.len() >= 100);
    }

    #[test]
    fn dedupe_normalizes_and_picks_epub_over_pdf() {
        assert_eq!(dedupe::normalize_identity("  Café   Één  "), "cafe een");
        assert_eq!(dedupe::normalize_name("Mijn Boek.epub"), "mijn boek");
        let wire = [
            "0\t0\t12000\tpdf\tboek.pdf\tDe Zee\tPiet\t1\t2\t100\ta",
            "1\t0\t9000\tepub\tboek.epub\tDe Zee\tPiet\t1\t0\t50\tb",
        ]
        .join("\n");
        let out = dedupe::group_duplicates_wire(&wire);
        assert_eq!(out, "1\t0");
    }

    #[test]
    fn autocat_normalizes_filters_and_matches_keywords() {
        assert_eq!(autocat::normalize_category("  poëzie... "), "Poëzie");
        assert!(!autocat::usable("FIC000000"));
        assert!(!autocat::usable("calibre:series"));
        assert!(!autocat::usable("Onbekend"));
        let wire = "Sales\nSales\nMarketing & branding\tSales & overtuigen";
        assert_eq!(autocat::auto_category_wire(wire), "Sales & overtuigen");
    }

    #[test]
    fn lookup_truncates_and_strips_entities() {
        assert_eq!(lookup::truncate("een twee drie vier vijf", 12), "een twee…");
        assert_eq!(
            lookup::plain_snippet("<span>A &amp; B &#60;script&#62;ok</span>"),
            "A & B ok"
        );
    }
}
