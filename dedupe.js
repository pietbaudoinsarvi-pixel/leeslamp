// Shared identity rules & duplicate-book planner.
// Delegates identity normalization and Union-Find grouping to Rust/WASM (rust/src/dedupe.rs) when active.
import { isWasmActive, normalizeIdentityWasm, normalizeNameWasm, groupDedupeWireWasm } from './wasm-core.js';

const cleanField = value => typeof value === 'string' ? value.replace(/[\t\r\n]+/g, ' ') : '';

export const normalizeIdentity = value => {
    if (typeof value !== 'string') return '';
    const wasm = normalizeIdentityWasm(value);
    if (wasm !== null) return wasm;
    return value.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim().replace(/\s+/g, ' ');
};
export const normalizeName = value => {
    if (typeof value !== 'string') return '';
    const wasm = normalizeNameWasm(value);
    if (wasm !== null) return wasm;
    return normalizeIdentity(value).replace(/\.[^.]+$/, '').trim();
};

const eligible = record => !record.hidden && Number.isFinite(record.size) && record.size > 0;
const keys = (record, metadataOnly) => {
    if (!eligible(record)) return [];
    const name = normalizeName(record.name), title = normalizeIdentity(record.title);
    // An epub and a pdf of one title are two books, never a duplicate pair.
    const scope = `${normalizeIdentity(record.ext)}:${record.size}`;
    // Older records do not retain title provenance. A filename fallback is not
    // evidence of a metadata title, even when metadata parsing succeeded.
    const metadataTitle = record.metadataReady === true && title && title !== name;
    // Across formats the bytes differ, so only a metadata title plus a real author is evidence.
    const author = normalizeIdentity(record.author);
    return [name && `n:${scope}:${name}`,
        title && (!metadataOnly || metadataTitle) && `t:${scope}:${title}`,
        !metadataOnly && metadataTitle && author && `x:${title}|${author}`].filter(Boolean);
};

export function createImportIndex(records) {
    const identities = new Set();
    const add = record => { for (const key of keys(record, true)) identities.add(key); };
    records.forEach(add);
    return { add, has: record => keys(record, true).some(key => identities.has(key)) };
}

function groupInJS(records, rootIds) {
    const parent = [], rank = [], entries = [], identities = new Map();
    const find = index => {
        while (parent[index] !== index) { parent[index] = parent[parent[index]]; index = parent[index]; }
        return index;
    };
    const join = (a, b) => {
        a = find(a); b = find(b);
        if (a === b) return;
        if (rank[a] < rank[b]) [a, b] = [b, a];
        parent[b] = a;
        if (rank[a] === rank[b]) rank[a]++;
    };
    for (let i = 0; i < records.length; i++) {
        const record = records[i];
        const matches = keys(record, false);
        if (!matches.length) continue;
        const index = entries.length;
        entries.push(i); parent.push(index); rank.push(0);
        for (const key of matches) {
            if (identities.has(key)) join(index, identities.get(key));
            else identities.set(key, index);
        }
    }
    const buckets = new Map();
    entries.forEach((origIndex, index) => {
        const key = find(index);
        if (!buckets.has(key)) buckets.set(key, []);
        buckets.get(key).push(origIndex);
    });
    const reflowable = record => normalizeIdentity(record.ext) === 'pdf' ? 0 : 1;
    const priority = record => record.source?.kind === 'fs' && rootIds.has(record.source.root) ? 2 : record.cloudFile === true ? 1 : 0;
    const updated = record => Number.isFinite(record.updated) ? record.updated : 0;
    const better = (a, b) => reflowable(a) > reflowable(b) || reflowable(a) === reflowable(b)
        && (priority(a) > priority(b) || priority(a) === priority(b)
        && (updated(a) > updated(b) || updated(a) === updated(b) && a.id < b.id));
    const grouped = [];
    for (const bucket of buckets.values()) {
        if (bucket.length < 2) continue;
        const keepIdx = bucket.reduce((a, b) => better(records[b], records[a]) ? b : a);
        grouped.push({ keepIdx, dropIdxs: bucket.filter(i => i !== keepIdx) });
    }
    return grouped;
}

function groupInWasm(records, rootIds) {
    if (!isWasmActive()) return null;
    const lines = [];
    for (let i = 0; i < records.length; i++) {
        const r = records[i];
        if (!eligible(r)) continue;
        if (typeof r.id !== 'string' || /[\t\r\n]/.test(r.id)) return null;
        const priority = r.source?.kind === 'fs' && rootIds.has(r.source.root) ? 2 : r.cloudFile === true ? 1 : 0;
        const updated = Number.isFinite(r.updated) ? r.updated : 0;
        lines.push([
            i,
            r.hidden ? 1 : 0,
            r.size,
            cleanField(r.ext),
            cleanField(r.name),
            cleanField(r.title),
            cleanField(r.author),
            r.metadataReady === true ? 1 : 0,
            priority,
            updated,
            r.id,
        ].join('\t'));
    }
    if (lines.length < 2) return [];
    const wire = groupDedupeWireWasm(lines.join('\n'));
    if (wire === null) return null;
    if (!wire) return [];
    return wire.split('\n').map(line => {
        const [k, drops] = line.split('\t');
        return { keepIdx: Number(k), dropIdxs: drops.split(',').map(Number) };
    });
}

export function planDedupe(records, roots) {
    const rootIds = new Set(roots.map(root => typeof root === 'string' ? root : root.id));
    const grouped = groupInWasm(records, rootIds) ?? groupInJS(records, rootIds);
    const fraction = record => Number.isFinite(record.fraction) ? record.fraction : 0;
    const groups = [];
    let total = 0;
    for (const { keepIdx, dropIdxs } of grouped) {
        const original = records[keepIdx];
        const group = [original, ...dropIdxs.map(i => records[i])];
        const keep = { ...original };
        const drop = dropIdxs.map(i => ({ ...records[i], keepFile: false }));
        const furthest = group.reduce((a, b) => fraction(b) > fraction(a) ? b : a, original);
        const manual = original.categoryManual ? original : group.find(record => record.categoryManual && record.category);
        const category = manual || group.find(record => record.category);
        const opened = group.map(record => record.opened).filter(Number.isFinite);
        const merged = {
            fraction: fraction(furthest), loc: furthest.loc ?? null,
            opened: opened.length ? Math.max(...opened) : null,
            finished: group.some(record => record.finished === true && fraction(record) === fraction(furthest)),
            category: category?.category || '', categoryManual: !!manual,
            cover: original.cover || group.find(record => record.cover)?.cover || null,
        };
        if (keep.cloudFile !== true) {
            const donor = drop.find(record => record.cloudFile === true
                && normalizeIdentity(record.ext) === normalizeIdentity(keep.ext));
            if (donor) {
                Object.assign(keep, { driveFile: donor.driveFile, cloudFile: true, fileSynced: true });
                donor.keepFile = true;
            }
        }
        groups.push({ keep, drop, merged }); total += drop.length;
    }
    return { groups, total };
}
