// A change handed over, as the example shows it with no server (board
// ChangeView): fetch retries failed downloads with a growing wait. Its files,
// each file's lines, and finding a file or a name in them, for the code beside
// a question and the change file by file. `1` is the change, `2` a small one
// and `3` a large one. What's done in them changes only what the page shows.

import type { CodeFound, CodePlaces, DebriefChangeView, DebriefDiffView, DebriefFolder, DebriefLine, DebriefLineKind } from '../api/types'

const L = (n: number | null, kind: DebriefLineKind, text: string, folded = 0): DebriefLine => ({ n, kind, text, folded })
const fold = (folded: number) => L(null, 'fold', '', folded)

/** The lines of the change's choices, as the files show them. */
const CODE: Record<string, DebriefLine[]> = {
  d1: [
    L(59, 'added', '/// Whether a failure might pass if the same request is sent again.'),
    L(60, 'added', 'pub fn should_retry(err: &FetchError) -> bool {'),
    L(61, 'added', '    match err {'),
    L(62, 'added', '        FetchError::Timeout | FetchError::Connection(_) => true,'),
    L(63, 'added', '        FetchError::Status(code) => (500..600).contains(code),'),
    L(64, 'added', '        _ => false,'),
    L(65, 'added', '    }'),
    L(66, 'added', '}'),
  ],
  d2: [
    L(26, 'added', 'fn wait_before(attempt: u32) -> Duration {'),
    L(27, 'added', '    let ceiling = BASE * 2u32.pow(attempt);'),
    L(28, 'added', '    // Spread clients out, so ones that failed together don’t retry together.'),
    L(29, 'added', '    let jitter = random_between(0, ceiling.as_millis() as u64 / 2);'),
    L(30, 'added', '    ceiling + Duration::from_millis(jitter)'),
    L(31, 'added', '}'),
  ],
  d4: [
    L(13, 'context', '    let Some(url) = args.get(1) else {'),
    L(14, 'context', '        eprintln!("Give the address to download: fetch https://example.com/file.zip");'),
    L(15, 'removed', '        std::process::exit(2);'),
    L(15, 'yours', '        std::process::exit(1);'),
    L(16, 'context', '    };'),
  ],
}


const file = (path: string, added: number, removed: number, decisions: number[] = [], yours = false) => ({ path, added, removed, decisions, yours, shown: true })
const folder = (name: string, count: number, open: boolean, files: ReturnType<typeof file>[]): DebriefFolder => ({ name, count, open, files })

const MEDIUM_FOLDERS: DebriefFolder[] = [
  folder('src/', 6, true, [file('src/retry.rs', 69, 0, [2, 3]), file('src/fetch.rs', 9, 0, [1]), file('src/args.rs', 1, 1, [4], true), file('src/clock.rs', 18, 0), file('src/main.rs', 4, 2), file('src/lib.rs', 2, 0)]),
  folder('tests/', 3, false, [file('tests/retry_waits.rs', 44, 0), file('tests/retry_gives_up.rs', 38, 0), file('tests/status_codes.rs', 52, 0)]),
  folder('docs/', 1, false, [file('docs/retries.md', 36, 0)]),
  folder('the top folder', 4, false, [file('README.md', 12, 3), file('CHANGELOG.md', 4, 0), file('Cargo.toml', 1, 1), file('.github/workflows/test.yml', 3, 1)]),
]

/** The example's changes: `1` medium, `2` small, `3` large. */
const CHANGES: Record<string, Omit<DebriefChangeView, 'id'>> = {
  '1': { title: 'Retry failed downloads with a growing wait', files: 14, added: 293, removed: 8, folders: MEDIUM_FOLDERS },
  '2': { title: 'Bad arguments exit with 1', files: 1, added: 1, removed: 1, folders: [folder('src/', 1, true, [file('src/args.rs', 1, 1, [1], true)])] },
  '3': {
    title: 'Resume interrupted downloads, and store them by contents', files: 86, added: 2914, removed: 611,
    folders: [
      folder('src/net/', 14, true, [file('src/net/retry.rs', 69, 0, [2, 3]), file('src/net/range.rs', 142, 0, [4]), file('src/net/fetch.rs', 9, 0, [1])]),
      folder('src/store/', 12, false, [file('src/store/hash.rs', 88, 0, [5])]),
      folder('src/cli/', 9, false, [file('src/cli/args.rs', 1, 1, [8], true)]),
      folder('src/ui/', 18, false, []), folder('tests/', 16, false, []), folder('docs/', 7, false, []),
      folder('migrations/', 3, false, []), folder('scripts/', 2, false, []), folder('the top folder', 5, false, []),
    ],
  },
}

// ---------------------------------------------------------------- the change

export function exampleChange(id: string): DebriefChangeView {
  const c = CHANGES[id] ?? CHANGES['1']
  return { id, ...c, folders: c.folders.map((f) => ({ ...f, open: true })) }
}

const A = (n: number, text: string) => L(n, 'added', text)
const C = (n: number, text: string) => L(n, 'context', text)

const FILES: Record<string, Omit<DebriefDiffView, 'path'>> = {
  'src/fetch.rs': {
    lang: 'rust', kind: 'changed', shown: true,
    lines: [
      fold(17), C(18, '/// One request, one answer: no retrying here.'), C(19, 'pub fn download(url: &str) -> Result<Body, FetchError> {'),
      C(20, '    let response = http::get(url).map_err(FetchError::Connection)?;'), C(21, '    Ok(response.into_body())'), C(22, '}'), fold(13),
      C(36, 'pub enum FetchError {'), C(37, '    Timeout,'), C(38, '    Connection(io::Error),'), C(39, '    Status(u16),'), A(40, '    GaveUp,'), C(41, '}'), fold(17),
      ...CODE.d1, fold(412),
      C(479, 'impl fmt::Display for FetchError {'), C(480, '    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {'), C(481, '        match self {'),
      A(482, '            FetchError::GaveUp => write!(f, "fetch tried 5 times and gave up. Check your connection, then try again."),'),
      C(483, '            FetchError::Timeout => write!(f, "The server took too long to answer."),'), fold(157),
    ],
    notes: [{ at: 15, n: 1, title: 'Retry only failures that might pass next time', status: 'researchReady', approach: false }],
  },
  'src/retry.rs': {
    lang: 'rust', kind: 'new', shown: true,
    lines: [
      A(1, 'use std::thread::sleep;'), A(2, 'use std::time::Duration;'), A(3, ''), A(4, 'use crate::clock::random_between;'), A(5, 'use crate::fetch::{download, should_retry, Body, FetchError};'), A(6, ''),
      A(7, 'const BASE: Duration = Duration::from_millis(500);'), A(8, 'const MOST_TRIES: u32 = 5;'), A(9, ''), A(10, '/// Downloads `url`, trying again when a failure might pass.'),
      A(11, 'pub fn with_retries(url: &str) -> Result<Body, FetchError> {'), A(12, '    let mut last = None;'), A(13, '    for attempt in 0..MOST_TRIES {'), A(14, '        match download(url) {'),
      A(15, '            Ok(body) => return Ok(body),'), A(16, '            Err(e) if should_retry(&e) => {'), A(17, '                last = Some(e);'), A(18, '                sleep(wait_before(attempt));'),
      A(19, '            }'), A(20, '            Err(e) => return Err(e),'), A(21, '        }'), A(22, '    }'), A(23, '    Err(last.unwrap_or(FetchError::GaveUp))'), A(24, '}'), A(25, ''),
      ...CODE.d2,
    ],
    notes: [
      { at: 8, n: 3, title: 'Stop after 5 tries, about 30 seconds in all', status: 'yourCall', approach: true },
      { at: 26, n: 2, title: 'Wait twice as long each time, plus a little at random', status: 'yourCall', approach: true },
    ],
  },
  // The hand-over question's own work (board LoopHandOver): the skills
  // listed with a function that calls itself.
  'src/skills.rs': {
    lang: 'rust', kind: 'changed', shown: true,
    lines: [
      fold(87),
      A(88, 'fn skill_dirs(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) -> io::Result<()> {'), A(89, '    if depth == 0 {'), A(90, '        return Ok(());'), A(91, '    }'),
      A(92, '    for entry in fs::read_dir(dir)? {'), A(93, '        let path = entry?.path();'), A(94, '        if path.is_dir() {'), A(95, '            out.push(path.clone());'),
      A(96, '            skill_dirs(&path, depth - 1, out)?;'), A(97, '        }'), A(98, '    }'), A(99, '    Ok(())'), A(100, '}'), fold(40),
    ],
    notes: [],
  },
  'src/args.rs': {
    lang: 'rust', kind: 'your edit', shown: true,
    lines: [fold(12), ...CODE.d4, fold(2)],
    notes: [{ at: 5, n: 4, title: 'Bad arguments exit with 1, and only its own failures with 2', status: 'yourCall', approach: true }],
  },
  // Other pieces of work.
  'src/progress.rs': {
    lang: 'rust', kind: 'new', shown: true,
    lines: [
      fold(8),
      A(9, 'pub fn draw(done: u64, total: u64, out: &mut impl Write) -> io::Result<()> {'),
      A(10, '    let filled = (done * WIDTH / total.max(1)) as usize;'),
      A(11, '    let bar = "=".repeat(filled) + &" ".repeat(WIDTH as usize - filled);'),
      A(12, '    write!(out, "\\r[{bar}] {}%", done * 100 / total.max(1))'),
      A(13, '}'), fold(4),
    ],
    notes: [],
  },
  'src/main.rs': {
    lang: 'rust', kind: 'changed', shown: true,
    lines: [
      fold(40), C(41, '    let total = response.content_length();'),
      A(42, '    let progress = if args.quiet || !io::stderr().is_terminal() {'), A(43, '        None'), A(44, '    } else {'), A(45, '        Some(Progress::new(total))'), A(46, '    };'),
      C(47, '    let mut body = Vec::new();'), fold(22),
    ],
    notes: [],
  },
  'src/config.rs': {
    lang: 'rust', kind: 'changed', shown: true,
    lines: [
      fold(20), C(21, 'pub fn timeout(config: &Config) -> Duration {'),
      A(22, '    let secs = env::var("FETCH_TIMEOUT")'), A(23, '        .ok()'), A(24, '        .and_then(|s| s.parse().ok())'), A(25, '        .or(config.timeout)'),
      C(26, '        .unwrap_or(30);'), C(27, '    Duration::from_secs(secs)'), C(28, '}'), fold(14),
    ],
    notes: [],
  },
  'src/clock.rs': {
    lang: 'rust', kind: 'new', shown: true,
    lines: [
      A(1, '//! Time, and a little randomness, with no crate.'), A(2, ''), A(3, 'use std::time::{SystemTime, UNIX_EPOCH};'), A(4, ''),
      A(5, '/// A number from `low` up to, but not including, `high`.'), A(6, 'pub fn random_between(low: u64, high: u64) -> u64 {'),
      A(7, '    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();'), A(8, '    low + now.subsec_nanos() as u64 % (high - low).max(1)'), A(9, '}'), fold(9),
    ],
    notes: [],
  },
  // A file the work didn't change, for going to a name defined in it.
  'src/http.rs': {
    lang: 'rust', kind: 'unchanged', shown: true,
    lines: [
      C(1, '//! One request over HTTP, and its answer.'), C(2, ''), C(3, 'use std::io;'), C(4, ''), C(5, 'use crate::fetch::Response;'), C(6, ''),
      C(7, '/// Sends a GET request for `url` and waits for the whole answer.'), C(8, 'pub fn get(url: &str) -> io::Result<Response> {'),
      C(9, '    let stream = connect(url)?;'), C(10, '    Response::read_from(stream)'), C(11, '}'),
    ],
    notes: [],
  },
  'README.md': {
    lang: 'markdown', kind: 'changed', shown: true,
    lines: [fold(41), C(42, '## Options'), C(43, ''), L(44, 'removed', 'fetch gives up on the first failure.'), A(44, 'When a download fails because of the network or the server, fetch tries'), A(45, 'again, up to 5 times, waiting longer each time.'), C(46, ''), fold(20)],
    notes: [],
  },
}

/** A file of the example's change: those it has, else its lines as added; under a work's folder, as the file there. */
export function exampleDiff(path: string): DebriefDiffView {
  const under = /^\d+\/(.+)$/.exec(path)
  const f = FILES[path] ?? (under ? FILES[under[1]] : undefined)
  if (f) return { path, ...f }
  return { path, lang: null, kind: 'new', shown: true, lines: [A(1, `// ${path}`), fold(40)], notes: [] }
}

// ---------------------------------------------------------------- exploring the example's code

/** What the example's Rust defines, found as kelve finds it (`core::names`), for the few lines it has. */
const DEFINES = /^\s*(?:pub(?:\([^)]*\))?\s+)?(?:(?:async|const|unsafe)\s+)*(fn|struct|enum|trait|type|const|static|mod)\s+([A-Za-z_]\w*)/
const DEFINES_WHAT: Record<string, string> = { fn: 'function', struct: 'type', enum: 'type', trait: 'type', type: 'type', const: 'constant', static: 'constant', mod: 'module' }

const liveLines = (f: Omit<DebriefDiffView, 'path'>) => f.lines.filter((l) => l.kind !== 'removed' && l.kind !== 'fold' && l.n !== null)

function exampleDefs(): Array<{ name: string; kind: string; line: number; path: string }> {
  return Object.entries(FILES).flatMap(([path, f]) => liveLines(f).flatMap((l) => {
    const m = DEFINES.exec(l.text)
    return m ? [{ name: m[2], kind: DEFINES_WHAT[m[1]], line: l.n ?? 0, path }] : []
  }))
}

/** The places the letters match, in order, case aside: none if they don't all. */
function lettersIn(query: string, text: string): number[] | null {
  // A file's own name first, then its whole path.
  const own = text.lastIndexOf('/') + 1
  return (own > 0 && lettersFrom(query, text, own)) || lettersFrom(query, text, 0)
}

function lettersFrom(query: string, text: string, start: number): number[] | null {
  const t = text.toLowerCase()
  const out: number[] = []
  let from = start
  for (const c of query.toLowerCase().replace(/\s/g, '')) {
    const i = t.indexOf(c, from)
    if (i < 0) return null
    out.push(i)
    from = i + 1
  }
  return out
}

const inChange = (path: string) => FILES[path]?.kind !== 'unchanged'

export function exampleFind(query: string): CodeFound {
  const files = Object.keys(FILES).flatMap((path) => {
    const hits = lettersIn(query, path)
    const f = FILES[path]
    const added = f.lines.filter((l) => l.kind === 'added' || l.kind === 'yours').length
    const removed = f.lines.filter((l) => l.kind === 'removed').length
    return hits ? [{ path, name: null, kind: null, line: null, changed: inChange(path), added, removed, hits }] : []
  })
  const names = exampleDefs().flatMap((d) => {
    const hits = lettersIn(query, d.name)
    return hits ? [{ path: d.path, name: d.name, kind: d.kind, line: d.line, changed: inChange(d.path), added: 0, removed: 0, hits }] : []
  })
  // Letters in a file's own name first, as kelve ranks them.
  const own = (f: { path: string; hits: number[] }) => Number(f.hits[0] <= f.path.lastIndexOf('/'))
  files.sort((a, b) => own(a) - own(b))
  return { found: [...files.filter((f) => f.changed), ...names, ...files.filter((f) => !f.changed)], whole: true }
}

export function examplePlaces(name: string, path: string, uses: boolean): CodePlaces {
  const under = /^(\d+\/)/.exec(path)?.[1] ?? ''
  const defs = exampleDefs().filter((d) => d.name === name)
  const at = (text: string) => [...text.matchAll(new RegExp(`(?<![\\w$])${name.replace(/[$]/g, '\\$')}(?![\\w$])`, 'g'))].map((m) => m.index ?? 0)
  const places = Object.entries(FILES).flatMap(([p, f]) => liveLines(f).flatMap((l) => {
    const d = defs.find((x) => x.path === p && x.line === l.n)
    if (!uses && !d) return []
    const where = at(l.text)
    if (!where.length) return []
    return [{ path: `${under}${p}`, line: l.n ?? 0, text: l.text, lang: f.lang, kind: f.kind, defines: d?.kind ?? null, at: where }]
  }))
  places.sort((a, b) => Number(!a.defines) - Number(!b.defines) || Number(a.kind === 'unchanged') - Number(b.kind === 'unchanged') || a.path.localeCompare(b.path) || a.line - b.line)
  return { name, places, total: places.length, files: new Set(places.map((p) => p.path)).size, whole: true }
}

export function exampleNames(path: string): string[] {
  const own = FILES[path] ?? FILES[path.replace(/^\d+\//, '')]
  if (!own) return []
  const defined = new Set(exampleDefs().map((d) => d.name))
  return [...new Set(liveLines(own).flatMap((l) => l.text.match(/[A-Za-z_]\w*/g) ?? []))].filter((w) => defined.has(w)).sort()
}
