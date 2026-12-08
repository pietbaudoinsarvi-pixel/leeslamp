// Pure, synchronous metadata matching. Delegates normalization & keyword matching to Rust/WASM when active.
import { isWasmActive, normalizeCategoryWasm, matchAutocatWireWasm } from './wasm-core.js';

const collator = new Intl.Collator('nl', { sensitivity: 'base' });
export const sameCategory = (a, b) => collator.compare(a, b) === 0;
export const normalizeCategory = value => {
    if (typeof value !== 'string') return '';
    const wasm = normalizeCategoryWasm(value);
    if (wasm !== null) return wasm;
    const text = value.trim().replace(/\s+/g, ' ').replace(/[\p{P}\s]+$/gu, '');
    return /\p{L}/u.test(text) && text.length <= 200 ? text[0].toLocaleUpperCase('nl') + text.slice(1) : '';
};
const values = value => Array.isArray(value) ? value.flatMap(values)
    : typeof value === 'string' ? [value] : value?.name
        ? values(typeof value.name === 'object' && !Array.isArray(value.name) ? Object.values(value.name) : value.name) : [];
function candidates(meta = {}) {
    meta = meta?.metadata ?? meta ?? {};
    let calibre = meta['calibre:user_metadata'];
    if (typeof calibre === 'string') {
        try { calibre = JSON.parse(calibre); } catch { calibre = null; }
    }
    // Only tag/genre/subject fields, never arbitrary Calibre custom columns.
    const custom = Object.entries(calibre ?? {}).filter(([key, field]) =>
        /tag|genre|subject/i.test(key) || /tag|genre|subject/i.test(field?.name ?? ''))
        .flatMap(([, field]) => values(field?.['#value#'] ?? field?.value ?? field));
    return [meta.subject, meta.subjects, meta.tags, meta.genre, meta.genres,
        meta.info?.Keywords, meta.info?.Subject, ...custom].flatMap(values);
}
// Reject placeholders, BISAC/THEMA codes (FIC000000, JNF), tool tags (calibre:series), and values without letters or over 40 chars.
const usable = value => value && value.length <= 40 && /\p{L}/u.test(value) && !value.includes(':')
    && !/^[A-Z]{3}\d{6}$/i.test(value) && !/^(unknown|onbekend|none|n\/a|general|algemeen|unspecified|other|overig)$/i.test(value);
export const collectSubjects = (meta, split = true) => [...new Set(candidates(meta).filter(value => usable(normalizeCategory(value)))
    .flatMap(value => split ? value.split(/[;/,]/) : [value]).map(normalizeCategory).filter(usable))];

const groups = [
    'fiction|literary|literature|novel|roman|fictie|poetry|poëzie|fantasy|thriller|detective',
    'business|management|leadership|ondernemen|ondernemerschap|leiderschap',
    'psychology|psychologie|gedrag|behavior|behaviour',
    'history|philosophy|geschiedenis|filosofie|maatschappij|society',
    'science|nature|technology|wetenschap|natuur|techniek|scientific',
    'religion|religious|spirituality|bible|spiritualiteit|religieuze|religie|bijbel',
    'self help|personal development|persoonlijke ontwikkeling|zelfhulp',
    'marketing|branding|sales|verkoop',
    'music|muziek',
    'art|arts|kunst|creativity|creativiteit',
    'biography|memoir|biografie|biografieën|autobiography',
    'reference|encyclopedia|encyclopedie|naslag',
    'architecture|geometry|architectuur|geometrie|meetkunde',
].map(group => ({ pattern: new RegExp(`(?:^|[^\\p{L}])(?:${group})(?=$|[^\\p{L}])`, 'iu'), keywords: group.split('|') }));
const keywordText = value => value.replace(/[_-]/g, ' ');
const cleanTab = value => String(value).replace(/[\t\r\n]+/g, ' ');

export function autoCategory(meta, existingCategories = []) {
    const existing = [...existingCategories].filter(value => typeof value === 'string' && value.trim());
    const raw = candidates(meta).map(normalizeCategory).filter(usable);
    const subjects = collectSubjects(meta);
    if (isWasmActive()) {
        const wire = [
            raw.map(cleanTab).join('\t'),
            subjects.map(cleanTab).join('\t'),
            existing.map(cleanTab).join('\t'),
        ].join('\n');
        const matched = matchAutocatWireWasm(wire);
        if (matched !== null) return matched;
    }
    // Fallback JS path when WASM is unavailable.
    for (const subject of [...raw, ...subjects]) {
        const exact = existing.find(category => sameCategory(category, subject));
        if (exact) return exact;
    }
    for (const subject of subjects) {
        for (const group of groups) {
            if (!group.pattern.test(keywordText(subject))) continue;
            const lower = category => keywordText(category).toLocaleLowerCase('nl');
            const hit = group.keywords.find(word => new RegExp(`(?:^|[^\\p{L}])${word}(?=$|[^\\p{L}])`, 'iu').test(keywordText(subject)));
            const match = (hit && existing.find(category => lower(category).includes(hit)))
                || existing.find(category => group.keywords.some(word => lower(category).includes(word)));
            if (match) return match;
        }
    }
    return subjects[0] ?? '';
}
